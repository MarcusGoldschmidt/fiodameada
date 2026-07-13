mod core;
mod loader;
mod scraper;

pub use core::{op_log, op_ping, op_post_process_result};
pub use loader::{
    op_loader_add_child_page, op_loader_add_item, op_loader_add_page,
    op_loader_current_pagination, op_loader_event, op_loader_params,
};
pub use scraper::{
    op_scraper_bytes, op_scraper_element_select, op_scraper_element_select_one,
    op_scraper_json, op_scraper_request, op_scraper_select, op_scraper_select_one,
    op_scraper_text,
};

use crate::loader_bridge::LoaderSessionBridge;
use crate::loader_params::LoaderParams;
use crate::scraper::ScraperState;

deno_core::extension!(
    meada_runtime,
    ops = [
        op_log,
        op_ping,
        op_post_process_result,
        op_scraper_request,
        op_scraper_bytes,
        op_scraper_text,
        op_scraper_json,
        op_scraper_select,
        op_scraper_select_one,
        op_scraper_element_select,
        op_scraper_element_select_one,
        op_loader_current_pagination,
        op_loader_add_page,
        op_loader_add_child_page,
        op_loader_add_item,
        op_loader_event,
        op_loader_params,
    ],
    esm_entry_point = "ext:meada_runtime/runtime.js",
    esm = [
        dir "src/js",
        "runtime.js",
        "scraper.js",
        "loader.js",
    ],
    state = |state| {
        state.put(ScraperState::default());
        state.put(LoaderSessionBridge::default());
        state.put(LoaderParams::default());
        state.put(crate::post_process::PostProcessState::default());
    },
);
