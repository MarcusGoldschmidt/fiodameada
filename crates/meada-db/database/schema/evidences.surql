DEFINE TABLE evidence SCHEMAFULL;

DEFINE FIELD case_id ON evidence TYPE record<case>;
DEFINE FIELD parent_evidence_id ON evidence TYPE option<record<evidence>>;
DEFINE FIELD source_id ON evidence TYPE record<source>;
DEFINE FIELD source_key ON evidence TYPE string;
DEFINE FIELD hash_md5 ON evidence TYPE string;
DEFINE FIELD hash_sha1 ON evidence TYPE string;
DEFINE FIELD hash_sha256 ON evidence TYPE string;
DEFINE FIELD storage_key ON evidence TYPE option<string>;
DEFINE FIELD storage_size ON evidence TYPE option<int>;
DEFINE FIELD storage_content_type ON evidence TYPE option<string>;
DEFINE FIELD local_path ON evidence TYPE option<string>;
DEFINE FIELD mime_type ON evidence TYPE option<string>;
DEFINE FIELD size ON evidence TYPE int;
DEFINE FIELD properties ON evidence TYPE any;
DEFINE FIELD search_text ON evidence TYPE option<string>;
DEFINE FIELD status ON evidence TYPE string;
DEFINE FIELD collected_at ON evidence TYPE datetime;
DEFINE FIELD created_at ON evidence TYPE datetime;
DEFINE FIELD updated_at ON evidence TYPE datetime;

DEFINE INDEX evidence_source_key ON evidence FIELDS case_id, source_id, source_key UNIQUE;
DEFINE INDEX evidence_hash_sha256 ON evidence FIELDS hash_sha256;
DEFINE INDEX evidence_status ON evidence FIELDS status;
DEFINE INDEX evidence_case ON evidence FIELDS case_id;
DEFINE INDEX evidence_source ON evidence FIELDS source_id;
DEFINE INDEX evidence_parent ON evidence FIELDS parent_evidence_id;
DEFINE INDEX evidence_search ON evidence FIELDS search_text FULLTEXT ANALYZER meada_search BM25(1.2, 0.75) HIGHLIGHTS;
