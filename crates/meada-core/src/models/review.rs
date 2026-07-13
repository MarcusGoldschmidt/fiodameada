use serde::{Deserialize, Serialize};
use surrealdb::types::SurrealValue;

#[derive(SurrealValue, Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[surreal(untagged)]
pub enum ReviewStatus {
    Pending,
    Approved,
    Rejected,
    Superseded,
}
