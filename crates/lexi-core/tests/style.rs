//! Tests for the style in the YAML header (ADR-0012).

use lexi_core::markdown::{HeaderProblem, read, with_yaml_style, write, yaml_style};
use lexi_core::style::Setting;
use lexi_core::{Editor, Style};
use proptest::prelude::*;

/// Reads `text`, sets these settings (`None` drops it) and writes it.
fn change(text: &str, settings: &[(Setting, Option<&str>)]) -> String {
    let file = read(text);
    let mut style = file.document.style().clone();
    for (setting, value) in settings {
        match value {
            Some(value) => assert!(style.set(*setting, value), "{value}"),
            None => style.drop_setting(*setting),
        }
    }
    file.source.check_style(&style).unwrap();
    let mut ed = Editor::new(file.document);
    ed.set_style(style, 0.0).unwrap();
    let written = write(ed.document(), &file.source);
    // Undone, the file is as it was.
    ed.undo().unwrap();
    assert_eq!(write(ed.document(), &file.source), text);
    written
}

fn style_of(text: &str) -> Vec<Option<String>> {
    let style = read(text).document.style().clone();
    Setting::ALL.iter().map(|s| style.text(*s)).collect()
}

const FULL: &str = "\
---
title: The storm # working title
style:
  # How it looks
  font: Courier New
  size: 12pt   # for the agent
  color: red
  indent: 0.5in

# Below the style
tags: [a, 'b']
---

One
";

#[test]
fn reads_the_settings() {
    let some = |s: &str| Some(s.to_owned());
    let expected = [some("Courier New"), some("12pt"), some("0.5in"), None, None];
    assert_eq!(style_of(FULL), expected);
    let flow = "---\nstyle: {line-spacing: 2, \"font\": 'Times'}\n---\n";
    assert_eq!(style_of(flow), [some("Times"), None, None, some("2"), None]);
    let none = [None, None, None, None, None];
    for text in [
        "",
        "One\n",
        "---\n---\n",
        "---\nstyle:\n---\n",
        "---\ntitle: x\n---\n",
    ] {
        assert_eq!(style_of(text), none, "{text:?}");
        assert_eq!(read(text).source.header_style().problem, None, "{text:?}");
    }
}

#[test]
fn changes_only_the_value_that_was_changed() {
    assert_eq!(
        change(FULL, &[(Setting::Size, Some("14pt"))]),
        FULL.replace("size: 12pt ", "size: 14pt ")
    );
    assert_eq!(
        change(FULL, &[(Setting::Font, Some("游明朝"))]),
        FULL.replace("Courier New", "\"游明朝\"")
    );
    assert_eq!(
        change(FULL, &[(Setting::LineSpacing, Some("1.5"))]),
        FULL.replace("0.5in\n", "0.5in\n  line-spacing: 1.5\n")
    );
    assert_eq!(
        change(FULL, &[(Setting::Indent, None), (Setting::Font, None)]),
        FULL.replace("  indent: 0.5in\n", "")
            .replace("  font: Courier New\n", "")
    );
}

#[test]
fn a_new_header_comes_and_goes() {
    let header = "---\nstyle:\n  size: 14pt\n---\n";
    let size = [(Setting::Size, Some("14pt"))];
    assert_eq!(change("One\n", &size), format!("{header}\nOne\n"));
    assert_eq!(change("", &size), header);
    assert_eq!(
        change("\u{feff}One\r\n", &size),
        format!(
            "\u{feff}{}",
            format!("{header}\nOne\n").replace('\n', "\r\n")
        )
    );
    let back = [(Setting::Size, None)];
    assert_eq!(change(&format!("{header}\nOne\n"), &back), "One\n");
    assert_eq!(change(header, &back), "");
    // Without its header, a file must not start with what looks like one.
    assert_eq!(
        change(&format!("{header}\n---\n\nOne\n\n---\n"), &back),
        "***\n\nOne\n\n---\n"
    );
}

#[test]
fn adds_a_style_to_a_header_without_one() {
    let size = [
        (Setting::Size, Some("14pt")),
        (Setting::Indent, Some("5mm")),
    ];
    let lines = "style:\n  size: 14pt\n  indent: 5mm\n";
    for inner in ["title: x\n", "# note\n", "", "a: |\n  text\n", "a:\n- 1\n"] {
        assert_eq!(
            change(&format!("---\n{inner}---\nOne\n"), &size),
            format!("---\n{inner}{lines}---\nOne\n")
        );
    }
}

