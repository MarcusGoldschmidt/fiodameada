DEFINE TABLE value SCHEMAFULL;

DEFINE FIELD case_id ON value TYPE record<case>;
DEFINE FIELD amount ON value TYPE float;
DEFINE FIELD currency ON value TYPE string;
DEFINE FIELD date ON value TYPE option<datetime>;
DEFINE FIELD metadata ON value TYPE any;
DEFINE FIELD created_at ON value TYPE datetime;
DEFINE FIELD updated_at ON value TYPE datetime;

DEFINE INDEX value_case ON value FIELDS case_id;
