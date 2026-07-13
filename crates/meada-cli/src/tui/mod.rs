mod app;
mod poll;
mod ui;

pub use app::{MonitorApp, MonitorContext, MonitorPhase};
pub use meada_api::SourceMonitorInfo;

use std::io;
use std::time::Duration;

use anyhow::Context;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use meada::Meada;
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use surrealdb::types::RecordId;

use crate::signals::ShutdownSignals;

use poll::refresh_snapshot;

pub async fn run_monitor(meada: &Meada, app: MonitorApp) -> anyhow::Result<MonitorApp> {
    let mut terminal = ratatui::init();
    let result = run_monitor_loop(meada, &mut terminal, app).await;
    ratatui::restore();
    result
}

async fn run_monitor_loop(
    meada: &Meada,
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    mut app: MonitorApp,
) -> anyhow::Result<MonitorApp> {
    let mut interval = tokio::time::interval(Duration::from_millis(250));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut shutdown = ShutdownSignals::new()?;

    loop {
        let snapshot = tokio::select! {
            _ = shutdown.recv() => {
                app.phase = MonitorPhase::Quit;
                break;
            }
            snapshot = async {
                interval.tick().await;
                refresh_snapshot(&meada.db, &app.ctx.case_id, &app.ctx.sources).await
            } => snapshot.context("failed to refresh monitor snapshot")?,
        };

        app.snapshot = snapshot;
        app.update_phase();

        terminal
            .draw(|frame| ui::render(&app, frame))
            .context("failed to draw monitor ui")?;

        if event::poll(Duration::ZERO)? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press && key.code == KeyCode::Char('q') {
                    app.phase = MonitorPhase::Quit;
                    break;
                }
            }
        }

        if app.should_exit() {
            tokio::time::sleep(Duration::from_millis(300)).await;
            terminal
                .draw(|frame| ui::render(&app, frame))
                .context("failed to draw final monitor ui")?;
            break;
        }
    }

    Ok(app)
}

pub async fn run_text_monitor(meada: &Meada, mut app: MonitorApp) -> anyhow::Result<MonitorApp> {
    let mut interval = tokio::time::interval(Duration::from_millis(250));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut shutdown = ShutdownSignals::new()?;

    loop {
        let snapshot = tokio::select! {
            _ = shutdown.recv() => {
                app.phase = MonitorPhase::Quit;
                break;
            }
            snapshot = async {
                interval.tick().await;
                refresh_snapshot(&meada.db, &app.ctx.case_id, &app.ctx.sources).await
            } => snapshot.context("failed to refresh monitor snapshot")?,
        };

        app.snapshot = snapshot;
        app.update_phase();

        if app.should_exit() {
            break;
        }
    }

    Ok(app)
}

pub fn make_monitor_context(
    case_name: String,
    case_id: RecordId,
    sources: Vec<SourceMonitorInfo>,
    keep_alive: bool,
    web_ui_url: Option<String>,
) -> MonitorContext {
    MonitorContext {
        case_name,
        case_id,
        sources,
        started_at: std::time::Instant::now(),
        keep_alive,
        web_ui_url,
    }
}
