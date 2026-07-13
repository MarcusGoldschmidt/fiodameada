DEFINE TABLE case SCHEMAFULL;

DEFINE FIELD name ON case TYPE string;
DEFINE FIELD description ON case TYPE option<string>;
DEFINE FIELD metadata ON case TYPE any;
DEFINE FIELD created_at ON case TYPE datetime;
DEFINE FIELD updated_at ON case TYPE datetime;

DEFINE INDEX case_name ON case FIELDS name;
