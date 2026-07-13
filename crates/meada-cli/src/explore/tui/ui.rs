use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph, Wrap},
    Frame,
};

use meada::core::format_bytes;
use meada_api::{content_location, format_artifact_value, ArtifactView, EvidenceView};
use crate::util::format_record_id;

use super::app::{DetailTab, ExploreApp, View};

pub fn render(app: &ExploreApp, frame: &mut Frame) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(3), Constraint::Length(2)])
        .split(frame.area());

    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(42), Constraint::Percentage(58)])
        .split(chunks[0]);

    render_list(app, frame, body[0]);
    render_detail(app, frame, body[1]);
    render_footer(app, frame, chunks[1]);
}

fn render_list(app: &ExploreApp, frame: &mut Frame, area: Rect) {
    let title = list_title(app);
    let items: Vec<ListItem> = match app.current_view() {
        View::Cases => app
            .cases
            .iter()
            .enumerate()
            .map(|(idx, case)| {
                let marker = if idx == app.selected { "› " } else { "  " };
                ListItem::new(format!("{marker}{}", case.name))
            })
            .collect(),
        View::Sources { .. } => app
            .sources
            .iter()
            .enumerate()
            .map(|(idx, source)| {
                let marker = if idx == app.selected { "› " } else { "  " };
                ListItem::new(format!("{marker}{}", source.name))
            })
            .collect(),
        View::Evidences { .. } => app
            .evidences
            .iter()
            .enumerate()
            .map(|(idx, evidence)| {
                let marker = if idx == app.selected { "› " } else { "  " };
                ListItem::new(format!("{marker}{}", evidence.source_key))
            })
            .collect(),
        View::EvidenceDetail { .. } if app.detail_tab == DetailTab::Artifacts => {
            match &app.evidence_detail {
                Some(detail) => detail
                    .artifacts
                    .iter()
                    .enumerate()
                    .map(|(idx, artifact)| {
                        let marker = if idx == app.detail_artifact_selected {
                            "› "
                        } else {
                            "  "
                        };
                        ListItem::new(format!(
                            "{marker}{}:{}",
                            artifact.artifact_group, artifact.artifact_key
                        ))
                    })
                    .collect(),
                None => vec![ListItem::new("loading...")],
            }
        }
        View::EvidenceDetail { .. } | View::ArtifactDetail { .. } => {
            vec![ListItem::new("(detail view)")]
        }
    };

    let list = List::new(items).block(
        Block::default()
            .borders(Borders::ALL)
            .title(title),
    );
    frame.render_widget(list, area);
}

fn render_detail(app: &ExploreApp, frame: &mut Frame, area: Rect) {
    let text = match app.current_view() {
        View::Cases => {
            if let Some(case) = app.cases.get(app.selected) {
                vec![
                    Line::from(vec![
                        Span::styled("id: ", Style::default().fg(Color::DarkGray)),
                        Span::raw(format_record_id(&case.id)),
                    ]),
                    Line::from(vec![
                        Span::styled("name: ", Style::default().fg(Color::DarkGray)),
                        Span::raw(&case.name),
                    ]),
                    Line::from(vec![
                        Span::styled("created: ", Style::default().fg(Color::DarkGray)),
                        Span::raw(case.created_at.format("%Y-%m-%d %H:%M").to_string()),
                    ]),
                ]
            } else {
                vec![Line::raw("no cases")]
            }
        }
        View::Sources { case_name, .. } => {
            if let Some(source) = app.sources.get(app.selected) {
                vec![
                    Line::from(vec![
                        Span::styled("case: ", Style::default().fg(Color::DarkGray)),
                        Span::raw(case_name.clone()),
                    ]),
                    Line::from(vec![
                        Span::styled("id: ", Style::default().fg(Color::DarkGray)),
                        Span::raw(format_record_id(&source.id)),
                    ]),
                    Line::from(vec![
                        Span::styled("name: ", Style::default().fg(Color::DarkGray)),
                        Span::raw(&source.name),
                    ]),
                    Line::from(vec![
                        Span::styled("enabled: ", Style::default().fg(Color::DarkGray)),
                        Span::raw(source.enabled.to_string()),
                    ]),
                ]
            } else {
                vec![Line::raw("no sources")]
            }
        }
        View::Evidences { source_name, .. } => {
            if let Some(evidence) = app.evidences.get(app.selected) {
                let view = EvidenceView::from(evidence);
                let mut lines = vec![
                    Line::from(vec![
                        Span::styled("source: ", Style::default().fg(Color::DarkGray)),
                        Span::raw(source_name.clone()),
                    ]),
                    Line::from(vec![
                        Span::styled("key: ", Style::default().fg(Color::DarkGray)),
                        Span::raw(&evidence.source_key),
                    ]),
                    Line::from(vec![
                        Span::styled("mime: ", Style::default().fg(Color::DarkGray)),
                        Span::raw(evidence.mime_type.as_deref().unwrap_or("—")),
                    ]),
                    Line::from(vec![
                        Span::styled("size: ", Style::default().fg(Color::DarkGray)),
                        Span::raw(format_bytes(evidence.size)),
                    ]),
                    Line::from(vec![
                        Span::styled("status: ", Style::default().fg(Color::DarkGray)),
                        Span::raw(format!("{:?}", evidence.status)),
                    ]),
                    Line::from(vec![
                        Span::styled("content: ", Style::default().fg(Color::DarkGray)),
                        Span::raw(content_location(&view)),
                    ]),
                ];
                if let Some(path) = &evidence.local_path {
                    lines.push(Line::from(vec![
                        Span::styled("local_path: ", Style::default().fg(Color::DarkGray)),
                        Span::raw(path.clone()),
                    ]));
                }
                if let Some(key) = &evidence.storage_key {
                    lines.push(Line::from(vec![
                        Span::styled("storage_key: ", Style::default().fg(Color::DarkGray)),
                        Span::raw(key.clone()),
                    ]));
                }
                lines
            } else {
                vec![Line::raw("no evidences")]
            }
        }
        View::EvidenceDetail { .. } => render_evidence_detail(app),
        View::ArtifactDetail { .. } => render_artifact_detail(app),
    };

    let block_title = match app.current_view() {
        View::EvidenceDetail { .. } => format!("detail [{}]", app.detail_tab.label()),
        View::ArtifactDetail { .. } => "artifact".to_string(),
        _ => "preview".to_string(),
    };

    let paragraph = Paragraph::new(text)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(block_title),
        )
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
}

