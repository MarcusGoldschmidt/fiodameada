DEFINE TABLE mention SCHEMAFULL;

DEFINE FIELD case_id ON mention TYPE record<case>;
DEFINE FIELD entity_id ON mention TYPE record;
DEFINE FIELD evidence_id ON mention TYPE option<record<evidence>>;
DEFINE FIELD root_evidence_id ON mention TYPE option<record<evidence>>;
DEFINE FIELD artifact_id ON mention TYPE option<record<artifact>>;
DEFINE FIELD span_start ON mention TYPE option<int>;
DEFINE FIELD span_end ON mention TYPE option<int>;
DEFINE FIELD span_text ON mention TYPE option<string>;
DEFINE FIELD confidence ON mention TYPE option<float>;
DEFINE FIELD extractor ON mention TYPE string;
DEFINE FIELD created_at ON mention TYPE datetime;

DEFINE INDEX mention_entity ON mention FIELDS entity_id;
DEFINE INDEX mention_evidence ON mention FIELDS evidence_id;
DEFINE INDEX mention_root ON mention FIELDS root_evidence_id;
DEFINE INDEX mention_case ON mention FIELDS case_id;
