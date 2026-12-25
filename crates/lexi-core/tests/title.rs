//! Tests for changing the title in the YAML header (ADR-0014).

use lexi_core::markdown::{read, with_title, write};
use proptest::prelude::*;

#[test]
fn a_header_comes_and_goes_with_the_title() {
    let titled = "---\ntitle: \"Who?\"\n---\n";
    for (text, expected) in [
        ("", titled.to_owned()),
        ("One\n", format!("{titled}\nOne\n")),
        ("***\n\nOne\n", format!("{titled}\n***\n\nOne\n")),
        (
            "\u{feff}One\r\n",
            format!(
                "\u{feff}{}",
                format!("{titled}\nOne\n").replace('\n', "\r\n")
            ),
        ),
    ] {
        assert_eq!(with_title(text, Some("Who?")).as_deref(), Ok(&*expected));
        assert_eq!(with_title(&expected, None).as_deref(), Ok(text));
        assert_eq!(with_title(text, None).as_deref(), Ok(text));
    }
}

#[test]
fn the_rest_of_the_header_stays() {
    let text = "---\ntags: [a] # c\ntitle: Old # mine\nstyle:\n  size: 9pt\n---\nOne\n";
    assert_eq!(
        with_title(text, Some("New")).unwrap(),
        text.replace("Old", "New")
    );
    assert_eq!(
        with_title(text, None).unwrap(),
        text.replace("title: Old # mine\n", "")
    );
    // Without its header the text would start with another.
    let text = "---\ntitle: x\n---\n\n---\n\nOne\n\n---\n";
    assert_eq!(
        with_title(text, None).unwrap(),
        "---\n---\n\n---\n\nOne\n\n---\n"
    );
    assert!(with_title("---\ntitle: a: b\n---\n", Some("x")).is_err());
}

#[test]
fn an_open_document_keeps_a_new_title_and_a_new_style() {
    let mut open = read("One\n");
    let titled = with_title("One\n", Some("Who?")).unwrap();
    assert!(open.source.follow_title("One\n", &titled));
    let styled = "---\nstyle:\n  size: 9pt\n---\n\nOne\n";
    let style = read(styled).document.style().clone();
    let mut editor = lexi_core::Editor::new(open.document);
    editor.set_style(style, 0.0).unwrap();
    assert_eq!(
        write(editor.document(), &open.source),
        with_title(styled, Some("Who?")).unwrap()
    );
}

proptest! {
    #[test]
    fn the_text_never_changes(
        lines in prop::collection::vec("(---|title: a|title: 'b|x: 1|\\.\\.\\.|# c||One|\\*\\*\\*)\r?", 0..9),
        title in prop::option::of(".{1,9}"),
    ) {
        let text = lines.join("\n");
        if let Ok(changed) = with_title(&text, title.as_deref()) {
            let (old, new) = (read(&text), read(&changed));
            prop_assert!(new.document.same_content(&old.document), "{:?}", changed);
            // An open document writes what is on disk now.
            let mut open = read(&text);
            prop_assert!(open.source.follow_title(&text, &changed), "{:?}", changed);
            let plain = read(&text);
            let written = with_title(&write(&plain.document, &plain.source), title.as_deref());
            prop_assert_eq!(Ok(write(&open.document, &open.source)), written);
            let more = format!("{changed}x");
            prop_assert!(!open.source.follow_title(&text, &more));
            if let Some(title) = title {
                prop_assert_eq!(with_title(&changed, Some(&title)), Ok(changed));
            }
        }
    }
}