#[test]
fn rewrites_a_style_in_another_form() {
    let size = [(Setting::Size, Some("14pt"))];
    for (style, expected) in [
        (
            "style: {font: Times, x: [1, 2], size: 9} # c",
            "style:\n  font: Times\n  x: [1, 2]\n  size: 14pt # c",
        ),
        ("style: {}", "style:\n  size: 14pt"),
        ("style:", "style:\n  size: 14pt"),
        ("style:\n  size:", "style:\n  size: 14pt"),
        (
            "style:\n  size: [1,\n    2]\n  x: 1",
            "style:\n  size: 14pt\n  x: 1",
        ),
        ("style:\n  size: \"9pt\"", "style:\n  size: 14pt"),
        ("style:\n  size: '9''pt' # c", "style:\n  size: 14pt # c"),
        (
            "style:\n  size: >-\n    big\n  x: 1",
            "style:\n  size: 14pt\n  x: 1",
        ),
    ] {
        assert_eq!(
            change(&format!("---\n{style}\ntitle: x\n---\n"), &size),
            format!("---\n{expected}\ntitle: x\n---\n")
        );
    }
}

#[test]
fn a_value_lexi_cannot_use_stays_until_it_is_changed() {
    let text = "---\nstyle:\n  size: huge\n  indent: 5in\n---\n\nOne\n";
    let file = read(text);
    let unusable = &file.source.header_style().unusable;
    assert_eq!(unusable, &[Setting::Size, Setting::Indent]);
    assert_eq!(file.document.style(), &Style::default());
    assert_eq!(
        change(text, &[(Setting::Size, Some("9pt"))]),
        text.replace("huge", "9pt")
    );
    assert_eq!(
        change(text, &[(Setting::Size, None)]),
        text.replace("  size: huge\n", "")
    );
}

#[test]
fn a_header_that_cannot_be_read_is_left_alone() {
    for (inner, problem) in [
        ("title: The storm: part 1", HeaderProblem::Invalid),
        ("title: [", HeaderProblem::Invalid),
        ("- a\n- b", HeaderProblem::NotEntries),
        ("just text", HeaderProblem::NotEntries),
        ("{title: x}", HeaderProblem::NotEntries),
        ("style: a\nstyle: b", HeaderProblem::NotEntries),
        ("style: plain", HeaderProblem::NotEntries),
        ("style: [size, 12]", HeaderProblem::NotEntries),
        ("a: &x {size: 12pt}\nstyle: *x", HeaderProblem::NotEntries),
        (
            "style:\n  size: 9pt\n  size: 10pt",
            HeaderProblem::NotEntries,
        ),
    ] {
        let text = format!("---\n{inner}\n---\n\nOne\n");
        let file = read(&text);
        assert_eq!(file.source.header_style().problem, Some(problem), "{inner}");
        let mut style = Style::default();
        assert!(style.set(Setting::Size, "14pt"));
        assert_eq!(file.source.check_style(&style), Err(problem), "{inner}");
        let mut ed = Editor::new(file.document);
        ed.set_style(style, 0.0).unwrap();
        assert_eq!(write(ed.document(), &file.source), text);
    }
}

#[test]
fn a_yaml_file_can_hold_a_style() {
    let text = "format: 1\nname: Mine # so far";
    let read = yaml_style(text);
    assert_eq!((&read.style, read.problem), (&Style::default(), None));
    let mut style = Style::default();
    assert!(style.set(Setting::Size, "14pt"));
    let written = with_yaml_style(text, &read, &style).unwrap();
    assert_eq!(written, format!("{text}\nstyle:\n  size: 14pt\n"));
    let read = yaml_style(&written);
    assert_eq!(read.style, style);
    assert_eq!(with_yaml_style(&written, &read, &style).unwrap(), written);
    style.drop_setting(Setting::Size);
    let back = with_yaml_style(&written, &read, &style).unwrap();
    assert_eq!(back, format!("{text}\n"));
    let bad = yaml_style("name: a: b\n");
    assert_eq!(bad.problem, Some(HeaderProblem::Invalid));
    let mut style = Style::default();
    assert!(style.set(Setting::Size, "14pt"));
    assert!(with_yaml_style("name: a: b\n", &bad, &style).is_err());
}

#[test]
fn a_yaml_file_can_have_lines_that_start_and_end_it() {
    let mut style = Style::default();
    assert!(style.set(Setting::Size, "14pt"));
    for (start, end) in [
        ("---\nformat: 1\n", ""),
        ("# mine\n---\nformat: 1\n", "...\n"),
        ("format: 1\n", "... # the end\n# really\n"),
    ] {
        let text = format!("{start}{end}");
        let written = with_yaml_style(&text, &yaml_style(&text), &style).unwrap();
        assert_eq!(written, format!("{start}style:\n  size: 14pt\n{end}"));
        let mut back = style.clone();
        back.drop_setting(Setting::Size);
        let back = with_yaml_style(&written, &yaml_style(&written), &back).unwrap();
        assert_eq!(back, text);
    }
    // Two texts in one, which Lexi leaves alone.
    let text = "...\n---\nformat: 1\n";
    if let Ok(written) = with_yaml_style(text, &yaml_style(text), &style) {
        assert_eq!(yaml_style(&written).style, style);
    }
}

