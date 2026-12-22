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
        // Without HTML that can be read there is still the plain text.
        let html = html();
        let text = match Clipboard::new().and_then(|mut c| c.get().text()) {
            Ok(text) => Some(text),
            Err(Error::ContentNotAvailable) => None,
            Err(e) if html.is_none() => return Err(e.to_string()),
            Err(_) => None,
        };
        Ok(ClipboardContent { html, text })
    }

    /// Not through `arboard`, which gives only the copied part, without the table that
    /// spreadsheet cells need around them.
    #[cfg(windows)]
    fn html() -> Option<String> {
        const ATTEMPTS: usize = 10;
        let format = clipboard_win::register_format("HTML Format")?;
        let _open = clipboard_win::Clipboard::new_attempts(ATTEMPTS).ok()?;
        let mut data = Vec::new();
        clipboard_win::raw::get_vec(format.get(), &mut data).ok()?;
        super::windows_html(&data)
    }

    #[cfg(not(windows))]
    fn html() -> Option<String> {
        Clipboard::new().ok()?.get().html().ok()
    }
}

/// The document in Windows' "HTML Format": a header with the byte offsets of its parts,
/// then the HTML in UTF-8. The copied part alone is used only if the rest is not named.
#[cfg(any(windows, test))]
fn windows_html(data: &[u8]) -> Option<String> {
    let offset = |name: &str| -> Option<usize> {
        data.split(|b| matches!(b, b'\r' | b'\n'))
            .take_while(|line| !line.starts_with(b"<"))
            .find_map(|line| line.strip_prefix(name.as_bytes()))
            .and_then(|value| str::from_utf8(value).ok()?.trim().parse().ok())
    };
    let part = |start: &str, end: &str| data.get(offset(start)?..offset(end)?);
    let html = part("StartHTML:", "EndHTML:").or_else(|| part("StartFragment:", "EndFragment:"))?;
    let html = String::from_utf8_lossy(html);
    let html = html.trim_end_matches('\0');
    (!html.is_empty()).then(|| html.to_owned())
}

#[cfg(test)]
mod tests {
    use super::windows_html;

    #[test]
    fn reads_the_windows_format() {
        let cells = "<html><table>\r\n<!--StartFragment--><tr><td>é</td></tr><!--EndFragment--></table></html>";
        let with = |start: &str, end: &str, from: usize, to: usize| {
            let header = format!("Version:1.0\r\n{start}:{from:010}\r\n{end}:{to:010}\r\n");
            [header.as_bytes(), cells.as_bytes(), b"\0"].concat()
        };
        let size = with("StartHTML", "EndHTML", 0, 0).len() - cells.len() - 1;
        let data = with("StartHTML", "EndHTML", size, size + cells.len());
        assert_eq!(windows_html(&data).as_deref(), Some(cells));
        // Only the copied part is named.
        let size = with("StartFragment", "EndFragment", 0, 0).len() - cells.len() - 1;
        let data = with("StartFragment", "EndFragment", size + 7, size + 14);
        assert_eq!(windows_html(&data).as_deref(), Some(&cells[7..14]));

        assert_eq!(windows_html(&with("StartHTML", "EndHTML", 90, 9999)), None);
        assert_eq!(windows_html(b"Version:1.0\r\nStartHTML:-1\r\n<p>"), None);
        assert_eq!(windows_html(b""), None);
    }
}
