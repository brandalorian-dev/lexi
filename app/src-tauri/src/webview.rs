//! How the webview draws, on Linux.

use tauri::{Manager, WebviewWindow};
use webkit2gtk::{HardwareAccelerationPolicy, SettingsExt, WebViewExt};

/// Lets the processor draw the page, not the graphics card. For a page of text that is
/// quick enough, and where the system only imitates a graphics card, as in WSL and in many
/// virtual machines, the way through it took 30 to 90 ms more for each frame.
/// `LEXI_GPU=1` leaves the choice to the webview, to compare the two on other computers.
pub fn draw_without_graphics_card(app: &tauri::App) {
    if crate::switched_on("LEXI_GPU") {
        return;
    }
    for window in app.webview_windows().values() {
        // Lexi works without it too, only slower.
        if let Err(e) = set_policy(window) {
            eprintln!("lexi: the webview could not be set up: {e}");
        }
    }
}

fn set_policy(window: &WebviewWindow) -> tauri::Result<()> {
    window.with_webview(|webview| {
        if let Some(settings) = webview.inner().settings() {
            settings.set_hardware_acceleration_policy(HardwareAccelerationPolicy::Never);
        }
    })
}
