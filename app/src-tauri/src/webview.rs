//! How the webview draws, on Linux.

use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::process::Command;

/// Makes WebKitGTK draw with the processor.
const SWITCH: &str = "WEBKIT_DISABLE_COMPOSITING_MODE";

/// Lets the processor draw the page, not the graphics card. For a page of text that is
/// quick enough, and where the system only imitates a graphics card, as in WSL and in many
/// virtual machines, the way through it took 30 to 90 ms more for each frame.
/// `LEXI_GPU=1` leaves the choice to the webview, to compare the two on other computers.
///
/// The webview must know before it starts. When it was told once it was there, through its
/// settings, it still sent the mouse wheel the way that is for the graphics card, where it
/// was lost. A program cannot safely change its own environment, so Lexi starts itself
/// once more in the same process. Call this first of all.
pub fn draw_without_graphics_card() {
    if crate::switched_on("LEXI_GPU") || std::env::var_os(SWITCH).is_some() {
        return;
    }
    let mut args = std::env::args_os();
    let name = args.next().unwrap_or_else(|| OsString::from("lexi-app"));
    // Comes back only if it failed. Lexi works without it too, only slower.
    let error = match std::env::current_exe() {
        Ok(program) => Command::new(program)
            .arg0(name)
            .args(args)
            .env(SWITCH, "1")
            .exec(),
        Err(error) => error,
    };
    eprintln!("lexi: the webview could not be set up: {error}");
}
