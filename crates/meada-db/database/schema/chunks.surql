DEFINE TABLE chunk SCHEMAFULL;

DEFINE FIELD case_id ON chunk TYPE record<case>;
DEFINE FIELD evidence_id ON chunk TYPE record<evidence>;
DEFINE FIELD artifact_id ON chunk TYPE option<record<artifact>>;

DEFINE FIELD chunk_index ON chunk TYPE int;
DEFINE FIELD text ON chunk TYPE string;
DEFINE FIELD span_start ON chunk TYPE int;
DEFINE FIELD span_end ON chunk TYPE int;
DEFINE FIELD source_kind ON chunk TYPE string;
DEFINE FIELD content_hash ON chunk TYPE string;

DEFINE FIELD embedding ON chunk TYPE option<array<float>>;
DEFINE FIELD embedding_model ON chunk TYPE option<string>;

DEFINE FIELD search_text ON chunk TYPE string;

DEFINE FIELD created_at ON chunk TYPE datetime;
DEFINE FIELD updated_at ON chunk TYPE datetime;

DEFINE INDEX chunk_case ON chunk FIELDS case_id;
DEFINE INDEX chunk_evidence ON chunk FIELDS evidence_id;
DEFINE INDEX chunk_artifact ON chunk FIELDS artifact_id;
DEFINE INDEX chunk_case_evidence ON chunk FIELDS case_id, evidence_id;
DEFINE INDEX chunk_source ON chunk FIELDS case_id, evidence_id, artifact_id, source_kind;
DEFINE INDEX chunk_content ON chunk FIELDS case_id, evidence_id, artifact_id, chunk_index, content_hash UNIQUE;
DEFINE INDEX chunk_search ON chunk FIELDS search_text
  FULLTEXT ANALYZER meada_search BM25(1.2, 0.75) HIGHLIGHTS;

DEFINE INDEX chunk_embedding ON chunk FIELDS embedding
  HNSW DIMENSION 768 DIST COSINE;
