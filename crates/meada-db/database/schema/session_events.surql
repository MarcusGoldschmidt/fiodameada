DEFINE TABLE session_event SCHEMAFULL;

DEFINE FIELD case_id ON session_event TYPE record<case>;
DEFINE FIELD loader_pagination_id ON session_event TYPE option<record<loader_pagination>>;
DEFINE FIELD extractor_run_id ON session_event TYPE option<record<extractor_run>>;
DEFINE FIELD level ON session_event TYPE string;
DEFINE FIELD message ON session_event TYPE string;
DEFINE FIELD properties ON session_event TYPE any DEFAULT {};
DEFINE FIELD created_at ON session_event TYPE datetime;

DEFINE INDEX session_event_loader_pagination ON session_event FIELDS loader_pagination_id;
DEFINE INDEX session_event_extractor_run ON session_event FIELDS extractor_run_id;
DEFINE INDEX session_event_case ON session_event FIELDS case_id;
