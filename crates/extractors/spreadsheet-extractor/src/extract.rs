use std::io::Cursor;

use calamine::{Data, Reader, open_workbook_auto_from_rs};
use meada_core::{
    ArtifactGroup, ArtifactValue, SpreadsheetDocumentValue, SpreadsheetExtractorConfig,
    SpreadsheetSheetValue, is_spreadsheet_mime, normalize_mime, primary_handler,
};
use meada_extractor::{ArtifactSpec, DerivedEvidenceSpec, ExtractorError, ExtractorSession};
use serde_json::json;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedSpreadsheet {
    pub sheets: Vec<SpreadsheetSheetValue>,
    pub text: String,
}

pub fn parse_spreadsheet(
    bytes: &[u8],
    mime: &str,
    config: &SpreadsheetExtractorConfig,
) -> Result<ParsedSpreadsheet, ExtractorError> {
    let mime = normalize_mime(mime);
    let sheets = if mime == meada_core::MIME_CSV {
        vec![parse_csv(bytes, config)?]
    } else {
        parse_workbook(bytes, config)?
    };

    if sheets.iter().all(|sheet| sheet.rows.is_empty()) {
        return Err(meada_extractor::SkipReason::EmptyContent.into());
    }

    let text = spreadsheet_plain_text(&sheets);
    if text.trim().is_empty() {
        return Err(meada_extractor::SkipReason::EmptyContent.into());
    }

    Ok(ParsedSpreadsheet { sheets, text })
}

fn parse_csv(
    bytes: &[u8],
    config: &SpreadsheetExtractorConfig,
) -> Result<SpreadsheetSheetValue, ExtractorError> {
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .has_headers(false)
        .from_reader(Cursor::new(bytes));

    let mut rows = Vec::new();
    for (index, record) in reader.records().enumerate() {
        if index >= config.max_rows {
            break;
        }
        let record = record.map_err(|err| {
            meada_extractor::FatalReason::CorruptContent {
                message: err.to_string(),
            }
        })?;
        rows.push(
            record
                .iter()
                .take(config.max_cols)
                .map(str::to_string)
                .collect(),
        );
    }

    Ok(SpreadsheetSheetValue {
        name: "Sheet1".to_string(),
        rows,
    })
}

fn parse_workbook(
    bytes: &[u8],
    config: &SpreadsheetExtractorConfig,
) -> Result<Vec<SpreadsheetSheetValue>, ExtractorError> {
    let mut workbook = open_workbook_auto_from_rs(Cursor::new(bytes)).map_err(|err| {
        meada_extractor::FatalReason::CorruptContent {
            message: err.to_string(),
        }
    })?;

    let mut sheets = Vec::new();
    for sheet_name in workbook.sheet_names().into_iter().take(config.max_sheets) {
        let range = workbook.worksheet_range(&sheet_name).map_err(|err| {
            meada_extractor::FatalReason::CorruptContent {
                message: err.to_string(),
            }
        })?;

        let mut rows = Vec::new();
        for (row_index, row) in range.rows().enumerate() {
            if row_index >= config.max_rows {
                break;
            }
            rows.push(
                row.iter()
                    .take(config.max_cols)
                    .map(cell_to_string)
                    .collect(),
            );
        }

        if !rows.is_empty() {
            sheets.push(SpreadsheetSheetValue {
                name: sheet_name,
                rows,
            });
        }
    }

    Ok(sheets)
}

fn cell_to_string(cell: &Data) -> String {
    match cell {
        Data::Empty => String::new(),
        Data::String(value) => value.clone(),
        Data::Float(value) => value.to_string(),
        Data::Int(value) => value.to_string(),
        Data::Bool(value) => value.to_string(),
        Data::DateTime(value) => value.to_string(),
        Data::DateTimeIso(value) => value.clone(),
        Data::DurationIso(value) => value.clone(),
        Data::Error(value) => format!("{value:?}"),
    }
}

fn spreadsheet_plain_text(sheets: &[SpreadsheetSheetValue]) -> String {
    let mut parts = Vec::new();
    for sheet in sheets {
        for row in &sheet.rows {
            let row_text: Vec<&str> = row
                .iter()
                .map(String::as_str)
                .filter(|value| !value.trim().is_empty())
                .collect();
            if !row_text.is_empty() {
                parts.push(row_text.join(" "));
            }
        }
    }
    parts.join("\n")
}

pub async fn emit_spreadsheet_outputs(
    session: &mut dyn ExtractorSession,
    parsed: &ParsedSpreadsheet,
    config: &SpreadsheetExtractorConfig,
) -> Result<bool, ExtractorError> {
    let mut emitted = false;

    if config.extract_structure {
        let spec = ArtifactSpec {
            id: "document".to_string(),
            artifact_group: ArtifactGroup::new("SPREADSHEET"),
            value: ArtifactValue::spreadsheet_document(SpreadsheetDocumentValue {
                sheets: parsed.sheets.clone(),
            }),
            content_type: None,
        };

        session
            .add_artifact_value(spec)
            .await
            .map_err(|err| meada_extractor::RetryableReason::TempIo {
                message: err.to_string(),
            })
            .map_err(ExtractorError::Retryable)?;
        emitted = true;
    }

    if config.extract_text {
        let text = parsed.text.trim();
        if !text.is_empty() {
            let spec = DerivedEvidenceSpec {
                id: "text".to_string(),
                content_type: Some("text/plain; charset=utf-8".to_string()),
                skip_primary_handlers: vec![primary_handler::METADATA.to_string()],
                properties: json!({
                    "source_extractor": "spreadsheet",
                    "sheet_count": parsed.sheets.len(),
                }),
            };

            session
                .add_evidence(spec, bytes::Bytes::from(text.as_bytes().to_vec()))
                .await
                .map_err(|err| meada_extractor::RetryableReason::TempIo {
                    message: err.to_string(),
                })
                .map_err(ExtractorError::Retryable)?;
            emitted = true;
        }
    }

    Ok(emitted)
}

pub fn spreadsheet_mime(evidence: &meada_extractor::EvidenceInput) -> Option<&str> {
    evidence
        .mime_type
        .as_deref()
        .or(evidence.storage_content_type.as_deref())
        .filter(|mime| is_spreadsheet_mime(mime))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_csv_extracts_rows_and_text() {
        let csv = b"name,cpf\nJane,987.654.321-00\n";
        let config = SpreadsheetExtractorConfig::default();
        let parsed = parse_spreadsheet(csv, meada_core::MIME_CSV, &config).unwrap();
        assert_eq!(parsed.sheets.len(), 1);
        assert_eq!(parsed.sheets[0].rows.len(), 2);
        assert!(parsed.text.contains("987.654.321-00"));
    }

    #[test]
    fn parse_csv_empty_is_skipped() {
        let err = parse_spreadsheet(b"", meada_core::MIME_CSV, &SpreadsheetExtractorConfig::default())
            .unwrap_err();
        assert!(matches!(
            err,
            ExtractorError::Skipped(meada_extractor::SkipReason::EmptyContent)
        ));
    }
}
