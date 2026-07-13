DEFINE TABLE person SCHEMAFULL;

DEFINE FIELD case_id ON person TYPE record<case>;
DEFINE FIELD name ON person TYPE string;
DEFINE FIELD aliases ON person TYPE array<string>;
DEFINE FIELD identifiers ON person TYPE any;
DEFINE FIELD metadata ON person TYPE any;
DEFINE FIELD created_at ON person TYPE datetime;
DEFINE FIELD updated_at ON person TYPE datetime;

DEFINE INDEX person_case ON person FIELDS case_id;
