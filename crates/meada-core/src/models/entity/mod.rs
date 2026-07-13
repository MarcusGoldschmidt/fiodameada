mod company;
mod document;
mod event;
mod location;
mod organization;
mod person;
mod role;
mod value;

pub use company::*;
pub use document::*;
pub use event::*;
pub use location::*;
pub use organization::*;
pub use person::*;
pub use role::*;
pub use value::*;

use surrealdb::types::RecordId;

pub trait EntityRecord {
    fn table() -> &'static str;
    fn id(&self) -> &RecordId;
    fn case_id(&self) -> &RecordId;
    fn display_name(&self) -> &str;
}

pub type EntityId = RecordId;
