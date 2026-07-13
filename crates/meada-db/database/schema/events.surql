DEFINE TABLE event SCHEMAFULL;

DEFINE FIELD case_id ON event TYPE record<case>;
DEFINE FIELD title ON event TYPE string;
DEFINE FIELD occurred_at ON event TYPE option<datetime>;
DEFINE FIELD metadata ON event TYPE any;
DEFINE FIELD created_at ON event TYPE datetime;
DEFINE FIELD updated_at ON event TYPE datetime;

DEFINE INDEX event_case ON event FIELDS case_id;
