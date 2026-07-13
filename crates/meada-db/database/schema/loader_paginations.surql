DEFINE TABLE loader_pagination SCHEMAFULL;

DEFINE FIELD case_id ON loader_pagination TYPE record<case>;
DEFINE FIELD source_id ON loader_pagination TYPE record<source>;
DEFINE FIELD loader_run_id ON loader_pagination TYPE record<loader_run>;
DEFINE FIELD job_id ON loader_pagination TYPE option<record<job>>;
DEFINE FIELD pagination ON loader_pagination TYPE any;
DEFINE FIELD pagination_key ON loader_pagination TYPE string;
DEFINE FIELD pagination_parent_id ON loader_pagination TYPE option<string>;
DEFINE FIELD status ON loader_pagination TYPE string;
DEFINE FIELD items_count ON loader_pagination TYPE int;
DEFINE FIELD pages_count ON loader_pagination TYPE int;
DEFINE FIELD metrics_bytes_collected ON loader_pagination TYPE int;
DEFINE FIELD metrics_run_count ON loader_pagination TYPE int;
DEFINE FIELD metrics_duration_ms ON loader_pagination TYPE int;
DEFINE FIELD started_at ON loader_pagination TYPE option<datetime>;
DEFINE FIELD finished_at ON loader_pagination TYPE option<datetime>;
DEFINE FIELD error ON loader_pagination TYPE option<string>;
DEFINE FIELD error_at ON loader_pagination TYPE option<datetime>;
DEFINE FIELD created_at ON loader_pagination TYPE datetime;
DEFINE FIELD updated_at ON loader_pagination TYPE datetime;

DEFINE INDEX loader_pagination_source_key ON loader_pagination FIELDS case_id, source_id, pagination_key UNIQUE;
DEFINE INDEX loader_pagination_source_status ON loader_pagination FIELDS source_id, status;
DEFINE INDEX loader_pagination_run ON loader_pagination FIELDS loader_run_id;
DEFINE INDEX loader_pagination_case ON loader_pagination FIELDS case_id;
DEFINE INDEX loader_pagination_run_status ON loader_pagination FIELDS loader_run_id, status;
