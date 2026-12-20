// Hides the console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Lexi desktop application: the Tauri 2 shell around the Svelte interface.

use std::time::Duration;

/// How long smoke mode waits for the interface before failing.
const SMOKE_TIMEOUT: Duration = Duration::from_secs(30);

/// Smoke mode (`LEXI_SMOKE=1`) exits with code 0 once the interface and the
/// WebAssembly engine have loaded, with code 1 if the engine failed to load,
/// and with code 1 after [`SMOKE_TIMEOUT`]. CI uses it to prove the window opens.
fn smoke_mode() -> bool {
    std::env::var_os("LEXI_SMOKE").is_some_and(|value| value == "1")
}

/// Called by the interface once it has mounted and tried to load the WebAssembly
/// engine. `engine` is the engine's version, or `failed: <reason>`.
#[tauri::command]
fn frontend_ready(app: tauri::AppHandle, engine: String) {
    if !smoke_mode() {
        return;
    }
    if engine == lexi_core::version() {
        println!("lexi smoke: interface loaded, engine {engine} running in WebAssembly");
        app.exit(0);
    } else {
        eprintln!(
            "lexi smoke: engine did not load ({engine}; expected {})",
            lexi_core::version()
        );
        app.exit(1);
    }
}

fn main() {
    tauri::Builder::default()
        .setup(|_app| {
            if smoke_mode() {
                std::thread::spawn(|| {
                    std::thread::sleep(SMOKE_TIMEOUT);
                    eprintln!(
                        "lexi smoke: interface did not load within {} s",
                        SMOKE_TIMEOUT.as_secs()
                    );
                    std::process::exit(1);
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![frontend_ready])
        .run(tauri::generate_context!())
        .expect("error while running Lexi");
}
