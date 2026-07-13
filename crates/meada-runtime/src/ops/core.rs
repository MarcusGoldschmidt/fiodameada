use deno_core::op2;
use deno_core::OpState;

#[op2(fast)]
#[string]
pub fn op_log(#[string] message: String) -> () {
    eprintln!("[meada] {message}");
}

#[op2]
#[string]
pub fn op_ping() -> String {
    "pong".to_string()
}

#[op2(fast)]
pub fn op_post_process_result(state: &mut OpState, #[string] value: String) -> () {
    state
        .borrow_mut::<crate::post_process::PostProcessState>()
        .result = Some(value);
}
