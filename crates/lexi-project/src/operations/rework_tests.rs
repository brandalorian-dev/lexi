//! Tests for entries that get another name, go to the Archive or are deleted.

use std::collections::BTreeMap;

use lexi_core::metadata::Times;

use super::tests::{Temp, put_file, stopped, text};
use super::*;
use crate::index::Index;

const MARA: &str = "Compendium/Characters/Major/Mara Voss.md";
const NORA: &str = "Compendium/Characters/Major/Nora Voss.md";
const TOM: &str = "Compendium/Characters/Major/Tom.md";
const A: &str = "Publications/Book/a.md";
const B: &str = "Publications/Book/b.md";

fn story(temp: &Temp) -> Project {
    let project = temp.project(&[A, B, MARA, TOM]);
    put_file(
        &project,
        MARA,
        "---\nnames:\n  - kind: full name\n  - name: Mara\n    kind: given name\n---\n\n[[Mara Voss|Mara]] and [[Tom]].\n",
    );
    put_file(
        &project,
        TOM,
        "---\nlinks:\n  - to: '[[Mara Voss]]' # sister\n    kind: sibling of\n---\n\n[[Mara Voss|Mara]]\n",
    );
    put_file(
        &project,
        A,
        "---\nlinks:\n  - to: '[[Mara Voss]]'\n---\n\n[[Mara Voss]] ran to [[Mara Voss|the keeper]].\n\n_x_ [[Mara Voss|Captain Mara]] [[Tom]] Mara\n",
    );
    put_file(
        &project,
        B,
        "- [[Mara Voss|Mara]]\n- [[Mara Voss|Nora]]\r\n",
    );
    project
}

fn say() -> LinksTo {
    let words = [
        ("Mara", "Nora"),
        ("Mara Voss", "Nora Voss"),
        ("Captain Mara", "Captain Nora"),
    ];
    LinksTo::Say(words.map(|(a, b)| (a.to_owned(), b.to_owned())).into())
}

fn name(from: Option<usize>, name: Option<&str>, kind: &str) -> NameChange {
    NameChange {
        from,
        name: name.map(str::to_owned),
        kind: Some(kind.to_owned()),
        underline: None,
        times: Times::default(),
    }
}

fn change(links: LinksTo) -> EntryChange {
    EntryChange {
        path: MARA.to_owned(),
        names: Some(vec![
            name(Some(0), None, "full name"),
            name(Some(1), Some("Nora"), "given name"),
        ]),
        group: None,
        links,
    }
}

fn only(links: LinksTo) -> EntryChange {
    EntryChange {
        names: None,
        ..change(links)
    }
}

fn run(project: &Project, action: Action, changes: &[EntryChange]) -> Result<Done> {
    project.change_entries(&mut Index::new(project.root()), &[], action, changes)
}

fn undo(project: &Project, undo: &Undo) -> Done {
    let mut index = Index::new(project.root());
    let done = project.following(&mut index, &[], |p| p.undo(undo));
    done.unwrap()
}

/// All texts, by their files.
fn texts(project: &Project) -> BTreeMap<String, String> {
    let mut index = Index::new(project.root());
    index.update(crate::index::listed(&project.tree()));
    let files = index.files().filter(|f| f.is_text);
    files
        .map(|f| (f.path.clone(), text(project, &f.path)))
        .collect()
}

const RENAME: Action = Action::Rename(MARA, "Nora Voss");

#[test]
fn an_entry_is_renamed_with_all_references() {
    let temp = Temp::new();
    let project = story(&temp);
    let before = texts(&project);
    let done = run(&project, RENAME, &[change(say())]).unwrap();
    assert_eq!(
        text(&project, NORA),
        "---\nnames:\n  - kind: full name\n  - name: Nora\n    kind: given name\n---\n\n[[Nora Voss|Nora]] and [[Tom]].\n"
    );
    assert_eq!(
        text(&project, A),
        "---\nlinks:\n  - to: '[[Nora Voss]]'\n---\n\n[[Nora Voss]] ran to [[Nora Voss|the keeper]].\n\n_x_ [[Nora Voss|Captain Nora]] [[Tom]] Mara\n"
    );
    assert_eq!(
        text(&project, B),
        "- [[Nora Voss|Nora]]\n- [[Nora Voss|Nora]]\r\n"
    );
    assert!(text(&project, TOM).contains("to: '[[Nora Voss]]' # sister"));
    assert_eq!(done.notices, []);
    assert_eq!(done.written.len(), 4);
    assert_eq!(done.moved, [(MARA.to_owned(), NORA.to_owned())]);
    assert!(!project.has_unfinished_links());
    let undone = undo(&project, &done.undo.unwrap());
    assert!(undone.work.unwrap().back && undone.notices.is_empty());
    assert_eq!(texts(&project), before);
}

