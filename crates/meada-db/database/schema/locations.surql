DEFINE TABLE location SCHEMAFULL;

DEFINE FIELD case_id ON location TYPE record<case>;
DEFINE FIELD name ON location TYPE string;
DEFINE FIELD geo ON location TYPE any;
DEFINE FIELD metadata ON location TYPE any;
DEFINE FIELD created_at ON location TYPE datetime;
DEFINE FIELD updated_at ON location TYPE datetime;

DEFINE INDEX location_case ON location FIELDS case_id;
