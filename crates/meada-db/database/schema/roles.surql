DEFINE TABLE role SCHEMAFULL;

DEFINE FIELD case_id ON role TYPE record<case>;
DEFINE FIELD title ON role TYPE string;
DEFINE FIELD metadata ON role TYPE any;
DEFINE FIELD created_at ON role TYPE datetime;
DEFINE FIELD updated_at ON role TYPE datetime;

DEFINE INDEX role_case ON role FIELDS case_id;
