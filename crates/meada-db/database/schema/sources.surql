DEFINE TABLE source SCHEMAFULL;

DEFINE FIELD case_id ON source TYPE record<case>;
DEFINE FIELD name ON source TYPE string;
DEFINE FIELD config ON source TYPE any;
DEFINE FIELD enabled ON source TYPE bool;
DEFINE FIELD schedule ON source TYPE option<string>;
DEFINE FIELD created_at ON source TYPE datetime;
DEFINE FIELD updated_at ON source TYPE datetime;

DEFINE INDEX source_case ON source FIELDS case_id;
