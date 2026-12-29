//! Tests for what the header says about the file (ADR-0018).

use lexi_core::Editor;
use lexi_core::markdown::{
    HeaderProblem, metadata_of, read, with_metadata, with_yaml_metadata, with_yaml_relationships,
    write, yaml_metadata, yaml_relationships,
};
use lexi_core::metadata::{Field, Link, Metadata, MetadataEntry, Name, Relationship};
use proptest::prelude::*;

const MARA: &str = "\
---
title: \"Mara?\" # mine
names:
  - name: Mara # short
    kind: given name
  - name: Red
    kind: nickname
    since: [1890, x] # by another program
    underline: false
keywords:
  - the keeper
tags: [ a, 'b c' ]
abstract: |-
  Keeps the lighthouse, and a secret

  about the night # of the storm.
links:
  - to: \"[[The Harbour Guild]]\"
    kind: member of
  - to: \"[[The lighthouse|home]]\"
fields:
  Role: Protagonist
  # to be decided
  Age: 43
  Seen: {in: [1, 2]}
style:
  size: 9pt
---

# Notes
";

fn name(name: &str, kind: Option<&str>) -> Name {
    Name {
        name: Some(name.to_owned()),
        kind: kind.map(str::to_owned),
        ..Name::default()
    }
}

/// The text after a change of what it says.
fn changed(text: &str, change: impl FnOnce(&mut Metadata)) -> String {
    let mut metadata = metadata_of(text).metadata;
    change(&mut metadata);
    let written = with_metadata(text, &metadata).unwrap();
    assert_eq!(metadata_of(&written).metadata, metadata, "{written}");
    written
}

#[test]
fn reads_all_entries() {
    let read = metadata_of(MARA);
    assert_eq!((read.problem, &*read.unusable), (None, &[][..]));
    let m = read.metadata;
    let secret = "Keeps the lighthouse, and a secret\n\nabout the night # of the storm.";
    assert_eq!(m.summary.as_deref(), Some(secret));
    assert_eq!(m.tags, ["a", "b c"]);
    assert_eq!(m.keywords, ["the keeper"]);
    let red = Name {
        underline: Some(false),
        ..name("Red", Some("nickname"))
    };
    assert_eq!(m.names, [name("Mara", Some("given name")), red]);
    let targets: Vec<&str> = m.links.iter().map(Link::target).collect();
    assert_eq!(targets, ["The Harbour Guild", "The lighthouse"]);
    assert_eq!(m.links[0].kind.as_deref(), Some("member of"));
    let fields: Vec<_> = m
        .fields
        .iter()
        .map(|f| (&*f.name, f.value.as_deref()))
        .collect();
    assert_eq!(
        fields,
        [
            ("Role", Some("Protagonist")),
            ("Age", Some("43")),
            ("Seen", None)
        ]
    );
    assert_eq!(read_of(MARA), m);
}

fn read_of(text: &str) -> Metadata {
    read(text).document.metadata().clone()
}

#[test]
fn a_change_touches_only_what_it_is_about() {
    let red = "  - name: Red\n    kind: nickname\n";
    assert_eq!(
        changed(MARA, |m| m.names[1].kind = None),
        MARA.replace(red, "  - name: Red\n")
    );
    assert_eq!(
        changed(MARA, |m| m.names[1].underline = Some(true)),
        MARA.replace("underline: false", "underline: true")
    );
    assert_eq!(
        changed(MARA, |m| m.names[0].name = Some("Nora".into())),
        MARA.replace("name: Mara # short", "name: Nora")
    );
    assert_eq!(
        changed(MARA, |m| m.names.swap(0, 1)),
        MARA.replace("  - name: Mara # short\n    kind: given name\n", "")
            .replace(
                "    underline: false\n",
                "    underline: false\n  - name: Mara # short\n    kind: given name\n"
            )
    );
    assert_eq!(
        changed(MARA, |m| m.links[1].set_target("Tower")),
        MARA.replace("The lighthouse|", "Tower|")
    );
    assert_eq!(
        changed(MARA, |m| m
            .links
            .push(Link::new("Tomas", Some("friend of")))),
        MARA.replace(
            "|home]]\"\n",
            "|home]]\"\n  - to: \"[[Tomas]]\"\n    kind: friend of\n"
        )
    );
    assert_eq!(
        changed(MARA, |m| m.fields[1].value = Some("44\nor so".into())),
        MARA.replace(
            "  # to be decided\n  Age: 43\n",
            "  Age: |-\n    44\n    or so\n"
        )
    );
    assert_eq!(
        changed(MARA, |m| m.summary = Some("One line".into())),
        MARA.replace(
            "|-\n  Keeps the lighthouse, and a secret\n\n  about the night # of the storm.\n",
            "One line\n"
        )
    );
    assert_eq!(
        changed(MARA, |m| m.tags.clear()),
        MARA.replace("tags: [ a, 'b c' ]\n", "")
    );
}

