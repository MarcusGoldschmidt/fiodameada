DEFINE TABLE job SCHEMAFULL;

DEFINE FIELD case_id ON job TYPE record<case>;
DEFINE FIELD topic ON job TYPE string;
DEFINE FIELD kind ON job TYPE string;
DEFINE FIELD status ON job TYPE string;
DEFINE FIELD payload ON job TYPE any;
DEFINE FIELD attempts ON job TYPE int;
DEFINE FIELD max_attempts ON job TYPE int;
DEFINE FIELD worker_id ON job TYPE option<string>;
DEFINE FIELD leased_until ON job TYPE option<datetime>;
DEFINE FIELD available_at ON job TYPE datetime;
DEFINE FIELD last_error ON job TYPE option<string>;
DEFINE FIELD started_at ON job TYPE option<datetime>;
DEFINE FIELD duration_ms ON job TYPE option<int>;
DEFINE FIELD created_at ON job TYPE datetime;
DEFINE FIELD updated_at ON job TYPE datetime;

DEFINE INDEX job_claim ON job FIELDS topic, status, available_at;
DEFINE INDEX job_case ON job FIELDS case_id;
DEFINE INDEX job_lease_recovery ON job FIELDS status, leased_until;
DEFINE INDEX job_case_status ON job FIELDS case_id, status;
