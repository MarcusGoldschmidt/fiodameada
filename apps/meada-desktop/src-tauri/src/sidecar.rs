use std::sync::atomic::{AtomicU16, Ordering};

use anyhow::Context;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_shell::{process::CommandEvent, ShellExt};

pub struct SidecarState {
    pub port: u16,
}

static SIDECAR_PORT: AtomicU16 = AtomicU16::new(8787);

#[tauri::command]
pub fn api_port(state: State<'_, SidecarState>) -> u16 {
    state.port
}

pub fn spawn_server(app: &AppHandle) -> anyhow::Result<u16> {
    let port = pick_port();
    SIDECAR_PORT.store(port, Ordering::SeqCst);

    let data_dir = app
        .path()
        .app_data_dir()
        .context("failed to resolve app data dir")?;
    std::fs::create_dir_all(&data_dir)?;

    let sidecar = app
        .shell()
        .sidecar("meada-server")
        .context("failed to create sidecar command")?
        .args([
            "--api-only",
            "--data-dir",
            &data_dir.to_string_lossy(),
            "--port",
            &port.to_string(),
        ]);

    tauri::async_runtime::spawn(async move {
        let (mut rx, _child) = sidecar
            .spawn()
            .expect("failed to spawn meada-server sidecar");
        while let Some(event) = rx.recv().await {
            if let CommandEvent::Terminated(payload) = event {
                eprintln!("meada-server sidecar terminated: {payload:?}");
                break;
            }
        }
    });

    Ok(port)
}

fn pick_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .map(|listener| listener.local_addr().unwrap().port())
        .unwrap_or(8787)
}