#[test]
fn what_is_emptied_goes() {
    let text = "---\nnames:\n  - kind: x\nabstract: |-\n  a\n  # b\n---\n\nOne\n";
    let empty = Metadata {
        summary: Some(String::new()),
        tags: vec![String::new()],
        names: vec![Name::default()],
        fields: vec![Field::new("Role", "")],
        ..Metadata::default()
    };
    assert_eq!(with_metadata(text, &empty).as_deref(), Ok("One\n"));
    assert_eq!(with_metadata("One\n", &empty).as_deref(), Ok("One\n"));
    // As in an open document.
    let file = read(text);
    let mut editor = Editor::new(file.document);
    editor.set_metadata(Metadata::default(), 0.0).unwrap();
    assert!(editor.take_changes().metadata);
    assert_eq!(write(editor.document(), &file.source), "One\n");
    editor.undo().unwrap();
    assert_eq!(write(editor.document(), &file.source), text);
}

#[test]
fn a_new_header_is_made() {
    let to = Metadata {
        summary: Some("a: b\n\n  c\n---".into()),
        keywords: vec!["the keeper".into(), "no".into()],
        fields: vec![Field::new("Age: true", "x\n")],
        ..Metadata::default()
    };
    let text = "---\nkeywords:\n  - the keeper\n  - \"no\"\nabstract: |-\n  a: b\n\n    c\n  ---\nfields:\n  \"Age: true\": \"x\\u000a\"\n---\n\nOne\n";
    assert_eq!(with_metadata("One\n", &to).as_deref(), Ok(text));
    assert_eq!(
        with_metadata("One\r\n", &to).unwrap(),
        text.replace('\n', "\r\n")
    );
    assert_eq!(read_of(text), to);
}

#[test]
fn a_value_that_ends_in_a_blank_line_can_be_replaced() {
    let link = |to, kind| Metadata {
        links: vec![Link::new(to, kind)],
        ..Metadata::default()
    };
    let text = with_metadata("One\n", &link("a", Some("x\n "))).unwrap();
    let to = link("b\n", None);
    let written = with_metadata(&text, &to).unwrap();
    assert_eq!(metadata_of(&written).metadata, to, "{written}");
}

#[test]
fn other_forms_are_kept() {
    for (entry, value) in [
        (MetadataEntry::Summary, "[a]"),
        (MetadataEntry::Tags, "[a, {b: c}]"),
        (MetadataEntry::Keywords, "{a: b}"),
        (MetadataEntry::Names, "Mara"),
        (MetadataEntry::Names, "[Mara]"),
        (MetadataEntry::Names, "[{name: [a]}]"),
        (MetadataEntry::Links, "[{kind: a}]"),
        (MetadataEntry::Links, "[{to: a, to: b}]"),
        (MetadataEntry::Fields, "[a]"),
        (MetadataEntry::Fields, "{a: b, a: c}"),
        (MetadataEntry::Tags, "a\ntags: b"),
    ] {
        let text = format!("{}: {value}\n", entry.key());
        let read = yaml_metadata(&text);
        assert_eq!(read.unusable, [entry], "{text}");
        assert_eq!(read.metadata, Metadata::default());
        let to = Metadata {
            summary: Some("x".into()),
            tags: vec!["x".into()],
            keywords: vec!["x".into()],
            names: vec![name("x", None)],
            links: vec![Link::new("x", None)],
            fields: vec![Field::new("x", "x")],
        };
        assert_eq!(
            with_yaml_metadata(&text, &to),
            Err(HeaderProblem::NotWritable)
        );
        // Another entry can still be changed.
        let mut other = Metadata::default();
        if entry == MetadataEntry::Tags {
            other.summary = Some("x".into());
        } else {
            other.tags = vec!["x".into()];
        }
        let written = with_yaml_metadata(&text, &other).unwrap();
        assert!(written.starts_with(&text), "{written}");
    }
    let locked = "---\ntitle: a: b\n---\nOne\n";
    assert_eq!(metadata_of(locked).problem, Some(HeaderProblem::Invalid));
    let mut to = Metadata::default();
    assert_eq!(with_metadata(locked, &to).as_deref(), Ok(locked));
    to.tags.push("x".into());
    assert_eq!(with_metadata(locked, &to), Err(HeaderProblem::Invalid));
    assert!(read(locked).source.check_metadata(&to).is_err());
}

#[test]
fn other_layouts_can_be_changed() {
    for (before, after) in [
        (
            "names:\n- name: a\n  x: |\n    1\n    2\n",
            "names:\n- name: b\n  x: |\n    1\n    2\n",
        ),
        (
            "names:\n  -   name: a\n      x: 1\n",
            "names:\n  -   name: b\n      x: 1\n",
        ),
        (
            "names: [{name: a, x: 1}] # c\n",
            "names: # c\n  - name: b\n    x: 1\n",
        ),
        (
            "names:\n  -\n    name: a\n    x: 1\n",
            "names:\n  - name: b\n    x: 1\n",
        ),
        (
            "names:\n  - {x: 1, name: a}\nb: 1\n",
            "names:\n  - x: 1\n    name: b\nb: 1\n",
        ),
        (
            "names:\n  - name: a\n    x: 1\n...\n",
            "names:\n  - name: b\n    x: 1\n...\n",
        ),
    ] {
        let mut to = yaml_metadata(before).metadata;
        assert_eq!(to.names, [name("a", None)], "{before}");
        to.names[0].name = Some("b".into());
        assert_eq!(with_yaml_metadata(before, &to).as_deref(), Ok(after));
    }
}