fn render_evidence_detail(app: &ExploreApp) -> Vec<Line<'static>> {
    let Some(detail) = &app.evidence_detail else {
        return vec![Line::raw("loading...")];
    };

    match app.detail_tab {
        DetailTab::Summary => {
            let e = &detail.evidence;
            let mut lines = vec![
                Line::from(vec![
                    Span::styled("id: ", Style::default().fg(Color::DarkGray)),
                    Span::raw(e.id.clone()),
                ]),
                Line::from(vec![
                    Span::styled("key: ", Style::default().fg(Color::DarkGray)),
                    Span::raw(e.source_key.clone()),
                ]),
                Line::from(vec![
                    Span::styled("mime: ", Style::default().fg(Color::DarkGray)),
                    Span::raw(e.mime_type.clone().unwrap_or_else(|| "—".to_string())),
                ]),
                Line::from(vec![
                    Span::styled("size: ", Style::default().fg(Color::DarkGray)),
                    Span::raw(format_bytes(e.size)),
                ]),
                Line::from(vec![
                    Span::styled("status: ", Style::default().fg(Color::DarkGray)),
                    Span::raw(format!("{:?}", e.status)),
                ]),
                Line::from(vec![
                    Span::styled("content: ", Style::default().fg(Color::DarkGray)),
                    Span::raw(content_location(e)),
                ]),
            ];
            if let Some(path) = &e.local_path {
                lines.push(Line::from(vec![
                    Span::styled("local_path: ", Style::default().fg(Color::DarkGray)),
                    Span::raw(path.clone()),
                ]));
            }
            if let Some(key) = &e.storage_key {
                lines.push(Line::from(vec![
                    Span::styled("storage_key: ", Style::default().fg(Color::DarkGray)),
                    Span::raw(key.clone()),
                ]));
            }
            lines.extend([
                Line::from(vec![
                    Span::styled("md5: ", Style::default().fg(Color::DarkGray)),
                    Span::raw(e.hash_md5.clone()),
                ]),
                Line::from(vec![
                    Span::styled("sha1: ", Style::default().fg(Color::DarkGray)),
                    Span::raw(e.hash_sha1.clone()),
                ]),
                Line::from(vec![
                    Span::styled("sha256: ", Style::default().fg(Color::DarkGray)),
                    Span::raw(e.hash_sha256.clone()),
                ]),
                Line::from(vec![
                    Span::styled("properties: ", Style::default().fg(Color::DarkGray)),
                    Span::raw(e.properties.to_string()),
                ]),
                Line::from(vec![
                    Span::styled("collected: ", Style::default().fg(Color::DarkGray)),
                    Span::raw(e.collected_at.format("%Y-%m-%d %H:%M:%S").to_string()),
                ]),
                Line::from(vec![
                    Span::styled("created: ", Style::default().fg(Color::DarkGray)),
                    Span::raw(e.created_at.format("%Y-%m-%d %H:%M:%S").to_string()),
                ]),
                Line::from(vec![
                    Span::styled("updated: ", Style::default().fg(Color::DarkGray)),
                    Span::raw(e.updated_at.format("%Y-%m-%d %H:%M:%S").to_string()),
                ]),
            ]);
            lines
        }
        DetailTab::Artifacts => render_artifact_preview(app),
        DetailTab::ExtractorRuns => detail
            .extractor_runs
            .iter()
            .map(|run| {
                Line::raw(format!(
                    "{}  {}  {}  artifacts={}",
                    run.id, run.extractor_kind, run.status, run.artifacts_count
                ))
            })
            .collect(),
        DetailTab::Children => detail
            .children
            .iter()
            .map(|child| Line::raw(format!("{}  {}", child.id, child.source_key)))
            .collect(),
        DetailTab::Jobs => detail
            .jobs
            .iter()
            .map(|job| {
                Line::raw(format!(
                    "{}  {}  {:?}",
                    job.id, job.topic, job.status
                ))
            })
            .collect(),
    }
}

