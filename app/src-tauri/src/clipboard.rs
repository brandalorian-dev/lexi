//! Reads the clipboard for Paste in the right-click menu and for Paste as plain text.
//! A webview gives a page the clipboard only when the user presses its own paste keys.

use serde::Serialize;

/// What is on the clipboard. A form that is not there is left out.
#[derive(Debug, Default, Serialize)]
pub struct ClipboardContent {
    html: Option<String>,
    text: Option<String>,
}

/// Runs on a thread of its own: on Linux the main thread has to serve the clipboard, as
/// the text may come from Lexi's own window.
#[tauri::command(async)]
pub fn read_clipboard(app: tauri::AppHandle) -> Result<ClipboardContent, String> {
    system::read(&app)
}

/// Through GTK, as WebKitGTK does it, so that both see the same clipboard on X11 and
/// Wayland.
#[cfg(target_os = "linux")]
mod system {
    use std::sync::mpsc;
    use std::time::Duration;

    use gtk::gdk;

    use super::ClipboardContent;

    /// A program that owns the clipboard but does not answer must not block Lexi.
    const TIMEOUT: Duration = Duration::from_secs(3);

    pub fn read(app: &tauri::AppHandle) -> Result<ClipboardContent, String> {
        let (send, receive) = mpsc::channel();
        app.run_on_main_thread(move || {
            let clipboard = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD);
            clipboard.request_contents(&gdk::Atom::intern("text/html"), move |clipboard, data| {
                let html = decode(&data.data());
                clipboard.request_text(move |_, text| {
                    // Nobody listens any more after the time is up.
                    let _ = send.send(ClipboardContent {
                        html,
                        text: text.map(str::to_owned),
                    });
                });
            });
        })
        .map_err(|e| e.to_string())?;
        receive
            .recv_timeout(TIMEOUT)
            .map_err(|_| "The clipboard did not answer.".to_owned())
    }

    /// HTML is UTF-8 here, but some programs write UTF-16 with a byte order mark.
    fn decode(data: &[u8]) -> Option<String> {
        let units = |bytes: &[u8], read: fn([u8; 2]) -> u16| {
            let (pairs, _) = bytes.as_chunks::<2>();
            let units: Vec<u16> = pairs.iter().map(|pair| read(*pair)).collect();
            String::from_utf16_lossy(&units)
        };
        let text = match data {
            [0xff, 0xfe, rest @ ..] => units(rest, u16::from_le_bytes),
            [0xfe, 0xff, rest @ ..] => units(rest, u16::from_be_bytes),
            _ => String::from_utf8_lossy(data).into_owned(),
        };
        let text = text.trim_end_matches('\0');
        (!text.is_empty()).then(|| text.to_owned())
    }

    #[cfg(test)]
    mod tests {
        use super::decode;

        #[test]
        fn decodes_html() {
            assert_eq!(decode(b""), None);
            assert_eq!(decode("<p>é\0".as_bytes()).as_deref(), Some("<p>é"));
            let utf16 = [0xff, 0xfe, b'a', 0, 0xe9, 0];
            assert_eq!(decode(&utf16).as_deref(), Some("aé"));
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod system {
    use arboard::{Clipboard, Error};

    use super::ClipboardContent;

    pub fn read(_app: &tauri::AppHandle) -> Result<ClipboardContent, String> {
        let mut clipboard = Clipboard::new().map_err(|e| e.to_string())?;
        Ok(ClipboardContent {
            html: found(clipboard.get().html())?,
            text: found(clipboard.get().text())?,
        })
    }

    fn found(result: Result<String, Error>) -> Result<Option<String>, String> {
        match result {
            Ok(text) => Ok(Some(text)),
            Err(Error::ContentNotAvailable) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }
}
