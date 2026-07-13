use serde_json::Value;

#[derive(Debug, Clone)]
pub struct LoaderParams(pub Value);

impl LoaderParams {
    pub fn new(value: Value) -> Self {
        Self(value)
    }

    pub fn value(&self) -> &Value {
        &self.0
    }
}

impl Default for LoaderParams {
    fn default() -> Self {
        Self(Value::Object(Default::default()))
    }
}