#[test]
fn a_style_change_is_one_undo_step_and_is_reported() {
    let mut ed = Editor::new(read("One\n").document);
    let mut style = Style::default();
    assert!(style.set(Setting::Size, "14pt"));
    ed.set_style(style.clone(), 0.0).unwrap();
    let changes = ed.take_changes();
    assert!(changes.style && !changes.structure && changes.updated.is_empty());
    ed.set_style(style.clone(), 1.0).unwrap();
    assert!(!ed.take_changes().style);
    assert!(ed.undo().unwrap());
    assert!(ed.take_changes().style);
    assert_eq!(ed.document().style(), &Style::default());
    assert!(!ed.can_undo());
    assert!(ed.redo().unwrap());
    assert_eq!(ed.document().style(), &style);
}

fn setting() -> impl Strategy<Value = (Setting, Option<String>)> {
    let length = (
        0u32..200,
        prop::sample::select(vec!["pt", "in", "cm", "mm", ""]),
    );
    (0usize..5, prop::option::of((length, "[ -~é日]{0,12}"))).prop_map(|(i, value)| {
        let setting = Setting::ALL[i];
        let value = value.map(|((n, unit), font)| match setting {
            Setting::Font => font,
            Setting::LineSpacing => format!("{}", f64::from(n) / 50.0),
            _ => format!("{}{unit}", f64::from(n) / 2.0),
        });
        (setting, value)
    })
}

/// Lines a header may hold, sensible or not.
fn header_line() -> impl Strategy<Value = String> {
    let known = [
        "title: x",
        "tags: [a, b]",
        "tags:",
        "  - a",
        "# note",
        "",
        "style:",
        "style: {size: 10pt, x: 1} # c",
        "  size: 11pt",
        "  size: big # c",
        "  font: 'Times' # c",
        "  # inside",
        "  other: [1, 2]",
        "  indent:",
        "    deeper: 1",
        "a: |",
        "  # not a comment",
        "\"quoted key\": 'é日'",
        "b: &x 1",
        "c: *x",
        "  <<: *x",
        "d: \"two",
        "  lines\"",
        "? key",
        ": value",
        "...",
    ];
    prop_oneof![
        8 => prop::sample::select(known.to_vec()).prop_map(str::to_owned),
        1 => "[ -~é日]{0,16}",
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    /// Whatever the header holds, a style change is written exactly or refused; every
    /// line that is not about the style stays, and so does the text.
    #[test]
    fn a_change_leaves_the_rest_of_the_header(
        lines in prop::collection::vec(header_line(), 0..12),
        settings in prop::collection::vec(setting(), 1..4),
    ) {
        let text = format!("---\n{}\n---\n\nOne\n\n- two\n", lines.join("\n"));
        let file = read(&text);
        prop_assert_eq!(write(&file.document, &file.source), text.clone());
        let mut style = file.document.style().clone();
        for (setting, value) in &settings {
            match value {
                Some(value) => { let _ = style.set(*setting, value); }
                None => style.drop_setting(*setting),
            }
        }
        let allowed = file.source.check_style(&style);
        let mut ed = Editor::new(file.document.clone());
        ed.set_style(style.clone(), 0.0).unwrap();
        let written = write(ed.document(), &file.source);
        let old = file.document.style();
        let unusable = &file.source.header_style().unusable;
        let is_same = |s: &Setting| {
            style.text(*s) == old.text(*s) && !(style.is_dropped(*s) && unusable.contains(s))
        };
        if allowed.is_err() || Setting::ALL.iter().all(is_same) {
            prop_assert_eq!(written, text);
            return Ok(());
        }
        let again = read(&written);
        prop_assert!(again.document.same_content(&file.document), "{}", written);
        prop_assert_eq!(again.source.header_style().problem, None);
        for setting in Setting::ALL {
            prop_assert_eq!(again.document.style().text(setting), style.text(setting));
        }
        // The lines outside the style are all there, in order.
        let mut left = written.lines();
        let mut in_style = false;
        for line in text.lines() {
            in_style = line.starts_with("style:") || (in_style && (line.is_empty() || line.starts_with([' ', '#'])));
            if !in_style && !line.is_empty() && again.source.header().is_some() {
                prop_assert!(left.any(|l| l == line), "{:?} is gone from {}", line, written);
            }
        }
    }
}
