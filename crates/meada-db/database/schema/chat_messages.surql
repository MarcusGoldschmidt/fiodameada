DEFINE TABLE chat_message SCHEMAFULL;

DEFINE FIELD case_id ON chat_message TYPE record<case>;
DEFINE FIELD role ON chat_message TYPE string;
DEFINE FIELD content ON chat_message TYPE string;
DEFINE FIELD metadata ON chat_message TYPE any DEFAULT {};
DEFINE FIELD created_at ON chat_message TYPE datetime;

DEFINE INDEX chat_message_case ON chat_message FIELDS case_id;
DEFINE INDEX chat_message_case_created ON chat_message FIELDS case_id, created_at;
