use meada_runtime::{RuntimeBuilder, execute_normalize_script_embedded};

const CPF_SCRIPT: &str = include_str!("../../../extractors/scripts/regex/cpf.ts");

#[tokio::test]
async fn normalize_script_strips_cpf_punctuation() {
    let normalized = execute_normalize_script_embedded("cpf.ts", CPF_SCRIPT, "123.456.789-09")
        .await
        .expect("script execution")
        .expect("normalized value");
    assert_eq!(normalized, "12345678909");
}

#[tokio::test]
async fn runtime_builder_still_works_with_post_process_state() {
    let _runtime = RuntimeBuilder::new().build().expect("runtime builds");
}
