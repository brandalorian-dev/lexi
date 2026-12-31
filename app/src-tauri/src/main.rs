// Hides the console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Lexi desktop application: the Tauri 2 shell around the Svelte interface.

mod clipboard;
mod details;
mod entries;
mod files;
mod fonts;
mod index;
mod memory;
mod mentions;
mod moments;
mod projects;
mod recovery;
mod watch;
#[cfg(target_os = "linux")]
mod webview;

use std::time::Duration;

/// How long smoke mode waits for the interface before failing.
const SMOKE_TIMEOUT: Duration = Duration::from_secs(30);

/// Smoke mode (`LEXI_SMOKE=1`) exits with code 0 once the interface and the
/// WebAssembly engine have loaded, with code 1 if the engine failed to load,
/// and with code 1 after [`SMOKE_TIMEOUT`]. CI uses it to prove the window opens.
fn smoke_mode() -> bool {
    switched_on("LEXI_SMOKE")
}

/// Whether an environment variable is set to `1`.
fn switched_on(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|value| value == "1")
}

/// Whether the debug panel is shown from the start (`LEXI_DEBUG=1`). The input
/// tests set it; by hand, Ctrl+Shift+D shows and hides the panel.
#[tauri::command]
fn debug_panel_wanted() -> bool {
    switched_on("LEXI_DEBUG")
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
    #[cfg(target_os = "linux")]
    webview::draw_without_graphics_card();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(projects::Locks::default())
        .manage(projects::Watching::default())
        .manage(index::Indexes::default())
        .manage(recovery::Recovery::default())
        .setup(|_| {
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
        .invoke_handler(tauri::generate_handler![
            frontend_ready,
            debug_panel_wanted,
            files::read_file,
            files::write_file,
            files::check_file,
            files::find_same,
            files::file_identity,
            details::look_up_links,
            details::find_entries,
            details::find_files,
            details::where_links_lead,
            details::look_at_link,
            details::read_cards,
            details::link_target_for,
            details::change_links,
            details::add_relationship,
            details::add_name_kind,
            details::look_at_compendium_name,
            entries::look_at_entry,
            entries::look_at_members,
            entries::look_at_links_into,
            entries::count_mentions,
            entries::change_entries,
            mentions::read_keywords,
            mentions::look_at_mentions,
            moments::look_at_moments,
            moments::change_moments,
            moments::set_moment,
            details::change_about,
            projects::rename_compendium,
            projects::startup,
            projects::open_project,
            projects::release_project,
            projects::read_project,
            projects::set_project_style,
            projects::watch_project,
            projects::create_project,
            projects::create_project_file,
            projects::create_project_folder,
            projects::rename_item,
            projects::move_items,
            projects::sort_folder,
            projects::undo_operation,
            projects::catch_up_links,
            projects::archive_items,
            projects::restore_items,
            projects::delete_items,
            projects::recent_projects,
            projects::project_is_there,
            projects::forget_project,
            projects::leave_project,
            projects::projects_folder,
            recovery::keep_copy,
            recovery::drop_copy,
            recovery::found_copies,
            recovery::forget_copy,
            fonts::list_fonts,
            clipboard::read_clipboard,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Lexi");
}