#[test]
fn undoing_keeps_what_was_written_since() {
    let temp = Temp::new();
    let project = story(&temp);
    let before = texts(&project);
    let undone = |links, more: &str| {
        let done = run(&project, RENAME, &[change(links)]).unwrap();
        for path in [A, B, NORA] {
            put_file(&project, path, &(text(&project, path) + more));
        }
        let undone = undo(&project, &done.undo.unwrap());
        assert_eq!(undone.notices, []);
        for (path, old) in &before {
            let more = if path == TOM { "" } else { more };
            assert_eq!(text(&project, path), format!("{old}{more}"));
            put_file(&project, path, old);
        }
    };
    undone(say(), "\nMore.\n");
    undone(LinksTo::Remove, "\nMore.\n");
}

#[test]
fn links_are_removed_with_the_name() {
    let temp = Temp::new();
    let project = story(&temp);
    let before = texts(&project);
    let done = run(&project, RENAME, &[change(LinksTo::Remove)]).unwrap();
    assert_eq!(
        text(&project, A).split_once("Mara Voss").unwrap().1,
        " ran to the keeper.\n\n_x_ Captain Mara [[Tom]] Mara\n"
    );
    assert!(!text(&project, TOM).contains("[["));
    assert!(text(&project, NORA).ends_with("Mara and [[Tom]].\n"));
    undo(&project, &done.undo.unwrap());
    assert_eq!(texts(&project), before);
}

#[test]
fn names_change_where_the_file_keeps_its_own() {
    let temp = Temp::new();
    let project = story(&temp);
    let before = texts(&project);
    let done = run(&project, Action::Stay, &[change(say())]).unwrap();
    assert_eq!(done.moved, [(MARA.to_owned(), MARA.to_owned())]);
    assert!(text(&project, A).contains("[[Mara Voss|Nora Voss]] ran"));
    assert!(text(&project, MARA).contains("name: Nora"));
    undo(&project, &done.undo.unwrap());
    assert_eq!(texts(&project), before);
    // One that is not there.
    let mut wrong = change(say());
    wrong.names = Some(vec![name(Some(7), Some("x"), "given name")]);
    assert!(matches!(
        run(&project, RENAME, &[wrong]),
        Err(OperationError::Header)
    ));
    assert_eq!(texts(&project), before);
}

#[test]
fn links_go_when_an_entry_does() {
    let temp = Temp::new();
    let project = story(&temp);
    let before = texts(&project);
    let both = [MARA, TOM];
    let changes = [MARA, TOM].map(|path| EntryChange {
        path: path.to_owned(),
        ..only(LinksTo::Remove)
    });
    let done = run(&project, Action::Archive(&both), &changes).unwrap();
    assert_eq!(
        text(&project, B),
        "- Mara\n- Nora\r\n",
        "links from outside go"
    );
    // What went along still leads there.
    let there = text(&project, "Archive/Tom.md");
    assert_eq!(there, before[TOM]);
    undo(&project, &done.undo.unwrap());
    assert_eq!(texts(&project), before);

    let paths = [MARA];
    let changes = [only(LinksTo::Remove)];
    let mut index = Index::new(project.root());
    let delete = |p: &Project| p.delete_with(&paths, |file| Ok(fs::remove_file(file)?));
    let done = project
        .reworking(&mut index, &[], Action::Delete(&paths), &changes, delete)
        .unwrap();
    assert!(done.undo.is_none());
    assert_eq!(text(&project, B), "- Mara\n- Nora\r\n");
    // Nothing is removed for one that could not be deleted.
    let changes = [EntryChange {
        path: TOM.to_owned(),
        ..only(LinksTo::Remove)
    }];
    let paths = [TOM];
    let fail = |p: &Project| p.delete_with(&paths, |_| Err(OperationError::Fixed));
    let done = project
        .reworking(&mut index, &[], Action::Delete(&paths), &changes, fail)
        .unwrap();
    assert!(done.failed.is_some());
    assert!(text(&project, A).contains("[[Tom]]"));
}

