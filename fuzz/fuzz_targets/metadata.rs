//! Whatever a YAML header holds, a change of what it says about the file is written exactly
//! or refused, and changes nothing else in the file (ADR-0018).
#![no_main]

use lexi_core::Editor;
use lexi_core::markdown::{
    metadata_of, read, with_metadata, with_yaml_metadata, with_yaml_name_kinds,
    with_yaml_relationships, write, yaml_metadata, yaml_name_kinds, yaml_relationships,
};
use lexi_core::metadata::{Field, Link, Metadata, Name, NameKind, Relationship, Times};
use lexi_core::yaml::get;
use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;

const OTHERS: [&str; 4] = ["title", "style", "aliases", "relationships"];

#[derive(Arbitrary, Debug)]
enum Change<'a> {
    Summary(Option<&'a str>),
    Tag(&'a str),
    Untag,
    Keyword(&'a str),
    AddName(Option<&'a str>, Option<&'a str>, Option<bool>),
    SetName(u8, Option<&'a str>, Option<&'a str>, Option<bool>),
    DropName(u8),
    SwapNames,
    AddLink(&'a str, Option<&'a str>),
    SetLink(u8, &'a str, Option<&'a str>),
    DropLink(u8),
    SetNote(u8, &'a str),
    SetInGroup(u8, u8, &'a str, &'a str),
    AddGroup(&'a str, &'a str, &'a str),
    DropGroup(u8, u8),
    AddField(&'a str, &'a str),
    SetField(u8, &'a str),
    DropField(u8),
    SwapFields,
    NameTimes(u8, Option<&'a str>, Option<&'a str>),
    LinkTimes(u8, Option<&'a str>, Option<&'a str>),
    SetPast(&'a str, &'a str, Option<&'a str>),
    ChangePast(u8, u8, Option<&'a str>),
    NotePast(u8, &'a str),
    DropPast(u8),
    SwapPasts,
    RenameMoment(u8, &'a str),
    MergeMoments(u8, u8),
}

fn text(value: Option<&str>) -> Option<String> {
    value.map(str::to_owned)
}

fn times(after: Option<&str>, until: Option<&str>) -> Times {
    Times {
        after: text(after),
        until: text(until),
    }
}

impl Change<'_> {
    fn make(&self, m: &mut Metadata) {
        fn drop<T>(list: &mut Vec<T>, i: u8) {
            if !list.is_empty() {
                list.remove(usize::from(i) % list.len());
            }
        }
        fn at<T>(list: &mut [T], i: u8) -> Option<&mut T> {
            let len = list.len().max(1);
            list.get_mut(usize::from(i) % len)
        }
        match *self {
            Self::NameTimes(i, after, until) => {
                if let Some(n) = at(&mut m.names, i) {
                    n.times = times(after, until);
                }
            }
            Self::LinkTimes(i, after, until) => {
                if let Some(l) = at(&mut m.links, i) {
                    l.times = times(after, until);
                }
            }
            Self::SetPast(until, field, value) => {
                m.set_past(until, field, value);
            }
            Self::ChangePast(i, field, value) => {
                if let Some(past) = at(&mut m.history, i)
                    && let Some(field) = at(&mut past.fields, field)
                {
                    let (until, field) = (past.until.clone(), field.name.clone());
                    m.set_past(&until, &field, value);
                }
            }
            Self::NotePast(i, note) => {
                if let Some(past) = at(&mut m.history, i) {
                    let until = past.until.clone();
                    m.set_past_note(&until, note);
                }
            }
            Self::DropPast(i) => drop(&mut m.history, i),
            Self::SwapPasts => m.history.reverse(),
            Self::RenameMoment(i, to) => {
                if let Some(past) = at(&mut m.history, i) {
                    let from = past.until.clone();
                    m.rename_moment(&from, to);
                }
            }
            Self::MergeMoments(i, k) => {
                let into = at(&mut m.history, k).map(|p| p.until.clone());
                if let (Some(past), Some(into)) = (at(&mut m.history, i), into) {
                    let from = past.until.clone();
                    m.rename_moment(&from, &into);
                }
            }
            Self::Summary(to) => m.summary = text(to),
            Self::Tag(tag) => m.tags.push(tag.to_owned()),
            Self::Untag => m.tags.truncate(m.tags.len().saturating_sub(1)),
            Self::Keyword(word) => m.keywords.push(word.to_owned()),
            Self::AddName(name, kind, underline) => m.names.push(Name {
                name: text(name),
                kind: text(kind),
                underline,
                ..Name::default()
            }),
            Self::SetName(i, name, kind, underline) => {
                if let Some(n) = at(&mut m.names, i) {
                    (n.name, n.kind, n.underline) = (text(name), text(kind), underline);
                }
            }
            Self::DropName(i) => drop(&mut m.names, i),
            Self::SwapNames => m.names.reverse(),
            Self::AddLink(to, kind) => m.links.push(Link::new(to, kind)),
            Self::SetLink(i, to, kind) => {
                if let Some(link) = at(&mut m.links, i) {
                    link.set_target(to);
                    link.kind = text(kind);
                }
            }
            Self::DropLink(i) => drop(&mut m.links, i),
            Self::SetNote(i, note) => {
                if let Some(link) = at(&mut m.links, i) {
                    link.note = Some(note.to_owned());
                }
            }
            Self::SetInGroup(i, group, name, value) => {
                if let Some(field) = at(&mut m.fields, i) {
                    let (field, count) = (field.name.clone(), field.groups.len());
                    m.set_in_group(&field, usize::from(group) % (count + 1), name, value);
                    m.insert_group(&field, usize::from(group) % (count + 2), name, value);
                }
            }
            Self::AddGroup(field, name, value) => {
                m.set_in_group(field, 0, name, value);
            }
            Self::DropGroup(i, group) => {
                if let Some(field) = at(&mut m.fields, i) {
                    let (field, count) = (field.name.clone(), field.groups.len().max(1));
                    m.drop_group(&field, usize::from(group) % count);
                }
            }
            Self::AddField(name, value) => m.fields.push(Field::new(name, value)),
            Self::SetField(i, value) => {
                if let Some(field) = at(&mut m.fields, i) {
                    field.value = Some(value.to_owned());
                }
            }
            Self::DropField(i) => drop(&mut m.fields, i),
            Self::SwapFields => m.fields.reverse(),
        }
    }
}

#[derive(Arbitrary, Debug)]
struct Input<'a> {
    changes: [Option<Change<'a>>; 3],
    header: &'a str,
}

fuzz_target!(|input: Input| {
    let file_text = format!("---\n{}\n---\n\nOne\n\n- two\n", input.header);
    let file = read(&file_text);
    let old = metadata_of(&file_text);
    let mut to = old.metadata.clone();
    for change in input.changes.iter().flatten() {
        change.make(&mut to);
    }

    if let Ok(written) = with_metadata(&file_text, &to) {
        let new = metadata_of(&written);
        assert_eq!(new.unusable, old.unusable, "{written}");
        assert_eq!(
            with_metadata(&written, &new.metadata).as_ref(),
            Ok(&written)
        );
        let again = read(&written);
        assert!(again.document.same_content(&file.document), "{written}");
        assert_eq!(again.document.style(), file.document.style());
        // The lines between the first and the last of the header.
        let lines = |header: Option<&str>| {
            let mut lines: Vec<&str> = header.unwrap_or("").split_inclusive('\n').collect();
            lines.pop();
            lines.iter().skip(1).copied().collect::<String>()
        };
        let (before, after) = (lines(file.source.header()), lines(again.source.header()));
        if old.problem.is_none() && file.source.header().is_some() {
            for key in OTHERS {
                assert_eq!(get(&after, key), get(&before, key), "{written}");
            }
        }
        if to == old.metadata {
            assert_eq!(written, file_text);
        }
    }

    // In an open document, and undone.
    let before = write(&file.document, &file.source);
    let allowed = file.source.check_metadata(&to);
    let mut ed = Editor::new(file.document.clone());
    ed.set_metadata(to.clone(), 0.0).unwrap();
    let written = write(ed.document(), &file.source);
    if allowed.is_err() || to == *file.document.metadata() {
        assert_eq!(written, before);
    } else {
        assert!(
            read(&written).document.same_content(&file.document),
            "{written}"
        );
    }
    ed.undo().unwrap();
    assert_eq!(write(ed.document(), &file.source), before);

    // The same text as `folder.yaml` and `lexi.yaml`.
    let mut folder = yaml_metadata(input.header).metadata;
    for change in input.changes.iter().flatten() {
        change.make(&mut folder);
    }
    if let Ok(written) = with_yaml_metadata(input.header, &folder) {
        let new = yaml_metadata(&written);
        assert_eq!(with_yaml_metadata(&written, &new.metadata), Ok(written));
    }
    if let Ok(mut kinds) = yaml_relationships(input.header) {
        kinds.push(Relationship {
            name: "rival of".to_owned(),
            ..Relationship::default()
        });
        if let Ok(written) = with_yaml_relationships(input.header, &kinds) {
            assert_eq!(yaml_relationships(&written), Ok(kinds));
        }
    }
    if let Ok(mut kinds) = yaml_name_kinds(input.header) {
        kinds.push(NameKind {
            name: "guild rank".to_owned(),
            pattern: Some("{given name} of".to_owned()),
            ..NameKind::default()
        });
        if let Ok(written) = with_yaml_name_kinds(input.header, &kinds) {
            assert_eq!(yaml_name_kinds(&written), Ok(kinds));
        }
    }
});
