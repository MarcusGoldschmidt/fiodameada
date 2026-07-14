DEFINE TABLE graph_community SCHEMAFULL;

DEFINE FIELD case_id ON graph_community TYPE record<case>;
DEFINE FIELD label ON graph_community TYPE string;
DEFINE FIELD entity_ids ON graph_community TYPE array<record>;
DEFINE FIELD relation_ids ON graph_community TYPE array<record<relation>>;
DEFINE FIELD summary ON graph_community TYPE string;
DEFINE FIELD summary_embedding ON graph_community TYPE option<array<float>>;
DEFINE FIELD member_count ON graph_community TYPE int;
DEFINE FIELD metadata ON graph_community TYPE object;

DEFINE FIELD created_at ON graph_community TYPE datetime;
DEFINE FIELD updated_at ON graph_community TYPE datetime;

DEFINE INDEX community_case ON graph_community FIELDS case_id;
DEFINE INDEX community_label ON graph_community FIELDS case_id, label UNIQUE;
DEFINE INDEX community_summary ON graph_community FIELDS summary
  FULLTEXT ANALYZER meada_search BM25(1.2, 0.75) HIGHLIGHTS;
DEFINE INDEX community_embedding ON graph_community FIELDS summary_embedding
  HNSW DIMENSION 768 DIST COSINE;