#[test]
fn what_is_left_behind_loses_its_links_too() {
    let temp = Temp::new();
    let project = story(&temp);
    let paths = [MARA, TOM];
    let changes = paths.map(|path| EntryChange {
        path: path.to_owned(),
        ..only(LinksTo::Remove)
    });
    let mut index = Index::new(project.root());
    let delete = |p: &Project| {
        p.delete_with(&paths, |file| match file.ends_with("Tom.md") {
            true => Err(OperationError::Fixed),
            false => Ok(fs::remove_file(file)?),
        })
    };
    let done = project
        .reworking(&mut index, &[], Action::Delete(&paths), &changes, delete)
        .unwrap();
    assert!(done.failed.is_some());
    assert_eq!(done.work.unwrap().within, [MARA]);
    assert!(!text(&project, TOM).contains("[["));
    assert!(text(&project, A).contains("[[Tom]]"));
}

#[test]
fn an_undo_that_is_not_possible_changes_nothing() {
    for links in [say(), LinksTo::Remove] {
        let temp = Temp::new();
        let project = story(&temp);
        let before = texts(&project);
        let done = run(&project, RENAME, &[change(links)]).unwrap();
        let back = done.undo.unwrap();
        let after = texts(&project);
        // Another program has made a file with the old name.
        put_file(&project, MARA, "Another.\n");
        let undone = undo(&project, &back);
        assert!(undone.failed.is_some());
        assert_eq!((undone.moved, undone.work), (vec![], None));
        assert!(!project.has_unfinished_links());
        fs::remove_file(project.root().join(MARA)).unwrap();
        assert_eq!(texts(&project), after);
        // Then it can be tried again.
        undo(&project, &back);
        assert_eq!(texts(&project), before);
    }
}

#[test]
fn undoing_leaves_links_alone_that_said_the_new_name_before() {
    // One leads nowhere yet, and one shows the new name of the entry.
    let cases = [
        (RENAME, "[[Nora Voss]] and [[Nora Voss|Nora]]\n"),
        (
            Action::Stay,
            "[[Mara Voss|Nora]] and [[Mara Voss|Nora Voss]]\n",
        ),
    ];
    for (action, own) in cases {
        for more in ["", "\nMore.\n"] {
            let temp = Temp::new();
            let project = story(&temp);
            put_file(&project, B, own);
            let before = texts(&project);
            let done = run(&project, action, &[change(say())]).unwrap();
            assert_eq!(text(&project, B), own);
            if action == Action::Stay {
                put_file(&project, B, &format!("{own}{more}"));
            }
            let undone = undo(&project, &done.undo.unwrap());
            assert_eq!(undone.stayed, [B]);
            if action == Action::Stay {
                assert_eq!(text(&project, B), format!("{own}{more}"));
                put_file(&project, B, own);
            }
            assert_eq!(texts(&project), before);
        }
    }
}

