mod app;
mod data;
mod ui;

use std::io;
use std::time::Duration;

use anyhow::Context;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use meada::DB;
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use crate::signals::ShutdownSignals;

use app::{ExploreApp, View};
use data::{drill_in, refresh};

pub async fn run_browser(db: &DB) -> anyhow::Result<()> {
    let mut terminal = ratatui::init();
    let result = run_loop(db, &mut terminal).await;
    ratatui::restore();
    result
}

async fn run_loop(
    db: &DB,
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
) -> anyhow::Result<()> {
    let mut app = ExploreApp::new();
    let mut shutdown = ShutdownSignals::new()?;

    refresh(&mut app, db)
        .await
        .context("failed to refresh initial data")?;

    loop {
        tokio::select! {
            _ = shutdown.recv() => {
                app.quit = true;
                break;
            }
            _ = tokio::time::sleep(Duration::from_millis(100)) => {
                terminal
                    .draw(|frame| ui::render(&app, frame))
                    .context("failed to draw explore ui")?;

                if event::poll(Duration::ZERO)? {
                    if let Event::Key(key) = event::read()? {
                        if key.kind != KeyEventKind::Press {
                            continue;
                        }

                        if key.code == KeyCode::Char('c') && key.modifiers.contains(event::KeyModifiers::CONTROL) {
                            app.quit = true;
                            break;
                        }

                        match key.code {
                            KeyCode::Char('q') => {
                                app.quit = true;
                                break;
                            }
                            KeyCode::Up | KeyCode::Char('k') => app.move_up(),
                            KeyCode::Down | KeyCode::Char('j') => app.move_down(),
                            KeyCode::Enter => {
                                 drill_in(&mut app, db).await.context("failed to drill in")?;
                            }
                            KeyCode::Esc | KeyCode::Backspace => {
                                if app.go_back() {
                                    refresh(&mut app, db).await.context("failed to refresh after back")?;
                                }else{
                                    app.quit = true;
                                    break;
                                }
                            }
                            KeyCode::Char('c') => {
                                app.quit = true;
                                break;
                            }
                            KeyCode::Tab => {
                                if matches!(app.current_view(), View::EvidenceDetail { .. }) {
                                    app.next_detail_tab();
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        if app.quit {
            break;
        }
    }

    Ok(())
}
