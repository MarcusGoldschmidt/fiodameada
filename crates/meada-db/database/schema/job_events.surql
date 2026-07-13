DEFINE TABLE job_event SCHEMAFULL;

DEFINE FIELD case_id ON job_event TYPE record<case>;
DEFINE FIELD job_id ON job_event TYPE record<job>;
DEFINE FIELD event ON job_event TYPE string;
DEFINE FIELD payload ON job_event TYPE any;
DEFINE FIELD created_at ON job_event TYPE datetime;

DEFINE INDEX job_event_job ON job_event FIELDS job_id;
DEFINE INDEX job_event_case ON job_event FIELDS case_id;
