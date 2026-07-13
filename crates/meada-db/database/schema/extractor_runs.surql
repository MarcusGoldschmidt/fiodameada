DEFINE TABLE extractor_run SCHEMAFULL;

DEFINE FIELD case_id ON extractor_run TYPE record<case>;
DEFINE FIELD evidence_id ON extractor_run TYPE record<evidence>;
DEFINE FIELD extractor_kind ON extractor_run TYPE string;
DEFINE FIELD job_id ON extractor_run TYPE option<record<job>>;
DEFINE FIELD status ON extractor_run TYPE string;
DEFINE FIELD artifacts_count ON extractor_run TYPE int;
DEFINE FIELD metrics_duration_ms ON extractor_run TYPE int;
DEFINE FIELD started_at ON extractor_run TYPE option<datetime>;
DEFINE FIELD finished_at ON extractor_run TYPE option<datetime>;
DEFINE FIELD error ON extractor_run TYPE option<string>;
DEFINE FIELD error_at ON extractor_run TYPE option<datetime>;
DEFINE FIELD created_at ON extractor_run TYPE datetime;
DEFINE FIELD updated_at ON extractor_run TYPE datetime;

DEFINE INDEX extractor_run_key ON extractor_run FIELDS case_id, evidence_id, extractor_kind UNIQUE;
DEFINE INDEX extractor_run_evidence_status ON extractor_run FIELDS evidence_id, status;
DEFINE INDEX extractor_run_case_status ON extractor_run FIELDS case_id, status;
