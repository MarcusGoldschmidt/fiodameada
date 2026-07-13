DEFINE TABLE document SCHEMAFULL;

DEFINE FIELD case_id ON document TYPE record<case>;
DEFINE FIELD title ON document TYPE string;
DEFINE FIELD doc_type ON document TYPE string;
DEFINE FIELD date ON document TYPE option<datetime>;
DEFINE FIELD parties ON document TYPE array<record>;
DEFINE FIELD signed_at ON document TYPE option<datetime>;
DEFINE FIELD extra ON document TYPE any;
DEFINE FIELD metadata ON document TYPE any;
DEFINE FIELD created_at ON document TYPE datetime;
DEFINE FIELD updated_at ON document TYPE datetime;

DEFINE INDEX document_case ON document FIELDS case_id;
