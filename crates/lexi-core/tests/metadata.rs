//! Tests for what the header says about the file (ADR-0018).

use lexi_core::Editor;
use lexi_core::markdown::{
    HeaderProblem, metadata_of, read, unread_moment, with_metadata, with_yaml_metadata,
    with_yaml_name_kinds, with_yaml_relationships, write, yaml_metadata, yaml_name_kinds,
    yaml_relationships, yaml_unread_moment,
};
use lexi_core::metadata::{
    Bond, Field, Group, Link, Metadata, MetadataEntry, Name, NameKind, Past, Relationship, Times,
};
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
            history: vec![Past {
                until: "x".into(),
                note: Some("x".into()),
                ..Past::default()
            }],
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
fn what_lexi_does_not_know_stays_when_the_rest_is_cleared() {
    let clear = |text: &str| {
        let mut to = yaml_metadata(text).metadata;
        for name in &mut to.names {
            (name.name, name.kind, name.underline) = (None, Some(String::new()), None);
        }
        for link in &mut to.links {
            link.set_target("");
            link.kind = None;
        }
        with_yaml_metadata(text, &to).unwrap()
    };
    for (before, after) in [
        (
            "names:\n  - kind: full\n    since: 1890\n  - name: b\n",
            "names:\n  - since: 1890\n",
        ),
        (
            "names:\n  - name: a\n    underline: maybe\n",
            "names:\n  - underline: maybe\n",
        ),
        ("names:\n  - name: a\n    underline: yes\n", ""),
        (
            "links:\n  - to: '[[a]]'\n    since: 1890\n    kind: b\n  - to: c\n",
            "links:\n  - to: \"[[]]\"\n    since: 1890\n",
        ),
    ] {
        assert_eq!(clear(before), after);
        // It can go as a whole.
        assert_eq!(
            with_yaml_metadata(before, &Metadata::default()).as_deref(),
            Ok("")
        );
    }
}

#[test]
fn a_header_that_ends_at_a_lone_carriage_return_is_left_alone() {
    let mut to = Metadata::default();
    to.tags.push("x".into());
    for text in [
        "---\n...\rb: \n---\n\nOne\n",
        "---\ra: 1\r---\rOne\r",
        "---\ra: 1\n---\nOne\n",
    ] {
        assert_eq!(with_metadata(text, &to), Err(HeaderProblem::NotWritable));
    }
    let written = with_metadata("One\rTwo\r", &to).unwrap();
    assert_eq!(written, "---\ntags:\n  - x\n---\n\nOne\rTwo\r");
}

#[test]
fn text_that_ends_in_another_space_can_be_changed() {
    for end in ["\n\u{a0}", "\u{3000}", "\n\u{2003}\u{a0}"] {
        let to = Metadata {
            summary: Some(format!("a\nb{end}")),
            fields: vec![Field::new("A", &format!("a\nb{end}")), Field::new("B", "1")],
            ..Metadata::default()
        };
        let text = with_metadata("One\n", &to).unwrap();
        assert_eq!(metadata_of(&text).metadata, to);
        changed(&text, |m| m.fields[1].value = Some("2".into()));
        changed(&text, |m| m.summary = Some("c".into()));
        let without = changed(&text, |m| m.summary = None);
        assert!(!without.contains("abstract"));
    }
}