#[test]
fn it_is_finished_after_a_crash() {
    let cases = [
        (RENAME, change(say())),
        (RENAME, change(LinksTo::Remove)),
        (Action::Stay, change(say())),
        (Action::Archive(&[MARA]), only(LinksTo::Remove)),
    ];
    for (action, change) in cases {
        let changes = [change];
        let reference = Temp::new();
        let project = story(&reference);
        let before = texts(&project);
        let done = run(&project, action, &changes).unwrap();
        let after = texts(&project);
        let moves = action != Action::Stay;
        for stop in 0.. {
            let temp = Temp::new();
            let project = story(&temp);
            let is_done = stopped(Some(stop), || run(&project, action, &changes)).is_some();
            project.finish_links(&mut Index::new(project.root()));
            assert!(!project.has_unfinished_links());
            let now = texts(&project);
            let is_there = project.root().join(MARA).is_file();
            // Before it was written down, or before the file moved, nothing has happened.
            if moves && is_there || now == before {
                assert_eq!(now, before, "{action:?} {stop}");
            } else {
                assert_eq!(now, after, "{action:?} {stop}");
            }
            if is_done {
                assert!(stop > 3);
                break;
            }
        }
        let back = done.undo.unwrap();
        for stop in 0.. {
            let temp = Temp::new();
            let project = story(&temp);
            run(&project, action, &changes).unwrap();
            let is_done = stopped(Some(stop), || undo(&project, &back)).is_some();
            project.finish_links(&mut Index::new(project.root()));
            let now = texts(&project);
            let is_there = project.root().join(MARA).is_file();
            if moves && !is_there || now == after {
                assert_eq!(now, after, "undoing {action:?} {stop}");
            } else {
                assert_eq!(now, before, "undoing {action:?} {stop}");
            }
            if is_done {
                break;
            }
        }
    }
}

#[test]
fn a_rank_changes_with_those_who_have_it() {
    let guard = "Compendium/Organizations/Guard.md";
    let temp = Temp::new();
    let project = temp.project(&[guard, MARA, TOM, A]);
    let ranks =
        "---\nfields:\n  Ranks and positions:\n    - Name: Lantern Captain\n      Duties: x\n---\n";
    put_file(&project, guard, ranks);
    let member = "---\nnames:\n  - name: Lantern Captain\n    kind: formal rank\nlinks:\n  - to: '[[Guard]]'\n    kind: member of\n---\n";
    put_file(&project, MARA, member);
    put_file(&project, A, "[[Mara Voss|Lantern Captain Voss]]\n");
    let before = texts(&project);
    let mut index = Index::new(project.root());
    index.update(crate::index::listed(&project.tree()));
    let members = index.members_of(guard);
    assert_eq!(members.len(), 1);
    assert_eq!(members[0].path, MARA);
    let words = ("Lantern Captain Voss".into(), "Lamp Captain Voss".into());
    let changes = [
        EntryChange {
            path: guard.to_owned(),
            names: None,
            group: Some(GroupChange {
                field: "Ranks and positions".into(),
                at: 0,
                name: "Name".into(),
                text: "Lamp Captain".into(),
            }),
            links: LinksTo::Keep,
        },
        EntryChange {
            path: MARA.to_owned(),
            names: Some(vec![name(Some(0), Some("Lamp Captain"), "formal rank")]),
            group: None,
            links: LinksTo::Say(vec![words]),
        },
    ];
    let done = run(&project, Action::Stay, &changes).unwrap();
    assert_eq!(
        text(&project, guard),
        ranks.replace("Lantern Captain", "Lamp Captain")
    );
    assert_eq!(text(&project, A), "[[Mara Voss|Lamp Captain Voss]]\n");
    assert_eq!(done.work.as_ref().unwrap().headers, [guard, MARA]);
    undo(&project, &done.undo.unwrap());
    assert_eq!(texts(&project), before);
}

#[test]
fn links_into_entries_are_counted() {
    let temp = Temp::new();
    let project = story(&temp);
    let mut index = Index::new(project.root());
    index.update(crate::index::listed(&project.tree()));
    let into = index.links_into(&[MARA], true);
    assert_eq!(
        (into.relationships, into.assignments, into.files),
        (1, 1, 4)
    );
    assert_eq!(into.words[0], ("Mara".to_owned(), 3));
    assert_eq!(into.words.len(), 5);
    // Those among what goes together do not count, and neither do files that are no entries.
    let major = index.links_into(&["Compendium/Characters/Major"], false);
    assert_eq!(
        (major.relationships, major.assignments, major.files),
        (0, 1, 2)
    );
    assert_eq!(index.links_into(&[A], false).files, 0);
    assert_eq!(project.mentions(&[A.to_owned()], &["Mara".to_owned()]), 1);
}
