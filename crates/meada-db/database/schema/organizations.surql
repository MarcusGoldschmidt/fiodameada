DEFINE TABLE organization SCHEMAFULL;

DEFINE FIELD case_id ON organization TYPE record<case>;
DEFINE FIELD name ON organization TYPE string;
DEFINE FIELD kind ON organization TYPE string;
DEFINE FIELD metadata ON organization TYPE any;
DEFINE FIELD created_at ON organization TYPE datetime;
DEFINE FIELD updated_at ON organization TYPE datetime;

DEFINE INDEX organization_case ON organization FIELDS case_id;