#[test]
fn unusual_lists_can_be_changed() {
    for (before, after) in [
        // An empty item.
        (
            "names:\n  - {}\n  - name: a\n",
            "names:\n  - {}\n  - name: z\n",
        ),
        // Blank lines that are part of a value.
        (
            "names:\n  - name: b\n    x: |+\n      1\n\n  - name: a\n",
            "names:\n  - name: b\n    x: |+\n      1\n\n  - name: z\n",
        ),
        (
            "names:\n  - x:\n      - >+ # y\n        1\n\n\n    name: a\nb: 1\n",
            "names:\n  - x:\n      - >+ # y\n        1\n\n\n    name: z\nb: 1\n",
        ),
        // And those that are not.
        (
            "names:\n  - x: |\n      1\n\n    name: a\n\n\nb: 1\n",
            "names:\n  - x: |\n      1\n    name: z\n\n\nb: 1\n",
        ),
        // Spaces that are part of a value.
        (
            "names:\n  - x: |-\n      1 \n         \n    name: a\n",
            "names:\n  - x: |-\n      1 \n         \n    name: z\n",
        ),
        // Items with other indents.
        (
            "names:\n  -   name: a\n  - name: b\n    z:\n      q: 1\n    y: |2\n        1\n\n      2\n",
            "names:\n  -   name: z\n  -   name: b\n      z:\n        q: 1\n      y: |2\n          1\n\n        2\n",
        ),
        (
            "names:\n  - name: a\n  -\n        z:\n        - q: 1\n        y: \"1\n          2\"\n",
            "names:\n  - name: z\n  - z:\n    - q: 1\n    y: \"1\n          2\"\n",
        ),
        // A dash on a line of its own after a nested entry.
        (
            "names:\n  - name: a\n    z:\n      q: 1\n  # c\n  -\n    name: b\n",
            "names:\n  - name: z\n    z:\n      q: 1\n  - name: b\n",
        ),
        // Over several lines in brackets.
        (
            "names: [{x: [1,\n  2], name: a}]\n",
            "names:\n  - x: [1,\n     2]\n    name: z\n",
        ),
    ] {
        let mut to = yaml_metadata(before).metadata;
        let is_a = |n: &&mut Name| n.name.as_deref() == Some("a");
        to.names.iter_mut().find(is_a).unwrap().name = Some("z".into());
        assert_eq!(
            with_yaml_metadata(before, &to).as_deref(),
            Ok(after),
            "{before}"
        );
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
    file.source
        .follow_title("One\n", "---\ntitle: T\n---\n\nOne\n");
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

const OUTFITS: &str = "\
fields:
  Role: Keeper
  Outfits: # of the first book
    - Name: Dress uniform
      Head: Cap # with a badge
      Torso: |-
        Blue coat,
        one button missing
      Seen: [1, 2]
    # c
    - Name: Oilskins
  Age: 43
";

#[test]
fn groups_are_read_and_changed() {
    let read = yaml_metadata(OUTFITS);
    assert!(read.unusable.is_empty());
    let groups = &read.metadata.fields[1].groups;
    let shown: Vec<_> = groups
        .iter()
        .map(|g| {
            let fields = g.fields.iter();
            fields
                .map(|f| (&*f.name, f.value.as_deref()))
                .collect::<Vec<_>>()
        })
        .collect();
    let coat = "Blue coat,\none button missing";
    assert_eq!(
        shown,
        [
            vec![
                ("Name", Some("Dress uniform")),
                ("Head", Some("Cap")),
                ("Torso", Some(coat)),
                ("Seen", None)
            ],
            vec![("Name", Some("Oilskins"))],
        ]
    );
    let set = |text: &str, at, name: &str, to: &str| {
        let mut metadata = yaml_metadata(text).metadata;
        assert!(metadata.set_in_group("Outfits", at, name, to));
        let written = with_yaml_metadata(text, &metadata).unwrap();
        assert_eq!(yaml_metadata(&written).metadata, metadata, "{written}");
        written
    };
    // All else stays as it is written; only a comment between the groups goes.
    let plain = OUTFITS.replace("    # c\n", "");
    assert_eq!(
        set(OUTFITS, 0, "Head", "Hat"),
        plain.replace("Cap # with a badge", "Hat")
    );
    assert_eq!(
        set(OUTFITS, 1, "Feet", "a: b\nc"),
        plain.replace(
            "Oilskins\n",
            "Oilskins\n      Feet: |-\n        a: b\n        c\n"
        )
    );
    assert_eq!(
        set(OUTFITS, 2, "Name", "Rags"),
        plain.replace("Oilskins\n", "Oilskins\n    - Name: Rags\n")
    );
    assert_eq!(
        set(OUTFITS, 0, "Torso", ""),
        plain.replace(
            "      Torso: |-\n        Blue coat,\n        one button missing\n",
            ""
        )
    );
    assert_eq!(
        set(OUTFITS, 1, "Name", ""),
        plain.replace("    - Name: Oilskins\n", "")
    );
    // A new one can stand anywhere among them.
    for (at, before) in [(0, "Dress uniform"), (1, "Oilskins")] {
        let mut metadata = read.metadata.clone();
        assert!(metadata.insert_group("Outfits", at, "Head", ""));
        assert_eq!(metadata, read.metadata);
        assert!(metadata.insert_group("Outfits", at, "Head", "Hood"));
        let before = format!("    - Name: {before}\n");
        assert_eq!(
            with_yaml_metadata(OUTFITS, &metadata).unwrap(),
            plain.replace(&before, &format!("    - Head: Hood\n{before}"))
        );
        assert!(!metadata.insert_group("Outfits", 4, "Head", "Hood"));
    }
    // Another field leaves them alone.
    let mut to = read.metadata.clone();
    to.fields[2].value = Some("44".into());
    assert_eq!(
        with_yaml_metadata(OUTFITS, &to),
        Ok(OUTFITS.replace("43", "44"))
    );
    // They go one by one, and the field with the last.
    to = read.metadata;
    to.drop_group("Outfits", 0);
    let one = with_yaml_metadata(OUTFITS, &to).unwrap();
    assert!(
        one.contains("  Outfits: # of the first book\n    - Name: Oilskins\n  Age"),
        "{one}"
    );
    to = yaml_metadata(&one).metadata;
    to.drop_group("Outfits", 0);
    assert_eq!(
        with_yaml_metadata(&one, &to).as_deref(),
        Ok("fields:\n  Role: Keeper\n  Age: 43\n")
    );
}

#[test]
fn groups_come_into_a_file_without_any() {
    let mut to = Metadata::default();
    assert!(to.set_in_group("a: b", 0, "Name", "x"));
    assert!(!to.set_in_group("a: b", 2, "Name", "x"));
    assert_eq!(
        with_yaml_metadata("", &to).as_deref(),
        Ok("fields:\n  \"a: b\":\n    - Name: x\n")
    );
    // Where nothing is written yet there is room for them.
    for empty in ["", " ~", " \"\""] {
        let text = format!("fields:\n  A:{empty}\n  B: c\n");
        let mut to = yaml_metadata(&text).metadata;
        assert!(to.set_in_group("A", 0, "Name", ""));
        assert_eq!(to, yaml_metadata(&text).metadata);
        assert!(to.set_in_group("A", 0, "Name", "x"));
        assert_eq!(
            with_yaml_metadata(&text, &to).as_deref(),
            Ok("fields:\n  A:\n    - Name: x\n  B: c\n")
        );
    }
    // Another list, or a text, is not taken for groups.
    for text in [
        "fields:\n  A: [b]\n",
        "fields:\n  A: b\n",
        "fields:\n  A: [{b: 1}, c]\n",
        "fields:\n  A: [{b: 1, b: 2}]\n",
    ] {
        let read = yaml_metadata(text);
        assert!(read.unusable.is_empty(), "{text}");
        let mut to = read.metadata.clone();
        assert!(!to.set_in_group("A", 0, "b", "x"), "{text}");
        to.drop_group("A", 0);
        assert_eq!(to, read.metadata);
    }
}

#[test]
fn a_relationship_can_have_a_note() {
    let text = "links:\n  - to: \"[[Tomas]]\"\n    kind: sibling of\n";
    let mut to = yaml_metadata(text).metadata;
    to.set_note(&Bond::of(Some("sibling of")), " Has not written \n", |t| {
        t == "Tomas"
    });
    let written = with_yaml_metadata(text, &to).unwrap();
    assert_eq!(written, format!("{text}    note: Has not written\n"));
    let mut to = yaml_metadata(&written).metadata;
    assert_eq!(to.links[0].note.as_deref(), Some("Has not written"));
    // Another target leaves it alone.
    to.links[0].set_target("Tom");
    let other = with_yaml_metadata(&written, &to).unwrap();
    assert_eq!(other, written.replace("Tomas", "Tom"));
    to.set_note(&Bond::of(Some("sibling of")), "", |_| true);
    assert_eq!(
        with_yaml_metadata(&other, &to),
        Ok(text.replace("Tomas", "Tom"))
    );
}

const HISTORY: &str = "\
names:
  - name: Mara Hale
  - name: Mara Voss
    kind: full name
    until: Book 1
links:
  - to: \"[[Harbor Guard]]\"
    kind: member of
    until: book 1
fields:
  Age: 31
history:
  - until: Book 1
    since: 1 # by another program
    note: She married Jon Hale.
    fields:
      Age: 24 # or 25
      Secret:
      Seen: [1, 2]
  - until: Before the war
    fields: {Age: 20}
";

fn until(moment: &str) -> Times {
    Times {
        until: Some(moment.to_owned()),
        after: None,
    }
}

/// The YAML text after a change of what it says.
fn yaml_changed(text: &str, change: impl FnOnce(&mut Metadata)) -> String {
    let mut to = yaml_metadata(text).metadata;
    change(&mut to);
    let written = with_yaml_metadata(text, &to).unwrap();
    assert_eq!(yaml_metadata(&written).metadata, to, "{written}");
    written
}

#[test]
fn reads_a_history() {
    let read = yaml_metadata(HISTORY);
    assert!(read.unusable.is_empty());
    let m = read.metadata;
    assert_eq!(m.names[1].times, until("Book 1"));
    assert_eq!(m.links[0].times, until("book 1"));
    let past = &m.history[0];
    assert_eq!(past.until, "Book 1");
    assert_eq!(past.note.as_deref(), Some("She married Jon Hale."));
    let fields = past.fields.iter();
    let fields: Vec<_> = fields.map(|f| (&*f.name, f.value.as_deref())).collect();
    assert_eq!(
        fields,
        [("Age", Some("24")), ("Secret", Some("")), ("Seen", None)]
    );
    assert_eq!(m.history[1].fields, [Field::new("Age", "20")]);
    // One without a moment, and one with two values for a field.
    for text in [
        "history:\n  - note: a\n",
        "history:\n  - until: a\n    fields: {b: 1, b: 2}\n",
        "history: a\n",
    ] {
        assert_eq!(yaml_metadata(text).unusable, [MetadataEntry::History]);
    }
}

#[test]
fn a_history_changes_only_where_it_does() {
    let set = |field: &'static str, text: Option<&'static str>| {
        yaml_changed(HISTORY, |m| {
            assert!(m.set_past(" book 1", field, text));
        })
    };
    let secret = set("Secret", Some("She has a son"));
    assert_eq!(
        secret,
        HISTORY.replace("      Secret:\n", "      Secret: She has a son\n")
    );
    let secret = set("Secret", None);
    assert_eq!(secret, HISTORY.replace("      Secret:\n", ""));
    let role = set("Role", Some(""));
    assert_eq!(
        role,
        HISTORY.replace("[1, 2]\n", "[1, 2]\n      Role: \"\"\n")
    );
    // What is no text cannot be changed.
    let mut m = yaml_metadata(HISTORY).metadata;
    assert!(!m.set_past("Book 1", "Seen", Some("a")));

    let note = yaml_changed(HISTORY, |m| m.set_past_note("Before the war", " Peace\n"));
    assert!(
        note.contains("    fields: {Age: 20}\n    note: Peace\n"),
        "{note}"
    );
    let none = yaml_changed(HISTORY, |m| m.set_past_note("Book 1", ""));
    assert_eq!(
        none,
        HISTORY.replace("    note: She married Jon Hale.\n", "")
    );
    let dropped = yaml_changed(HISTORY, |m| m.drop_past("before the war"));
    assert_eq!(
        dropped,
        HISTORY.replace("  - until: Before the war\n    fields: {Age: 20}\n", "")
    );

    // A new one, which goes again with its last field.
    let new = yaml_changed("", |m| {
        m.set_past("Book 2", "Age", Some("40"));
    });
    assert_eq!(
        new,
        "history:\n  - until: Book 2\n    fields:\n      Age: 40\n"
    );
    let mut m = yaml_metadata(&new).metadata;
    m.set_past("Book 2", "Age", None);
    assert_eq!(with_yaml_metadata(&new, &m).as_deref(), Ok(""));
}

#[test]
fn a_moment_gets_another_name() {
    let renamed = yaml_changed(HISTORY, |m| m.rename_moment("BOOK 1", "The first year"));
    let wanted = HISTORY.replace("until: Book 1", "until: The first year");
    assert_eq!(
        renamed,
        wanted.replace("until: book 1", "until: The first year")
    );
    let back = yaml_changed(&renamed, |m| m.rename_moment("The first year", "Book 1"));
    assert_eq!(back, HISTORY.replace("until: book 1", "until: Book 1"));

    // Another one takes its place. What that has goes first.
    let plain = HISTORY.replace("      Seen: [1, 2]\n", "");
    let plain = plain.replace("    since: 1 # by another program\n", "");
    let into = |m: &mut Metadata, from, to| {
        m.rename_moment(from, to);
        let written = with_yaml_metadata(&plain, m).unwrap();
        *m = yaml_metadata(&written).metadata;
        assert_eq!(m.history.len(), 1);
        let fields = m.history[0].fields.iter();
        let fields = fields.map(|f| format!("{}={}", f.name, f.value.as_deref().unwrap_or("?")));
        (m.history[0].until.clone(), fields.collect::<Vec<_>>())
    };
    let mut m = yaml_metadata(&plain).metadata;
    m.set_past_note("Before the war", "Peace");
    let (until, fields) = into(&mut m.clone(), "Book 1", "Before the war");
    assert_eq!(
        (&*until, fields.join(",")),
        ("Before the war", "Age=20,Secret=".into())
    );
    let (until, fields) = into(&mut m, "Before the war", "Book 1");
    assert_eq!(
        (&*until, fields.join(",")),
        ("Book 1", "Age=24,Secret=".into())
    );
    let note = m.history[0].note.as_deref();
    assert_eq!(note, Some("She married Jon Hale.; Peace"));
    assert!(m.has_moment("book 1", false) && !m.has_moment("Before the war", true));

    // What Lexi does not read stays in an item of its own.
    let written = yaml_changed(HISTORY, |m| m.rename_moment("Book 1", "Before the war"));
    let history = written.split_once("history:\n").unwrap().1;
    assert_eq!(
        history,
        "  - until: Before the war\n    since: 1 # by another program\n    fields:\n      Seen: [1, 2]\n  \
         - until: Before the war\n    fields:\n      Age: 20\n      Secret: \"\"\n    note: She married Jon Hale.\n"
    );
    // Unless the other one has a field of that name.
    let both = HISTORY.replace("{Age: 20}", "{Seen: now}");
    let written = yaml_changed(&both, |m| m.rename_moment("Book 1", "Before the war"));
    assert!(
        written.contains("Seen: now") && !written.contains("[1, 2]"),
        "{written}"
    );
}

#[test]
fn finds_a_moment_that_cannot_be_read() {
    let unread = |text: &str, name| yaml_unread_moment(text, &yaml_metadata(text), name);
    let history = "history:\n  - until: Book 1\n  - note: a\n";
    assert!(unread(history, " book 1"));
    // Another one, or a part of another name.
    assert!(!unread(history, "Book 2") && !unread(history, "Boo"));
    assert!(!unread("tags: [Book 1]\n", "Book 1"));
    assert!(unread("tags: {a: Book 1}\n", "Book 1") && unread("tags: [Book 1\n", "Book 1"));
    let file = "---\ntags: {a: Book 1}\n---\nBook 2\n";
    let header = metadata_of(file);
    assert!(unread_moment(file, &header, "Book 1") && !unread_moment(file, &header, "Book 2"));
}

#[test]
fn a_moment_is_a_tag() {
    let tags = |tags: &[&str], change: &dyn Fn(&mut Metadata)| {
        let mut m = Metadata {
            tags: tags.iter().map(|t| (*t).to_owned()).collect(),
            ..Metadata::default()
        };
        change(&mut m);
        m.tags.join(",")
    };
    let rename = |m: &mut Metadata| m.rename_moment("book 1", "Book 2");
    assert_eq!(tags(&["a", "Book 1", "b"], &rename), "a,Book 2,b");
    assert_eq!(
        tags(&["BOOK 2", "a", "Book 1"], &rename),
        "Book 2,a".replace("Book 2", "BOOK 2")
    );
    let all = ["Book 1".to_owned(), "Book 2".to_owned()];
    let set = |moment: Option<&'static str>| {
        let all = all.clone();
        move |m: &mut Metadata| m.set_moment(moment, &all)
    };
    assert_eq!(
        tags(&["a", "book 1", "b", "Book 2"], &set(Some("Book 2"))),
        "a,Book 2,b"
    );
    assert_eq!(tags(&["a", "Earlier"], &set(None)), "a");
    assert_eq!(tags(&["a"], &set(Some("Earlier"))), "a,Earlier");
}

#[test]
fn a_relationship_can_end() {
    let text = "links:\n  - to: \"[[Tom]]\"\n    kind: friend of\n    until: Book 1\n  - to: \"[[Tom]]\"\n    kind: friend of\n    after: Book 3\n";
    let first = Bond {
        kind: Some("friend of".into()),
        times: until("Book 1"),
    };
    // Each is changed for itself.
    let noted = yaml_changed(text, |m| m.set_note(&first, "At school", |_| true));
    assert_eq!(noted.matches("note").count(), 1);
    let one = yaml_changed(&noted, |m| m.change_links(&first, None, |_| true));
    assert_eq!(yaml_metadata(&one).metadata.links.len(), 1);
    let same = Bond {
        kind: first.kind.clone(),
        times: Times {
            after: Some("Book 3".into()),
            until: None,
        },
    };
    let one = yaml_changed(&noted, |m| m.change_links(&first, Some(&same), |_| true));
    assert_eq!(
        one,
        "links:\n  - to: \"[[Tom]]\"\n    kind: friend of\n    after: Book 3\n    note: At school\n"
    );
}

#[test]
fn kinds_of_names() {
    let text = "name_kinds:\n  - name: guild rank\n    use: in front\n    for: characters\n  - name: house name\n    pattern: \"{given name} of House {family name}\"\n    since: 1\n";
    let mut kinds = yaml_name_kinds(text).unwrap();
    assert_eq!(kinds[0].usage.as_deref(), Some("in front"));
    assert_eq!(kinds[0].entries.as_deref(), Some("characters"));
    assert_eq!(
        kinds[1].pattern.as_deref(),
        Some("{given name} of House {family name}")
    );
    kinds.push(NameKind {
        name: "street name".into(),
        ..NameKind::default()
    });
    let written = with_yaml_name_kinds(text, &kinds).unwrap();
    assert_eq!(written, format!("{text}  - name: street name\n"));
    assert!(yaml_name_kinds("name_kinds: a\n").is_err());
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
    let times = || (some(), some()).prop_map(|(after, until)| Times { after, until });
    let names = prop::collection::vec((some(), some(), any::<Option<bool>>(), times()), 0..3);
    let links = prop::collection::vec((texts(), some(), some(), times()), 0..3);
    let fields = || prop::collection::vec((texts(), texts()), 0..3);
    let groups = prop::collection::vec(prop::collection::vec(fields(), 0..3), 0..2);
    let history = prop::collection::vec((texts(), some(), fields()), 0..3);
    let fields = (fields(), groups, history);
    (some(), list(), list(), names, links, fields).prop_map(|(summary, tags, keywords, n, l, f)| {
        Metadata {
            summary,
            tags,
            keywords,
            names: n
                .into_iter()
                .map(|(name, kind, underline, times)| Name {
                    name,
                    kind,
                    underline,
                    times,
                    ..Name::default()
                })
                .collect(),
            links: l
                .iter()
                .map(|(to, kind, note, times)| {
                    let mut link = Link::new(to, kind.as_deref());
                    link.note.clone_from(note);
                    link.times.clone_from(times);
                    link
                })
                .collect(),
            fields: {
                let texts = |f: &[(String, String)]| -> Vec<Field> {
                    f.iter()
                        .map(|(name, value)| Field::new(name, value))
                        .collect()
                };
                let group = |f: &Vec<_>| Group {
                    fields: texts(f),
                    ..Group::default()
                };
                let groups = f.1.iter().enumerate().map(|(i, groups)| {
                    Field::of_groups(&format!("g{i}: #"), groups.iter().map(group).collect())
                });
                texts(&f.0).into_iter().chain(groups).collect()
            },
            history: (f.2.into_iter())
                .map(|(until, note, fields)| Past {
                    until,
                    note,
                    fields: (fields.iter())
                        .map(|(name, value)| Field::new(name, value))
                        .collect(),
                    ..Past::default()
                })
                .collect(),
        }
    })
}

/// Lines of an entry Lexi does not know, for a key that stands at `column`.
fn unknown(column: usize) -> impl Strategy<Value = String> {
    let i = " ".repeat(column);
    prop::sample::select(vec![
        "x: 1".to_owned(),
        "x: 1 # c".to_owned(),
        "x:".to_owned(),
        "x: a\u{a0}".to_owned(),
        format!("x:\n{i}  q: 1\n{i}  r: [1,\n{i}    2]"),
        format!("x:\n{i}- 1\n\n{i}  # c\n{i}- q: 1\n{i}  r: 2"),
        format!("x: |+\n{i}  1\n{i}   2\n\n"),
        format!("x: |\n{i}  1\n{i}  # 2\n\n"),
        format!("x: |-\n{i} 1 \n{i}    \n{i} \u{a0}"),
        format!("x: >1\n{i}  1\n\n{i} 2"),
        format!("x:\n{i} - q: |+\n{i}     1\n\n\n{i}   r: 1"),
        format!("x: \"1\n\n{i}   2 \\\n{i} 3\""),
        format!("x: 1\n{i}   2\n{i} 3"),
        format!("x: {{q: 1,\n{i}  r: 2}} # c"),
    ])
}

/// An item of a list as another program could write it, with a name in it or none.
fn item() -> impl Strategy<Value = String> {
    let entries = |column: usize, first: String| {
        let name = prop::option::of(prop::sample::select(vec!["name: a", "kind: b # c"]));
        (unknown(column), name, any::<bool>()).prop_map(move |(x, name, after)| {
            let mut all = vec![x];
            all.extend(name.map(str::to_owned));
            if after {
                all.reverse();
            }
            let between = format!("\n{}", " ".repeat(column));
            format!("{first}{}\n", all.join(&between))
        })
    };
    prop_oneof![
        entries(4, "  - ".into()),
        entries(6, "  -   ".into()),
        entries(5, "  -\n     ".into()),
        entries(4, "\n  # c\n  - ".into()),
        Just("  - {}\n".to_owned()),
        Just("  - {x: 1, name: a}\n".to_owned()),
    ]
}

proptest! {
    /// Lists of other programs can be changed, and what Lexi does not know stays.
    /// No blank line follows the list: it would become part of a `|+` value moved to its end.
    #[test]
    fn any_layout_can_be_changed(
        items in prop::collection::vec(item(), 1..5),
        which in any::<prop::sample::Index>(),
        what in 0..4,
        crlf in any::<bool>(),
    ) {
        let mut text = format!("a: 1\nnames:\n{}  - name: c\n# end\nb: 1\n", items.concat());
        if crlf {
            text = text.replace('\n', "\r\n");
        }
        let read = yaml_metadata(&text);
        prop_assert!(read.problem.is_none() && read.unusable.is_empty(), "{}", text);
        let mut to = read.metadata;
        let i = which.index(items.len());
        match what {
            0 => to.names[i].name = Some("z".into()),
            1 => (to.names[i].name, to.names[i].kind) = (None, None),
            2 => to.names.reverse(),
            _ => to.names.insert(i, name("z", None)),
        }
        let written = with_yaml_metadata(&text, &to);
        prop_assert!(written.is_ok(), "{}", text);
        let written = written.unwrap();
        prop_assert_eq!(written.matches("x:").count(), text.matches("x:").count(), "{}", written);
        prop_assert!(written.replace('\r', "").ends_with("\n# end\nb: 1\n"), "{}", written);
        prop_assert_eq!(yaml_metadata(&written).metadata, to);
    }

    /// Whatever is filled in reads back, in a new header and over an old one.
    #[test]
    fn anything_reads_back(first in metadata(), second in metadata()) {
        let mut text = "One\n".to_owned();
        for to in [first, second] {
            // Two fields of one name are refused.
            let Ok(written) = with_metadata(&text, &to) else {
                let twice = |fields: &[Field], is_past: bool| {
                    let filled = |f: &&Field| is_past || f.value.as_deref() != Some("");
                    let mut names: Vec<_> = fields.iter().filter(filled).map(|f| &f.name).collect();
                    let count = names.len();
                    names.sort();
                    names.dedup();
                    names.len() < count
                };
                let groups = to.fields.iter().flat_map(|f| &f.groups);
                let is_refused = twice(&to.fields, false)
                    || groups.into_iter().any(|g| twice(&g.fields, false))
                    || to.history.iter().any(|p| twice(&p.fields, true));
                prop_assert!(is_refused, "{:?}", to);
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