fn render_artifact_preview(app: &ExploreApp) -> Vec<Line<'static>> {
    let Some(detail) = &app.evidence_detail else {
        return vec![Line::raw("loading...")];
    };
    let Some(artifact) = detail.artifacts.get(app.detail_artifact_selected) else {
        return vec![Line::raw("no artifacts")];
    };

    let mut lines = vec![
        Line::from(vec![
            Span::styled("id: ", Style::default().fg(Color::DarkGray)),
            Span::raw(artifact.id.clone()),
        ]),
        Line::from(vec![
            Span::styled("evidence: ", Style::default().fg(Color::DarkGray)),
            Span::raw(artifact.evidence_id.clone()),
        ]),
        Line::from(vec![
            Span::styled("group: ", Style::default().fg(Color::DarkGray)),
            Span::raw(artifact.artifact_group.clone()),
        ]),
        Line::from(vec![
            Span::styled("key: ", Style::default().fg(Color::DarkGray)),
            Span::raw(artifact.artifact_key.clone()),
        ]),
        Line::from(vec![
            Span::styled("created: ", Style::default().fg(Color::DarkGray)),
            Span::raw(artifact.created_at.format("%Y-%m-%d %H:%M:%S").to_string()),
        ]),
        Line::raw(""),
        Line::from(Span::styled("value:", Style::default().fg(Color::DarkGray))),
    ];

    for line in format_artifact_value(&artifact.value) {
        lines.push(Line::raw(truncate_line(&line, 80)));
    }

    lines
}

fn render_artifact_detail(app: &ExploreApp) -> Vec<Line<'static>> {
    let Some(artifact) = &app.artifact_detail else {
        return vec![Line::raw("loading...")];
    };

    artifact_detail_lines(artifact)
}

fn artifact_detail_lines(artifact: &ArtifactView) -> Vec<Line<'static>> {
    let mut lines = vec![
        Line::from(vec![
            Span::styled("id: ", Style::default().fg(Color::DarkGray)),
            Span::raw(artifact.id.clone()),
        ]),
        Line::from(vec![
            Span::styled("evidence: ", Style::default().fg(Color::DarkGray)),
            Span::raw(artifact.evidence_id.clone()),
        ]),
        Line::from(vec![
            Span::styled("group: ", Style::default().fg(Color::DarkGray)),
            Span::raw(artifact.artifact_group.clone()),
        ]),
        Line::from(vec![
            Span::styled("key: ", Style::default().fg(Color::DarkGray)),
            Span::raw(artifact.artifact_key.clone()),
        ]),
        Line::from(vec![
            Span::styled("created: ", Style::default().fg(Color::DarkGray)),
            Span::raw(artifact.created_at.format("%Y-%m-%d %H:%M:%S").to_string()),
        ]),
        Line::raw(""),
        Line::from(Span::styled("value:", Style::default().fg(Color::DarkGray))),
    ];

    for line in format_artifact_value(&artifact.value) {
        lines.push(Line::raw(line));
    }

    lines
}

fn truncate_line(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        value.to_string()
    } else {
        format!(
            "{}…",
            value.chars().take(max.saturating_sub(1)).collect::<String>()
        )
    }
}

fn render_footer(app: &ExploreApp, frame: &mut Frame, area: Rect) {
    let hints = match app.current_view() {
        View::EvidenceDetail { .. } if app.detail_tab == DetailTab::Artifacts => {
            "↑/↓ select artifact  Enter open  Tab cycle tab  Esc back  q quit"
        }
        View::EvidenceDetail { .. } | View::ArtifactDetail { .. } => "Esc back  q quit",
        _ => "↑/↓ j/k move  Enter open  Esc back  q quit",
    };

    let status = if app.status.is_empty() {
        hints.to_string()
    } else {
        format!("{}   |   {}", app.status, hints)
    };

    let footer = Paragraph::new(Line::from(vec![
        Span::styled(status, Style::default().fg(Color::DarkGray)),
    ]))
    .block(Block::default().borders(Borders::ALL).title(Span::styled(
        "explore",
        Style::default().add_modifier(Modifier::BOLD),
    )));
    frame.render_widget(footer, area);
}

fn list_title(app: &ExploreApp) -> String {
    match app.current_view() {
        View::Cases => format!("cases ({})", app.cases.len()),
        View::Sources { case_name, .. } => format!("sources — {case_name} ({})", app.sources.len()),
        View::Evidences { source_name, .. } => {
            format!("evidences — {source_name} ({})", app.evidences.len())
        }
        View::EvidenceDetail { .. } if app.detail_tab == DetailTab::Artifacts => {
            let count = app
                .evidence_detail
                .as_ref()
                .map(|d| d.artifacts.len())
                .unwrap_or(0);
            format!("artifacts ({count})")
        }
        View::EvidenceDetail { .. } => "evidence".to_string(),
        View::ArtifactDetail { .. } => "artifact".to_string(),
    }
}
