use std::time::{Duration, Instant};

use meada::core::LoaderRunStatus;
use meada_api::{MonitorSnapshot, SourceMonitorInfo, status_label as api_status_label};
use surrealdb::types::RecordId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorPhase {
    Waiting,
    Running,
    Done,
    Failed,
    Quit,
}

#[derive(Debug, Clone)]
pub struct MonitorContext {
    pub case_name: String,
    pub case_id: RecordId,
    pub sources: Vec<SourceMonitorInfo>,
    pub started_at: Instant,
    pub keep_alive: bool,
    pub web_ui_url: Option<String>,
}

pub struct MonitorApp {
    pub ctx: MonitorContext,
    pub phase: MonitorPhase,
    pub snapshot: MonitorSnapshot,
}

impl MonitorApp {
    pub fn new(ctx: MonitorContext) -> Self {
        Self {
            ctx,
            phase: MonitorPhase::Waiting,
            snapshot: MonitorSnapshot::default(),
        }
    }

    pub fn elapsed(&self) -> Duration {
        self.ctx.started_at.elapsed()
    }

    pub fn pipeline_idle(&self) -> bool {
        let jobs_active = self.snapshot.jobs.queued + self.snapshot.jobs.running;
        let extractors_active = self.snapshot.extractors.pending + self.snapshot.extractors.running;
        jobs_active == 0 && extractors_active == 0
    }

    pub fn all_runs_terminal(&self) -> bool {
        !self.ctx.sources.is_empty()
            && self.snapshot.loader_runs.len() == self.ctx.sources.len()
            && self
                .snapshot
                .loader_runs
                .iter()
                .all(|run| matches!(run.status, Some(LoaderRunStatus::Completed)))
    }

    pub fn any_run_failed(&self) -> bool {
        self.snapshot.loader_runs.iter().any(|run| {
            matches!(
                run.status,
                Some(LoaderRunStatus::Failed) | Some(LoaderRunStatus::Cancelled)
            )
        })
    }

    pub fn should_exit(&self) -> bool {
        if self.ctx.keep_alive {
            return matches!(self.phase, MonitorPhase::Quit);
        }

        match self.phase {
            MonitorPhase::Quit | MonitorPhase::Failed => true,
            MonitorPhase::Done => true,
            MonitorPhase::Waiting | MonitorPhase::Running => {
                if self.any_run_failed() {
                    return true;
                }

                if self.all_runs_terminal() {
                    return self.pipeline_idle();
                }

                false
            }
        }
    }

    pub fn update_phase(&mut self) {
        if self.phase == MonitorPhase::Quit {
            return;
        }

        if self.any_run_failed() {
            self.phase = MonitorPhase::Failed;
            return;
        }

        if self.all_runs_terminal() && self.pipeline_idle() {
            self.phase = MonitorPhase::Done;
            return;
        }

        if self.snapshot.loader_runs.iter().any(|run| {
            matches!(
                run.status,
                Some(LoaderRunStatus::Running) | Some(LoaderRunStatus::Completed)
            )
        }) {
            self.phase = MonitorPhase::Running;
            return;
        }

        self.phase = MonitorPhase::Waiting;
    }
}

pub fn status_label(status: &LoaderRunStatus) -> &'static str {
    api_status_label(status)
}
