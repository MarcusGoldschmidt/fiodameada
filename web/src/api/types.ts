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

export interface JobEventView {
  id: string;
  job_id: string;
  event: string;
  payload: unknown;
  created_at: string;
}

export interface JobDetailView extends JobView {
  payload: unknown;
  events: JobEventView[];
}

export interface EvidenceDetailView extends EvidenceView {
  artifacts: ArtifactView[];
  extractor_runs: ExtractorRunView[];
  children: EvidenceView[];
  jobs: JobView[];
  chunks: ChunkView[];
  mentions: EvidenceMentionView[];
  relations: RelationView[];
}

export interface ChunkView {
  id: string;
  chunk_index: number;
  text: string;
  span_start: number;
  span_end: number;
  source_kind: string;
  artifact_id?: string | null;
  has_embedding: boolean;
  embedding_model?: string | null;
}

export interface EvidenceMentionView {
  id: string;
  entity_id: string;
  entity_type: string;
  entity_display_name: string;
  artifact_id?: string | null;
  span_text: string;
  span_start: number;
  span_end: number;
  confidence: number;
  extractor: string;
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

export type RelationKind =
  | "WorksAt"
  | "Owns"
  | "Mentions"
  | "AppearsIn"
  | "PartyTo"
  | "HasValue"
  | "Involves"
  | "LocatedAt"
  | "RelatedTo";

export type ReviewStatus = "Pending" | "Approved" | "Rejected" | "Superseded";

export interface EntityView {
  id: string;
  entity_type: string;
  display_name: string;
  table: string;
}

export interface MentionView {
  id: string;
  entity_id: string;
  evidence_id?: string | null;
  artifact_id?: string | null;
  span_text: string;
  confidence: number;
  extractor: string;
}

export interface EntityDetailView {
  id: string;
  entity_type: string;
  display_name: string;
  table: string;
  data: Record<string, unknown>;
  mentions: MentionView[];
}

export interface RelationView {
  id: string;
  kind: RelationKind;
  from_id: string;
  to_id: string;
  evidence_ids: string[];
  mention_ids: string[];
  confidence: number;
  review_status: ReviewStatus;
  justification?: string | null;
}

export interface GraphNode {
  id: string;
  entity_type: string;
  display_name: string;
}

export interface GraphLink {
  id: string;
  source: string;
  target: string;
  kind: RelationKind;
  confidence: number;
  review_status: ReviewStatus;
}

export interface GraphData {
  nodes: GraphNode[];
  links: GraphLink[];
}

export type ChatMessageRole = "user" | "assistant";

export type RetrieveMode =
  | "keyword"
  | "semantic"
  | "hybrid"
  | "hybrid_graph"
  | "global_graph";

export interface RagCitationView {
  chunk_id: string;
  evidence_id: string;
  artifact_id?: string | null;
  quote: string;
  confidence: number;
  source_key?: string | null;
  entity_ids?: string[];
  relation_ids?: string[];
}

export interface TextSpanView {
  start: number;
  end: number;
  text: string;
}

export interface ChunkHitView {
  score: number;
  text: string;
  chunk_id: string;
  evidence_id: string;
  artifact_id?: string | null;
  source_key: string;
  span: TextSpanView;
}

export interface GraphContextHit {
  score: number;
  kind: "fact" | "community";
  text: string;
  entity_ids?: string[];
  relation_ids?: string[];
  community_id?: string | null;
}

export interface AskToolingView {
  requested_mode: RetrieveMode;
  effective_mode: RetrieveMode;
  top_k: number;
  model: string;
  justification: string;
  hits: ChunkHitView[];
  graph_context: GraphContextHit[];
}

export interface ChatMessageMetadata {
  citations?: RagCitationView[];
  tooling?: AskToolingView;
}

export interface ChatMessageView {
  id: string;
  role: ChatMessageRole;
  content: string;
  metadata?: ChatMessageMetadata | null;
  created_at: string;
}

export interface ChatSendRequest {
  query: string;
  top_k?: number;
  mode?: RetrieveMode;
}

export interface ChatSendResponse {
  user_message: ChatMessageView;
  assistant_message: ChatMessageView;
}
