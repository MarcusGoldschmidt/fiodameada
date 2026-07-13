DEFINE TABLE loader_run SCHEMAFULL;

DEFINE FIELD case_id ON loader_run TYPE record<case>;
DEFINE FIELD source_id ON loader_run TYPE record<source>;
DEFINE FIELD status ON loader_run TYPE string;
DEFINE FIELD started_at ON loader_run TYPE datetime;
DEFINE FIELD finished_at ON loader_run TYPE option<datetime>;
DEFINE FIELD error ON loader_run TYPE option<string>;
DEFINE FIELD error_at ON loader_run TYPE option<datetime>;
DEFINE FIELD created_at ON loader_run TYPE datetime;
DEFINE FIELD updated_at ON loader_run TYPE datetime;

DEFINE INDEX loader_run_source_status ON loader_run FIELDS source_id, status;
DEFINE INDEX loader_run_case ON loader_run FIELDS case_id;
DEFINE INDEX loader_run_source_created ON loader_run FIELDS source_id, created_at;
