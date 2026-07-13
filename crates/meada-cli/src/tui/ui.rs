use std::time::Duration;

use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
};

use crate::util::format_record_id;

use super::app::{MonitorApp, MonitorPhase, status_label};
use meada_api::TopicProgress;
use meada_api::KindTimingStats;

pub fn render(app: &MonitorApp, frame: &mut Frame) {
    let loader_height = (app.ctx.sources.len() as u16).saturating_mul(2).max(4);
    let timing_height = timing_panel_height(app);
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Length(loader_height),
            Constraint::Length(5),
            Constraint::Length(timing_height),
            Constraint::Min(6),
            Constraint::Length(2),
        ])
        .split(frame.area());

    render_header(app, frame, chunks[0]);
    render_loader_runs(app, frame, chunks[1]);
    render_pipeline(app, frame, chunks[2]);
    render_timing(app, frame, chunks[3]);
    render_topics(app, frame, chunks[4]);
    render_footer(app, frame, chunks[5]);
}

fn timing_panel_height(app: &MonitorApp) -> u16 {
    let loader_lines = if app.snapshot.loader_timings.is_empty() {
        1
    } else {
        1
    };
    let extractor_lines = if app.snapshot.extractor_timings.is_empty() {
        1
    } else {
        1
    };
    (2 + loader_lines + extractor_lines).max(4)
}

fn render_header(app: &MonitorApp, frame: &mut Frame, area: Rect) {
    let elapsed = format_duration(app.elapsed());
    let phase = phase_label(app.phase);
    let source_count = app.ctx.sources.len();

    let text = vec![
        Line::from(vec![
            Span::styled("case: ", Style::default().fg(Color::DarkGray)),
            Span::raw(format!(
                "{} ({})",
                format_record_id(&app.ctx.case_id),
                app.ctx.case_name
            )),
            Span::raw("   "),
            Span::styled("sources: ", Style::default().fg(Color::DarkGray)),
            Span::raw(source_count.to_string()),
        ]),
        Line::from(vec![
            Span::styled("elapsed: ", Style::default().fg(Color::DarkGray)),
            Span::raw(elapsed),
            Span::raw("   "),
            Span::styled("phase: ", Style::default().fg(Color::DarkGray)),
            Span::styled(phase, phase_style(app.phase)),
        ]),
    ];

    let block = Block::default().borders(Borders::ALL).title(" meada run ");
    frame.render_widget(Paragraph::new(text).block(block), area);
}

