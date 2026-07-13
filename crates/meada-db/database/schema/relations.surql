DEFINE TABLE relation SCHEMAFULL;

DEFINE FIELD case_id ON relation TYPE record<case>;
DEFINE FIELD kind ON relation TYPE string;
DEFINE FIELD from_id ON relation TYPE record;
DEFINE FIELD to_id ON relation TYPE record;
DEFINE FIELD evidence_ids ON relation TYPE array<record<evidence>>;
DEFINE FIELD mention_ids ON relation TYPE array<record<mention>>;
DEFINE FIELD confidence ON relation TYPE float;
DEFINE FIELD review_status ON relation TYPE string;
DEFINE FIELD justification ON relation TYPE option<string>;
DEFINE FIELD metadata ON relation TYPE any;
DEFINE FIELD created_at ON relation TYPE datetime;
DEFINE FIELD updated_at ON relation TYPE datetime;

DEFINE INDEX relation_from ON relation FIELDS from_id;
DEFINE INDEX relation_to ON relation FIELDS to_id;
DEFINE INDEX relation_kind ON relation FIELDS kind;
DEFINE INDEX relation_review_status ON relation FIELDS review_status;
DEFINE INDEX relation_case ON relation FIELDS case_id;
