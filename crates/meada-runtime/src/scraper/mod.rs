mod document;
mod state;

pub use document::{StoredResponse, select_fragment, select_one_fragment};
pub use state::{
    RequestResult, ScraperState, ScrapedElement, DEFAULT_TIMEOUT_MS, MAX_RESPONSE_BYTES,
};