fn render_loader_runs(app: &MonitorApp, frame: &mut Frame, area: Rect) {
    let mut lines = Vec::new();

    for run in &app.snapshot.loader_runs {
        let status = run.status.as_ref().map(status_label).unwrap_or("waiting");
        let run_id = run
            .run_id
            .as_ref()
            .map(format_record_id)
            .unwrap_or_else(|| "—".to_string());

        lines.push(Line::from(vec![
            Span::styled("source: ", Style::default().fg(Color::DarkGray)),
            Span::raw(format!("{} ({})", run.source_name, run.label)),
        ]));
        lines.push(Line::from(vec![
            Span::styled("run: ", Style::default().fg(Color::DarkGray)),
            Span::raw(run_id),
            Span::raw("   "),
            Span::styled("status: ", Style::default().fg(Color::DarkGray)),
            Span::styled(status, loader_status_style(status)),
            Span::raw("   "),
            Span::styled("paginations: ", Style::default().fg(Color::DarkGray)),
            Span::raw(format!(
                "active {} failed {}",
                run.active_paginations, run.failed_paginations
            )),
        ]));
    }

    if lines.is_empty() {
        lines.push(Line::from("waiting for loader runs"));
    }

    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Loader Runs ");
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn render_pipeline(app: &MonitorApp, frame: &mut Frame, area: Rect) {
    let jobs = &app.snapshot.jobs;
    let extractors = &app.snapshot.extractors;

    let text = vec![
        Line::from(vec![
            Span::styled("evidences: ", Style::default().fg(Color::DarkGray)),
            Span::raw(app.snapshot.evidence_count.to_string()),
        ]),
        Line::from(vec![
            Span::styled("jobs: ", Style::default().fg(Color::DarkGray)),
            Span::raw(format!(
                "queued {}  running {}  completed {}  dead {}",
                jobs.queued, jobs.running, jobs.completed, jobs.dead
            )),
        ]),
        Line::from(vec![
            Span::styled("extractors: ", Style::default().fg(Color::DarkGray)),
            Span::raw(format!(
                "pending {}  running {}  completed {}  failed {}",
                extractors.pending, extractors.running, extractors.completed, extractors.failed
            )),
        ]),
    ];

    let block = Block::default().borders(Borders::ALL).title(" Pipeline ");
    frame.render_widget(Paragraph::new(text).block(block), area);
}

fn render_timing(app: &MonitorApp, frame: &mut Frame, area: Rect) {
    let mut lines = Vec::new();

    lines.push(Line::from(vec![
        Span::styled("loaders: ", Style::default().fg(Color::DarkGray)),
        Span::raw(timing_line(&app.snapshot.loader_timings)),
    ]));
    lines.push(Line::from(vec![
        Span::styled("extractors: ", Style::default().fg(Color::DarkGray)),
        Span::raw(timing_line(&app.snapshot.extractor_timings)),
    ]));

    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Timing by type ");
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn timing_line(timings: &[KindTimingStats]) -> String {
    if timings.is_empty() {
        return "—".to_string();
    }

    timings
        .iter()
        .map(|entry| {
            format!(
                "{} {} ({})",
                entry.kind,
                format_avg_ms(entry.avg_duration_ms),
                entry.count
            )
        })
        .collect::<Vec<_>>()
        .join("  ")
}

fn format_avg_ms(ms: u64) -> String {
    if ms < 1000 {
        format!("{ms}ms")
    } else {
        format!("{:.1}s", ms as f64 / 1000.0)
    }
}

fn render_topics(app: &MonitorApp, frame: &mut Frame, area: Rect) {
    let mut lines = Vec::new();

    for topic in &app.snapshot.topics {
        lines.push(Line::from(topic_line(topic)));
    }

    if lines.is_empty() {
        lines.push(Line::from("no jobs yet"));
    }

    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Jobs by topic ");
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn topic_line(topic: &TopicProgress) -> Vec<Span<'static>> {
    let width = 20usize;
    let total = topic.total().max(1) as usize;
    let done = topic.done() as usize;
    let filled = ((done * width) / total).min(width);

    let mut bar = String::new();
    bar.push_str(&"█".repeat(filled));
    bar.push_str(&"░".repeat(width - filled));

    let state = if topic.running > 0 {
        "running"
    } else if topic.queued > 0 {
        "queued"
    } else if topic.total() == 0 {
        "idle"
    } else {
        "done"
    };

    vec![
        Span::raw(format!("{:<22}", topic.label())),
        Span::styled(bar, Style::default().fg(Color::Cyan)),
        Span::raw(" "),
        Span::styled(state, Style::default().fg(Color::DarkGray)),
    ]
}

fn render_footer(app: &MonitorApp, frame: &mut Frame, area: Rect) {
    let hint = if app.ctx.keep_alive {
        match app.phase {
            MonitorPhase::Done => "completed — press q to exit",
            MonitorPhase::Failed => "failed — press q to exit",
            _ => "q quit",
        }
    } else {
        match app.phase {
            MonitorPhase::Done => "completed — press q to exit",
            MonitorPhase::Failed => "failed — press q to exit",
            _ => "q quit   auto-exit on completed/failed",
        }
    };

    let mut spans = vec![Span::styled(hint, Style::default().fg(Color::DarkGray))];
    if let Some(url) = &app.ctx.web_ui_url {
        spans.push(Span::raw("   "));
        spans.push(Span::styled(url, Style::default().fg(Color::Cyan)));
    }

    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn format_duration(duration: Duration) -> String {
    let secs = duration.as_secs();
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

fn phase_label(phase: MonitorPhase) -> &'static str {
    match phase {
        MonitorPhase::Waiting => "waiting",
        MonitorPhase::Running => "running",
        MonitorPhase::Done => "done",
        MonitorPhase::Failed => "failed",
        MonitorPhase::Quit => "quit",
    }
}

fn phase_style(phase: MonitorPhase) -> Style {
    let color = match phase {
        MonitorPhase::Waiting => Color::Yellow,
        MonitorPhase::Running => Color::Cyan,
        MonitorPhase::Done => Color::Green,
        MonitorPhase::Failed => Color::Red,
        MonitorPhase::Quit => Color::DarkGray,
    };
    Style::default().fg(color).add_modifier(Modifier::BOLD)
}

fn loader_status_style(status: &str) -> Style {
    let color = match status {
        "completed" => Color::Green,
        "failed" | "cancelled" => Color::Red,
        "running" => Color::Cyan,
        _ => Color::Yellow,
    };
    Style::default().fg(color).add_modifier(Modifier::BOLD)
}
