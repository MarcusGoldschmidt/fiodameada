use meada_core::LlmCallDraft;
use serde_json::Value;
use std::time::Instant;

pub fn mock_draft(
    provider: &str,
    model: &str,
    temperature: Option<f64>,
    prompt: String,
    parsed_output: Value,
) -> LlmCallDraft {
    let raw_response = parsed_output.to_string();
    LlmCallDraft {
        provider: provider.to_string(),
        model: model.to_string(),
        temperature,
        prompt,
        raw_response,
        parsed_output,
        duration_ms: 0,
    }
}

pub(crate) fn ollama_draft(
    provider: &str,
    model: &str,
    temperature: Option<f64>,
    prompt: &str,
    raw_response: &str,
    parsed_output: Value,
    started: Instant,
) -> LlmCallDraft {
    LlmCallDraft {
        provider: provider.to_string(),
        model: model.to_string(),
        temperature,
        prompt: prompt.to_string(),
        raw_response: raw_response.to_string(),
        parsed_output,
        duration_ms: started.elapsed().as_millis() as u64,
    }
}

pub(crate) fn ollama_error_draft(
    provider: &str,
    model: &str,
    temperature: Option<f64>,
    prompt: &str,
    started: Instant,
) -> LlmCallDraft {
    LlmCallDraft {
        provider: provider.to_string(),
        model: model.to_string(),
        temperature,
        prompt: prompt.to_string(),
        raw_response: String::new(),
        parsed_output: Value::Object(serde_json::Map::new()),
        duration_ms: started.elapsed().as_millis() as u64,
    }
}
