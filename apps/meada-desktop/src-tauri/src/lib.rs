mod sidecar;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .setup(|app| {
            let port = sidecar::spawn_server(app.handle())?;
            app.manage(sidecar::SidecarState { port });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![sidecar::api_port])
        .run(tauri::generate_context!())
        .expect("error while running meada-desktop");
}
