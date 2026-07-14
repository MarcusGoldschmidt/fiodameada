use rmcp::model::{CallToolResult, ContentBlock};

pub fn ok_json(value: impl serde::Serialize) -> CallToolResult {
    match serde_json::to_string_pretty(&value) {
        Ok(text) => CallToolResult::success(vec![ContentBlock::text(text)]),
        Err(err) => tool_error(format!("failed to serialize response: {err}")),
    }
}

pub fn tool_error(message: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(message.into())])
}

pub fn tool_result<T>(result: anyhow::Result<T>) -> CallToolResult
where
    T: serde::Serialize,
{
    match result {
        Ok(value) => ok_json(value),
        Err(err) => tool_error(err.to_string()),
    }
}

pub fn tool_option<T>(result: anyhow::Result<Option<T>>) -> CallToolResult
where
    T: serde::Serialize,
{
    match result {
        Ok(Some(value)) => ok_json(value),
        Ok(None) => tool_error("not found"),
        Err(err) => tool_error(err.to_string()),
    }
}
