export type ProcessingStatus = string;
export type JobStatus = string;
export type MonitorPhase = "waiting" | "running" | "done" | "failed";

export interface PaginatedResponse<T> {
  items: T[];
  total: number;
  limit: number;
  offset: number;
}

export interface SearchMatchView {
  field: string;
  snippet?: string | null;
  artifact_id?: string | null;
}

export interface EvidenceSearchHitView {
  score: number;
  evidence: EvidenceView;
  matches: SearchMatchView[];
}

export interface CaseView {
  id: string;
  name: string;
  description?: string | null;
  metadata: Record<string, unknown>;
  created_at: string;
  updated_at: string;
}

export interface SourceView {
  id: string;
  case_id: string;
  name: string;
  config: Record<string, unknown>;
  enabled: boolean;
  created_at: string;
  updated_at: string;
}

export interface EvidenceView {
  id: string;
  case_id: string;
  parent_evidence_id?: string | null;
  source_id: string;
  source_key: string;
  mime_type?: string | null;
  size: number;
  hash_md5: string;
  hash_sha1: string;
  hash_sha256: string;
  storage_key?: string | null;
  storage_size?: number | null;
  storage_content_type?: string | null;
  local_path?: string | null;
  properties: Record<string, unknown>;
  status: ProcessingStatus;
  collected_at: string;
  created_at: string;
  updated_at: string;
}

export interface ArtifactView {
  id: string;
  evidence_id: string;
  artifact_group: string;
  artifact_key: string;
  value: Record<string, unknown>;
  created_at: string;
}

export interface ExtractorRunView {
  id: string;
  evidence_id: string;
  extractor_kind: string;
  status: string;
  artifacts_count: number;
  metrics_duration_ms: number;
  error?: string | null;
  created_at: string;
}

export interface JobView {
  id: string;
  case_id: string;
  topic: string;
  kind: string;
  status: JobStatus;
  attempts: number;
  max_attempts: number;
  worker_id?: string | null;
  leased_until?: string | null;
  started_at?: string | null;
  duration_ms?: number | null;
  last_error?: string | null;
  created_at: string;
  updated_at: string;
}

export interface EvidenceDetailView extends EvidenceView {
  artifacts: ArtifactView[];
  extractor_runs: ExtractorRunView[];
  children: EvidenceView[];
  jobs: JobView[];
}

export interface JobCounts {
  queued: number;
  running: number;
  completed: number;
  dead: number;
}

export interface ExtractorCounts {
  pending: number;
  running: number;
  completed: number;
  failed: number;
  skipped: number;
}

export interface TopicProgress {
  topic: string;
  queued: number;
  running: number;
  completed: number;
  dead: number;
}

export interface SourceLoaderRunView {
  source_id: string;
  source_name: string;
  label: string;
  run_id?: string | null;
  status?: string | null;
  active_paginations: number;
  failed_paginations: number;
}

export interface KindTimingStats {
  kind: string;
  count: number;
  avg_duration_ms: number;
  count_last_hour: number;
}

export interface CaseStatusView {
  case_id: string;
  phase: MonitorPhase;
  evidence_count: number;
  loader_runs: SourceLoaderRunView[];
  jobs: JobCounts;
  extractors: ExtractorCounts;
  loader_timings: KindTimingStats[];
  extractor_timings: KindTimingStats[];
  job_timings: KindTimingStats[];
  topics: TopicProgress[];
}
