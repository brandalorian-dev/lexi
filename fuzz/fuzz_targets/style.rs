//! Whatever a YAML header holds, a style change is written exactly or refused, and
//! changes nothing else in the file (ADR-0012).
#![no_main]

use lexi_core::Editor;
use lexi_core::markdown::{read, write};
use lexi_core::style::Setting;
use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;

#[derive(Arbitrary, Debug)]
struct Input<'a> {
    /// Setting and new value; `None` chooses the default.
    settings: [Option<(u8, Option<&'a str>)>; 3],
    header: &'a str,
}

fuzz_target!(|input: Input| {
    let text = format!("---\n{}\n---\n\nOne\n\n- two\n", input.header);
    let file = read(&text);
    let before = write(&file.document, &file.source);
    let old = file.document.style().clone();
    let mut style = old.clone();
    for (setting, value) in input.settings.into_iter().flatten() {
        let setting = Setting::ALL[usize::from(setting) % Setting::ALL.len()];
        match value {
            Some(value) => {
                let _ = style.set(setting, value);
            }
            None => style.choose_default(setting),
        }
    }

    let allowed = file.source.check_style(&style);
    let mut ed = Editor::new(file.document.clone());
    ed.set_style(style.clone(), 0.0).unwrap();
    let written = write(ed.document(), &file.source);
    if allowed.is_err() || style == old {
        assert_eq!(written, before);
        return;
    }
    let again = read(&written);
    assert!(again.document.same_content(&file.document), "{written}");
    assert_eq!(again.source.header_style().problem, None);
    let new = again.document.style();
    for setting in Setting::ALL {
        if style.text(setting) != old.text(setting) && style.is_default(setting) {
            assert!(new.is_default(setting));
        } else {
            assert_eq!(new.text(setting), style.text(setting));
        }
    }
    // Without a style before, the new lines come at the end of the header.
    let header = file.source.header().unwrap_or_default();
    if !header.contains("style") && !header.contains('\\') {
        let last = header.trim_end().rfind('\n').map_or(0, |i| i + 1);
        let lines = &header[..last];
        let kept = again.source.header().is_some_and(|h| h.starts_with(lines));
        assert!(kept, "{written}");
    }
    ed.undo().unwrap();
    assert_eq!(write(ed.document(), &file.source), before);
});
