use std::collections::HashMap;

use reqwest::Client;
use serde::Serialize;

use super::document::StoredResponse;

pub const DEFAULT_TIMEOUT_MS: u64 = 30_000;
pub const MAX_RESPONSE_BYTES: usize = 10 * 1024 * 1024;
pub const DEFAULT_USER_AGENT: &str =
    "Mozilla/5.0 (compatible; Meada/0.1; +https://github.com/fiodameada/meada)";

#[derive(Debug, Clone, Serialize)]
pub struct RequestResult {
    pub handle: u32,
    pub url: String,
    pub status: u16,
    pub content_type: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScrapedElement {
    pub tag: String,
    pub text: String,
    pub html: String,
    pub attributes: HashMap<String, String>,
}

impl ScrapedElement {
    pub fn attr(&self, name: &str) -> Option<String> {
        self.attributes.get(name).cloned()
    }

    pub fn select(&self, selector: &str) -> Result<Vec<ScrapedElement>, String> {
        super::document::select_fragment(&self.html, selector)
    }

    pub fn select_one(&self, selector: &str) -> Result<Option<ScrapedElement>, String> {
        super::document::select_one_fragment(&self.html, selector)
    }
}

pub struct ScraperState {
    client: Client,
    responses: HashMap<u32, StoredResponse>,
    next_handle: u32,
}

impl Default for ScraperState {
    fn default() -> Self {
        Self {
            client: Client::builder()
                .redirect(reqwest::redirect::Policy::limited(10))
                .user_agent(DEFAULT_USER_AGENT)
                .build()
                .expect("failed to build reqwest client"),
            responses: HashMap::new(),
            next_handle: 1,
        }
    }
}

impl ScraperState {
    pub fn client(&self) -> &Client {
        &self.client
    }

    pub fn response(&self, handle: u32) -> Option<&StoredResponse> {
        self.responses.get(&handle)
    }

    pub fn insert_response(&mut self, response: StoredResponse) -> u32 {
        let handle = self.next_handle;
        self.next_handle = self.next_handle.wrapping_add(1);
        self.responses.insert(handle, response);
        handle
    }
}