#[test]
fn style_title_and_metadata_go_together() {
    let mut file = read("One\n");
    let styled = read("---\nstyle:\n  size: 9pt\n---\n");
    let mut editor = Editor::new(file.document);
    editor
        .set_style(styled.document.style().clone(), 0.0)
        .unwrap();
    let to = Metadata {
        tags: vec!["x".into()],
        ..Metadata::default()
    };
    file.source.check_metadata(&to).unwrap();
    editor.set_metadata(to, 1.0).unwrap();
    assert!(
        file.source
            .follow_title("One\n", "---\ntitle: T\n---\n\nOne\n")
    );
    assert_eq!(
        write(editor.document(), &file.source),
        "---\nstyle:\n  size: 9pt\ntags:\n  - x\ntitle: T\n---\n\nOne\n"
    );
}

#[test]
fn kinds_of_relationships() {
    let text = "format: 1\nrelationships:\n  - name: mentor of\n    other: student of\n    color: red\n  - name: rival of\n";
    let mut kinds = yaml_relationships(text).unwrap();
    let mentor = Relationship {
        name: "mentor of".into(),
        other: Some("student of".into()),
        ..Relationship::default()
    };
    assert_eq!((kinds.len(), &kinds[0]), (2, &mentor));
    assert_eq!(with_yaml_relationships(text, &kinds).as_deref(), Ok(text));
    kinds[0].other = Some("pupil of".into());
    kinds.pop();
    let after = text
        .replace("student", "pupil")
        .replace("  - name: rival of\n", "");
    assert_eq!(with_yaml_relationships(text, &kinds), Ok(after.clone()));
    assert_eq!(
        with_yaml_relationships(&after, &[]).as_deref(),
        Ok("format: 1\n")
    );
    kinds[0].name.clear();
    assert!(with_yaml_relationships(text, &kinds).is_err());
    assert!(yaml_relationships("relationships: a\n").is_err());
}

fn texts() -> impl Strategy<Value = String> {
    prop_oneof![
        "[a-z]{0,4}",
        "[ -~é\n]{0,9}",
        "(a|#|-|\\.|:| |\n|---\n|'|\"|\\[){1,6}",
        any::<String>()
    ]
}

fn metadata() -> impl Strategy<Value = Metadata> {
    let some = || prop::option::of(texts());
    let list = || prop::collection::vec(texts(), 0..3);
    let names = prop::collection::vec((some(), some(), any::<Option<bool>>()), 0..3);
    let links = prop::collection::vec((texts(), some()), 0..3);
    let fields = prop::collection::vec((texts(), texts()), 0..3);
    (some(), list(), list(), names, links, fields).prop_map(|(summary, tags, keywords, n, l, f)| {
        Metadata {
            summary,
            tags,
            keywords,
            names: n
                .into_iter()
                .map(|(name, kind, underline)| Name {
                    name,
                    kind,
                    underline,
                    ..Name::default()
                })
                .collect(),
            links: l
                .iter()
                .map(|(to, kind)| Link::new(to, kind.as_deref()))
                .collect(),
            fields: f
                .iter()
                .map(|(name, value)| Field::new(name, value))
                .collect(),
        }
    })
}

proptest! {
    /// Whatever is filled in reads back, in a new header and over an old one.
    #[test]
    fn anything_reads_back(first in metadata(), second in metadata()) {
        let mut text = "One\n".to_owned();
        for to in [first, second] {
            // Two fields of one name are refused.
            let Ok(written) = with_metadata(&text, &to) else {
                let mut names: Vec<_> = to.fields.iter().filter(|f| f.value.as_deref() != Some("")).map(|f| &f.name).collect();
                let count = names.len();
                names.sort();
                names.dedup();
                prop_assert!(names.len() < count, "{:?}", to);
                return Ok(());
            };
            let read = metadata_of(&written);
            prop_assert_eq!(read.problem, None);
            prop_assert!(read.unusable.is_empty(), "{}", written);
            // Writing what is there changes nothing.
            prop_assert_eq!(with_metadata(&written, &read.metadata), Ok(written.clone()));
            prop_assert_eq!(with_metadata(&written, &to), Ok(written.clone()));
            prop_assert_eq!(read_of(&written), read.metadata);
            prop_assert!(written.ends_with("One\n"));
            text = written;
        }
        prop_assert_eq!(with_metadata(&text, &Metadata::default()), Ok("One\n".to_owned()));
    }
}
