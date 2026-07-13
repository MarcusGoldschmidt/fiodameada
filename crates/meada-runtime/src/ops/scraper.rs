use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use deno_core::OpState;
use deno_core::op2;
use deno_error::JsErrorBox;
use reqwest::Method;

use crate::scraper::{
    DEFAULT_TIMEOUT_MS, MAX_RESPONSE_BYTES, RequestResult, ScraperState, ScrapedElement,
    StoredResponse,
};

#[derive(Debug, Clone, serde::Deserialize)]
pub struct RequestOptionsJs {
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub headers: Option<std::collections::HashMap<String, String>>,
    #[serde(default)]
    pub timeout_ms: Option<u64>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub json: Option<serde_json::Value>,
}

#[op2]
#[serde]
pub async fn op_scraper_request(
    state: Rc<RefCell<OpState>>,
    #[string] url: String,
    #[serde] options: Option<RequestOptionsJs>,
) -> Result<RequestResult, JsErrorBox> {
    let client = {
        let op_state = state.borrow();
        let scraper = op_state.borrow::<ScraperState>();
        scraper.client().clone()
    };

    let options = options.unwrap_or(RequestOptionsJs {
        method: None,
        headers: None,
        timeout_ms: None,
        body: None,
        json: None,
    });

    let timeout_ms = options.timeout_ms.unwrap_or(DEFAULT_TIMEOUT_MS);
    let method = parse_method(options.method.as_deref().unwrap_or("GET"))?;

    let mut request = client
        .request(method, &url)
        .timeout(Duration::from_millis(timeout_ms));

    if let Some(json) = options.json {
        request = request.json(&json);
    } else if let Some(body) = options.body {
        request = request.body(body);
    }

    if let Some(headers) = options.headers {
        for (name, value) in headers {
            request = request.header(name, value);
        }
    }

    let response = request.send().await.map_err(js_error)?;
    let status = response.status().as_u16();
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);

    let body = response.bytes().await.map_err(js_error)?;
    if body.len() > MAX_RESPONSE_BYTES {
        return Err(JsErrorBox::generic(format!(
            "response exceeds max size of {MAX_RESPONSE_BYTES} bytes"
        )));
    }

    let stored = StoredResponse::new(url.clone(), status, content_type.clone(), body);
    let handle = {
        let mut op_state = state.borrow_mut();
        let scraper = op_state.borrow_mut::<ScraperState>();
        scraper.insert_response(stored)
    };

    Ok(RequestResult {
        handle,
        url,
        status,
        content_type,
    })
}

#[op2]
#[buffer]
pub fn op_scraper_bytes(
    state: Rc<RefCell<OpState>>,
    #[smi] handle: u32,
) -> Result<Vec<u8>, JsErrorBox> {
    let op_state = state.borrow();
    let scraper = op_state.borrow::<ScraperState>();
    let response = scraper
        .response(handle)
        .ok_or_else(|| JsErrorBox::generic(format!("invalid response handle: {handle}")))?;
    Ok(response.bytes().to_vec())
}

#[op2]
#[string]
pub fn op_scraper_text(
    state: Rc<RefCell<OpState>>,
    #[smi] handle: u32,
) -> Result<String, JsErrorBox> {
    let op_state = state.borrow();
    let scraper = op_state.borrow::<ScraperState>();
    let response = scraper
        .response(handle)
        .ok_or_else(|| JsErrorBox::generic(format!("invalid response handle: {handle}")))?;
    response.text().map_err(JsErrorBox::generic)
}

#[op2]
#[serde]
pub fn op_scraper_json(
    state: Rc<RefCell<OpState>>,
    #[smi] handle: u32,
) -> Result<serde_json::Value, JsErrorBox> {
    let op_state = state.borrow();
    let scraper = op_state.borrow::<ScraperState>();
    let response = scraper
        .response(handle)
        .ok_or_else(|| JsErrorBox::generic(format!("invalid response handle: {handle}")))?;
    response.json().map_err(JsErrorBox::generic)
}

#[op2]
#[serde]
pub fn op_scraper_select(
    state: Rc<RefCell<OpState>>,
    #[smi] handle: u32,
    #[string] selector: String,
) -> Result<Vec<ScrapedElement>, JsErrorBox> {
    let op_state = state.borrow();
    let scraper = op_state.borrow::<ScraperState>();
    let response = scraper
        .response(handle)
        .ok_or_else(|| JsErrorBox::generic(format!("invalid response handle: {handle}")))?;
    response.select(&selector).map_err(JsErrorBox::generic)
}

#[op2]
#[serde]
pub fn op_scraper_select_one(
    state: Rc<RefCell<OpState>>,
    #[smi] handle: u32,
    #[string] selector: String,
) -> Result<Option<ScrapedElement>, JsErrorBox> {
    let op_state = state.borrow();
    let scraper = op_state.borrow::<ScraperState>();
    let response = scraper
        .response(handle)
        .ok_or_else(|| JsErrorBox::generic(format!("invalid response handle: {handle}")))?;
    response
        .select_one(&selector)
        .map_err(JsErrorBox::generic)
}

#[op2]
#[serde]
pub fn op_scraper_element_select(
    #[string] html: String,
    #[string] selector: String,
) -> Result<Vec<ScrapedElement>, JsErrorBox> {
    crate::scraper::select_fragment(&html, &selector).map_err(JsErrorBox::generic)
}

#[op2]
#[serde]
pub fn op_scraper_element_select_one(
    #[string] html: String,
    #[string] selector: String,
) -> Result<Option<ScrapedElement>, JsErrorBox> {
    crate::scraper::select_one_fragment(&html, &selector).map_err(JsErrorBox::generic)
}

fn parse_method(method: &str) -> Result<Method, JsErrorBox> {
    Method::from_bytes(method.as_bytes())
        .map_err(|_| JsErrorBox::generic(format!("unsupported HTTP method: {method}")))
}

fn js_error(error: reqwest::Error) -> JsErrorBox {
    JsErrorBox::generic(error.to_string())
}
