DEFINE TABLE company SCHEMAFULL;

DEFINE FIELD case_id ON company TYPE record<case>;
DEFINE FIELD name ON company TYPE string;
DEFINE FIELD aliases ON company TYPE array<string>;
DEFINE FIELD cnpj ON company TYPE option<string>;
DEFINE FIELD metadata ON company TYPE any;
DEFINE FIELD created_at ON company TYPE datetime;
DEFINE FIELD updated_at ON company TYPE datetime;

DEFINE INDEX company_case ON company FIELDS case_id;
