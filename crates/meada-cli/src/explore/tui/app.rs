use meada::core::{Case, Evidence, Source};

use meada_api::{ArtifactView, EvidenceDetailView};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailTab {
    Summary,
    Artifacts,
    ExtractorRuns,
    Children,
    Jobs,
}

impl DetailTab {
    pub fn next(self) -> Self {
        match self {
            Self::Summary => Self::Artifacts,
            Self::Artifacts => Self::ExtractorRuns,
            Self::ExtractorRuns => Self::Children,
            Self::Children => Self::Jobs,
            Self::Jobs => Self::Summary,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Summary => "summary",
            Self::Artifacts => "artifacts",
            Self::ExtractorRuns => "extractors",
            Self::Children => "children",
            Self::Jobs => "jobs",
        }
    }
}

#[derive(Debug, Clone)]
pub enum View {
    Cases,
    Sources {
        case_id: surrealdb::types::RecordId,
        case_name: String,
    },
    Evidences {
        _case_id: surrealdb::types::RecordId,
        source_id: surrealdb::types::RecordId,
        source_name: String,
    },
    EvidenceDetail {
        evidence_id: surrealdb::types::RecordId,
    },
    ArtifactDetail {
        artifact_id: surrealdb::types::RecordId,
    },
}

pub struct ExploreApp {
    pub view_stack: Vec<View>,
    pub selected: usize,
    pub detail_tab: DetailTab,
    pub detail_artifact_selected: usize,
    pub cases: Vec<Case>,
    pub sources: Vec<Source>,
    pub evidences: Vec<Evidence>,
    pub evidence_detail: Option<EvidenceDetailView>,
    pub artifact_detail: Option<ArtifactView>,
    pub status: String,
    pub quit: bool,
}

impl ExploreApp {
    pub fn new() -> Self {
        Self {
            view_stack: vec![View::Cases],
            selected: 0,
            detail_tab: DetailTab::Summary,
            detail_artifact_selected: 0,
            cases: Vec::new(),
            sources: Vec::new(),
            evidences: Vec::new(),
            evidence_detail: None,
            artifact_detail: None,
            status: String::new(),
            quit: false,
        }
    }

    pub fn current_view(&self) -> &View {
        self.view_stack
            .last()
            .expect("explore view stack must not be empty")
    }

    pub fn list_len(&self) -> usize {
        match self.current_view() {
            View::Cases => self.cases.len(),
            View::Sources { .. } => self.sources.len(),
            View::Evidences { .. } => self.evidences.len(),
            View::EvidenceDetail { .. } if self.detail_tab == DetailTab::Artifacts => self
                .evidence_detail
                .as_ref()
                .map(|d| d.artifacts.len())
                .unwrap_or(0),
            View::EvidenceDetail { .. } | View::ArtifactDetail { .. } => 0,
        }
    }

    pub fn clamp_selection(&mut self) {
        let len = self.list_len();
        if len == 0 {
            if matches!(self.current_view(), View::EvidenceDetail { .. })
                && self.detail_tab == DetailTab::Artifacts
            {
                self.detail_artifact_selected = 0;
            } else {
                self.selected = 0;
            }
        } else if matches!(self.current_view(), View::EvidenceDetail { .. })
            && self.detail_tab == DetailTab::Artifacts
        {
            if self.detail_artifact_selected >= len {
                self.detail_artifact_selected = len - 1;
            }
        } else if self.selected >= len {
            self.selected = len - 1;
        }
    }

    pub fn move_up(&mut self) {
        if matches!(self.current_view(), View::EvidenceDetail { .. })
            && self.detail_tab == DetailTab::Artifacts
        {
            if self.detail_artifact_selected > 0 {
                self.detail_artifact_selected -= 1;
            }
        } else if self.selected > 0 {
            self.selected -= 1;
        }
    }

    pub fn move_down(&mut self) {
        if matches!(self.current_view(), View::EvidenceDetail { .. })
            && self.detail_tab == DetailTab::Artifacts
        {
            if self.detail_artifact_selected + 1 < self.list_len() {
                self.detail_artifact_selected += 1;
            }
        } else if self.selected + 1 < self.list_len() {
            self.selected += 1;
        }
    }

    pub fn next_detail_tab(&mut self) {
        self.detail_tab = self.detail_tab.next();
        self.detail_artifact_selected = 0;
        self.clamp_selection();
    }

    pub fn go_back(&mut self) -> bool {
        if self.view_stack.len() > 1 {
            self.view_stack.pop();
            self.selected = 0;
            self.detail_tab = DetailTab::Summary;
            self.detail_artifact_selected = 0;
            self.evidence_detail = None;
            self.artifact_detail = None;
            true
        } else {
            false
        }
    }
}
