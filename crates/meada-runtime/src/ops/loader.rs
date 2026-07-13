use std::cell::RefCell;
use std::rc::Rc;

use deno_core::OpState;
use deno_core::op2;
use deno_error::JsErrorBox;
use meada_loader::{Pagination, PaginationKind};

use crate::loader_bridge::{ItemSpecJs, LoaderSessionBridge};
use crate::loader_params::LoaderParams;

#[op2]
#[serde]
pub fn op_loader_params(state: Rc<RefCell<OpState>>) -> Result<serde_json::Value, JsErrorBox> {
    let op_state = state.borrow();
    let params = op_state.borrow::<LoaderParams>();
    Ok(params.value().clone())
}

#[op2]
#[serde]
pub async fn op_loader_current_pagination(
    state: Rc<RefCell<OpState>>,
) -> Result<Pagination, JsErrorBox> {
    let bridge = state.borrow().borrow::<LoaderSessionBridge>().clone();
    bridge
        .current_pagination()
        .await
        .map_err(|error| JsErrorBox::generic(error.to_string()))
}

#[op2]
pub async fn op_loader_add_page(
    state: Rc<RefCell<OpState>>,
    #[serde] pagination: Pagination,
) -> Result<(), JsErrorBox> {
    let bridge = state.borrow().borrow::<LoaderSessionBridge>().clone();
    bridge
        .add_page(pagination)
        .await
        .map_err(|error| JsErrorBox::generic(error.to_string()))
}

#[op2]
pub async fn op_loader_add_child_page(
    state: Rc<RefCell<OpState>>,
    #[string] key: String,
    #[serde] kind: PaginationKind,
) -> Result<(), JsErrorBox> {
    let bridge = state.borrow().borrow::<LoaderSessionBridge>().clone();
    bridge
        .add_child_page(&key, kind)
        .await
        .map_err(|error| JsErrorBox::generic(error.to_string()))
}

#[op2]
pub async fn op_loader_event(
    state: Rc<RefCell<OpState>>,
    #[string] level: String,
    #[string] message: String,
    #[serde] properties: Option<serde_json::Value>,
) -> Result<(), JsErrorBox> {
    let level = meada_core::SessionEventLevel::parse(&level).ok_or_else(|| {
        JsErrorBox::generic(format!("invalid session event level: {level}"))
    })?;
    let properties = properties.unwrap_or_else(|| serde_json::json!({}));
    let bridge = state.borrow().borrow::<LoaderSessionBridge>().clone();
    bridge
        .event(level, message, properties)
        .await
        .map_err(|error| JsErrorBox::generic(error.to_string()))
}

#[op2]
pub async fn op_loader_add_item(
    state: Rc<RefCell<OpState>>,
    #[serde] spec: ItemSpecJs,
    #[buffer(copy)] data: Vec<u8>,
) -> Result<(), JsErrorBox> {
    let bridge = state.borrow().borrow::<LoaderSessionBridge>().clone();
    bridge
        .add_item(spec, bytes::Bytes::from(data))
        .await
        .map_err(|error| JsErrorBox::generic(error.to_string()))
}
