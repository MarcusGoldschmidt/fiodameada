DEFINE TABLE artifact SCHEMAFULL;

DEFINE FIELD case_id ON artifact TYPE record<case>;
DEFINE FIELD evidence_id ON artifact TYPE record<evidence>;
DEFINE FIELD root_evidence_id ON artifact TYPE option<record<evidence>>;
DEFINE FIELD artifact_group ON artifact TYPE string;
DEFINE FIELD artifact_key ON artifact TYPE string;
DEFINE FIELD value ON artifact TYPE any;
DEFINE FIELD properties ON artifact TYPE any;
DEFINE FIELD search_text ON artifact TYPE option<string>;
DEFINE FIELD created_at ON artifact TYPE datetime;

DEFINE INDEX artifact_evidence ON artifact FIELDS evidence_id;
DEFINE INDEX artifact_root ON artifact FIELDS root_evidence_id;
DEFINE INDEX artifact_evidence_key ON artifact FIELDS evidence_id, artifact_key UNIQUE;
DEFINE INDEX artifact_evidence_group ON artifact FIELDS evidence_id, artifact_group;
DEFINE INDEX artifact_case ON artifact FIELDS case_id;
DEFINE INDEX artifact_search ON artifact FIELDS search_text FULLTEXT ANALYZER meada_search BM25(1.2, 0.75) HIGHLIGHTS;
