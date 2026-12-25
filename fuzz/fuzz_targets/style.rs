//! Whatever a YAML header holds, a style change is written exactly or refused, and
//! changes nothing else in the file (ADR-0012).
#![no_main]

use lexi_core::Editor;
use lexi_core::markdown::{read, with_yaml_style, write, yaml_style};
use lexi_core::style::Setting;
use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;

#[derive(Arbitrary, Debug)]
struct Input<'a> {
    /// Setting and new value; `None` drops it.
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
            None => style.drop_setting(setting),
        }
    }

    // The same text as `lexi.yaml`, whose settings are its own.
    let project = yaml_style(input.header);
    let mut wanted = project.style.clone();
    for setting in Setting::ALL {
        if let Some(value) = style.text(setting) {
            let _ = wanted.set(setting, &value);
        }
    }
    if let Ok(written) = with_yaml_style(input.header, &project, &wanted)
        && written != input.header
    {
        let again = yaml_style(&written);
        assert_eq!(again.problem, None);
        for setting in Setting::ALL {
            assert_eq!(again.style.text(setting), wanted.text(setting));
        }
    }

    let allowed = file.source.check_style(&style);
    let mut ed = Editor::new(file.document.clone());
    ed.set_style(style.clone(), 0.0).unwrap();
    let written = write(ed.document(), &file.source);
    let unusable = &file.source.header_style().unusable;
    let is_same = |s: &Setting| {
        style.text(*s) == old.text(*s) && !(style.is_dropped(*s) && unusable.contains(s))
    };
    if allowed.is_err() || Setting::ALL.iter().all(is_same) {
        assert_eq!(written, before);
        return;
    }
    let again = read(&written);
    assert!(again.document.same_content(&file.document), "{written}");
    assert_eq!(again.source.header_style().problem, None);
    let new = again.document.style();
    for setting in Setting::ALL {
        assert_eq!(new.text(setting), style.text(setting));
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
