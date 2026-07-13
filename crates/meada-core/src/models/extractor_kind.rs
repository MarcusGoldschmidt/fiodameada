use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExtractorKind {
    Primary,
    Metadata,
    Archive,
    Pdf,
    Regex,
    Ocr,
    Html,
    Spreadsheet,
    Office,
    Transcription,
    /// Usado apenas em testes do worker para validar evidências derivadas.
    #[doc(hidden)]
    DerivedTest,
}

impl ExtractorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Metadata => "metadata",
            Self::Archive => "archive",
            Self::Pdf => "pdf",
            Self::Regex => "regex",
            Self::Ocr => "ocr",
            Self::Html => "html",
            Self::Spreadsheet => "spreadsheet",
            Self::Office => "office",
            Self::Transcription => "transcription",
            Self::DerivedTest => "derived-test",
        }
    }
}

impl std::fmt::Display for ExtractorKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}
