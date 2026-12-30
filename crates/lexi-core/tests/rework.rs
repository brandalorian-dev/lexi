//! Links to an entry that gets another name or goes (M4_PLAN 3.4): in the text of a file, and
//! in a document with its undo history.

use lexi_core::markdown::{links, mentions, metadata_of, read, taken_back, with_rework, write};
use lexi_core::metadata::{Link, Name};
use lexi_core::{
    BlockContent, BlockKind, Document, Editor, LinkWords, MarkKind, Metadata, Position, Relink,
    Rework, Selection,
};
use proptest::prelude::*;

const WORDS: [(&str, &str); 5] = [
    ("Mara", "Nora"),
    ("Mara Voss", "Nora Voss"),
    ("Captain Mara Voss", "Captain Nora Voss"),
    ("Red", "*R|d*"),
    ("Voss", "Vo"),
];

fn say(words: &[(&str, &str)]) -> Rework {
    let mut rework = Rework::default();
    let words = words.iter().map(|(a, b)| ((*a).into(), (*b).into()));
    rework.add(
        ["Mara".into(), "x/Mara".into()],
        LinkWords::Say(words.collect()),
    );
    rework
}

fn remove() -> Rework {
    let mut rework = Rework::default();
    rework.add(["Mara".into(), "x/Mara".into()], LinkWords::Remove);
    rework
}

#[test]
fn linked_words_change() {
    for (before, after) in [
        ("[[Mara]] ran.", "[[Mara|Nora]] ran."),
        (
            "[[Mara|Captain Mara Voss]], [[x/Mara#Youth|Mara]] and Mara",
            "[[Mara|Captain Nora Voss]], [[x/Mara#Youth|Nora]] and Mara",
        ),
        // What is none of the names stays, and so do links to others.
        (
            "[[Mara|the keeper]] [[Tom|Mara]] `[[Mara]]`",
            "[[Mara|the keeper]] [[Tom|Mara]] `[[Mara]]`",
        ),
        (
            "[[Mara|**Mara Voss**]] _x_  y",
            "[[Mara|**Nora Voss**]] _x_  y",
        ),
        (
            "| [[Mara]] | [[Mara\\|Mara Voss]] |\n|---|---|",
            "| [[Mara\\|Nora]] | [[Mara\\|Nora Voss]] |\n|---|---|",
        ),
        ("- ![[Mara]] [[Mara]]", "- ![[Mara]] [[Mara|Nora]]"),
        (
            "- a [[Mara|Mara\n  Voss]] _b_",
            "- a [[Mara|Nora Voss]] _b_",
        ),
        ("a\r\n[[Mara]]\r\n", "a\r\n[[Mara|Nora]]\r\n"),
    ] {
        assert_eq!(with_rework(before, &say(&WORDS)), (after.into(), 0));
    }
    // Signs that mean something are written so that they do not.
    let (text, failed) = with_rework("- [[Mara|Red]]\n\n[[Mara|Red]]\n", &say(&WORDS));
    assert_eq!(failed, 0);
    assert!(links(&text).iter().all(|l| l.words == "*R|d*"), "{text}");
    // Half of it is bold: that cannot stay, but the name changes.
    let (text, _) = with_rework("[[Mara|**Mara** Voss]] ran.", &say(&WORDS));
    assert_eq!(links(&text)[0].words, "Nora Voss");
}

#[test]
fn links_go_and_their_words_stay() {
    for (before, after) in [
        ("[[Mara]] ran.", "Mara ran."),
        ("[[Mara|*She*]] _ran_.", "*She* _ran_."),
        ("[[x/Mara#Youth]] [[Tom]]", "x/Mara#Youth [[Tom]]"),
        (
            "| [[Mara\\|a]] |\n|---|\n\n- [[Mara]]",
            "| a |\n|---|\n\n- Mara",
        ),
        (
            "---\nlinks:\n  - to: '[[Mara]]'\n    kind: friend of\n  - to: '[[Tom]]' # x\n---\n[[Mara]]\n",
            "---\nlinks:\n  - to: '[[Tom]]' # x\n---\nMara\n",
        ),
    ] {
        assert_eq!(with_rework(before, &remove()), (after.into(), 0));
    }
    let (text, failed) = with_rework("---\nlinks: [a: b\n---\n[[Mara]]", &remove());
    // Of a header that cannot be read the caller knows.
    assert_eq!((&*text, failed), ("---\nlinks: [a: b\n---\nMara", 0));
}

#[test]
fn a_change_is_taken_back_around_what_was_written_since() {
    let before =
        "---\nlinks:\n  - to: '[[Mara]]'\n---\n\n[[Mara]] ran.\n\nNo.\n\n[[Mara|She]] sat.\n";
    let after = with_rework(before, &remove()).0;
    assert_eq!(taken_back(&after, before, &after), (before.into(), true));
    let now = after.replace("No.", "No!\n\nMore.");
    let wanted = before.replace("No.", "No!\n\nMore.");
    assert_eq!(taken_back(&now, before, &after), (wanted, true));
    // A line that has changed itself keeps what it says now.
    let now = after.replace("Mara ran", "Mara walked");
    let wanted = before.replace("[[Mara]] ran", "Mara walked");
    assert_eq!(taken_back(&now, before, &after), (wanted, false));
}

#[test]
fn names_in_plain_text_are_counted() {
    let names = ["Mara".to_owned(), "Mara Voss".to_owned()];
    let text =
        "---\ntitle: Mara\n---\nMara, Mara Voss and Maras. [[Mara]] *Mara*'s `Mara`\n\n- Mara\n";
    assert_eq!(mentions(text, &names), 4);
    assert_eq!(mentions(text, &[]), 0);
}

#[test]
fn an_older_header_goes_along() {
    let name = |name: &str, kind: &str| Name {
        name: Some(name.into()),
        kind: Some(kind.into()),
        ..Name::default()
    };
    let with = |names: &[Name]| Metadata {
        names: names.to_vec(),
        ..Metadata::default()
    };
    let (given, red) = (name("Mara", "given name"), name("Red", "nickname"));
    let before = with(&[given.clone(), red.clone()]);
    let after = with(&[name("Nora", "given name"), red.clone()]);
    let mut rework = Rework::default();
    rework.set_header(before.clone(), after.clone());
    assert_eq!(rework.metadata(&before), Some(after.clone()));
    assert_eq!(
        rework.metadata(&with(&[given])),
        Some(with(&[name("Nora", "given name")]))
    );
    assert_eq!(rework.metadata(&with(&[red])), None);
    let mut editor = Editor::new(Document::new());
    editor.set_metadata(before.clone(), 0.0).unwrap();
    editor.type_text("x", 9e9).unwrap();
    editor.rework(&rework).unwrap();
    assert!(editor.undo().unwrap());
    assert_eq!(*editor.document().metadata(), after);
    assert!(editor.redo().unwrap());
    editor
        .rework_back(&Rework::default(), &Relink::default())
        .unwrap();
    assert_eq!(*editor.document().metadata(), before);
}

#[derive(Clone, Debug)]
enum Op {
    Select(usize, usize, usize, usize),
    Type(&'static str),
    Delete,
    Split,
    Mark,
    Paste(&'static str),
    Link(&'static str),
    Undo,
    Redo,
}

fn op() -> impl Strategy<Value = Op> {
    let place = (0..6usize, 0..14usize);
    prop_oneof![
        4 => (place.clone(), place).prop_map(|((a, b), (c, d))| Op::Select(a, b, c, d)),
        3 => prop::sample::select(vec!["x", "Mara", " ", "é"]).prop_map(Op::Type),
        3 => Just(Op::Delete),
        2 => Just(Op::Split),
        1 => Just(Op::Mark),
        2 => text().prop_map(Op::Paste),
        1 => prop::sample::select(vec!["Mara", "Tom"]).prop_map(Op::Link),
        3 => Just(Op::Undo),
        2 => Just(Op::Redo),
    ]
}

fn text() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec![
        "[[Mara]][[Mara|Voss]][[b|Mara]] ran.",
        "> **[[Mara|Mara Voss]]** ran.\n>\n> No.\n>\n> [[Mara]]",
        "- [[Mara]]\n- ![[Mara]] [[x/Mara|**Red**]]",
        "| [[Mara]] | [[Mara\\|Red]] |\n|---|---|",
        "# [[Mara|Captain Mara Voss]] é",
        "[[Mara|**Ma**ra]] and [[Tom]]",
        "[[Mara]]",
        "***",
        "None.",
    ])
}

fn run(editor: &mut Editor, op: &Op, now: f64) {
    let position = |block: usize, offset: usize| {
        let blocks = editor.document().blocks();
        let block = &blocks[block % blocks.len()];
        let text = block.text();
        let mut offset = offset.min(text.len());
        if block.kind() == BlockKind::Raw && offset > 0 {
            offset = text.len();
        }
        while !text.is_char_boundary(offset) {
            offset -= 1;
        }
        Position::new(block.id(), offset)
    };
    let _ = match op {
        Op::Select(a, b, c, d) => {
            let selection = Selection::new(position(*a, *b), position(*c, *d));
            editor.set_selection(selection)
        }
        Op::Type(text) => editor.type_text(text, now),
        Op::Delete => editor.delete_backward(now),
        Op::Split => editor.split_block(now),
        Op::Mark => editor.toggle_mark(MarkKind::Bold, now),
        Op::Paste(text) => editor.paste_blocks(read(text).document.contents(), now),
        Op::Link(target) => {
            let mut metadata = editor.document().metadata().clone();
            metadata.links.push(Link::new(target, None));
            editor.set_metadata(metadata, now)
        }
        Op::Undo => editor.undo().map(|_| ()),
        Op::Redo => editor.redo().map(|_| ()),
    };
}

fn check(old: &Editor, new: &Editor, rework: &Rework) -> Result<(), TestCaseError> {
    let content = |c: &BlockContent| rework.content(c).unwrap_or_else(|| c.clone());
    let wanted: Vec<_> = old.document().contents().iter().map(content).collect();
    prop_assert_eq!(new.document().contents(), wanted);
    let metadata = old.document().metadata();
    let metadata = rework
        .metadata(metadata)
        .unwrap_or_else(|| metadata.clone());
    prop_assert_eq!(new.document().metadata(), &metadata);
    new.document().check_invariants().unwrap();
    new.document().check_selection(new.selection()).unwrap();
    Ok(())
}

fn rework() -> impl Strategy<Value = Rework> {
    prop_oneof![
        Just(remove()),
        Just(say(&WORDS)),
        // Two that become one, and two that change places.
        Just(say(&[("Mara", "Red"), ("Voss", "Red")])),
        Just(say(&[
            ("Mara", "Voss"),
            ("Voss", "Mara"),
            ("Mara Voss", "é")
        ])),
    ]
}

proptest! {
    /// Each state in the history is what it was, with its links reworked.
    #[test]
    fn a_document_is_reworked_with_its_history(
        texts in prop::collection::vec(text(), 0..5),
        ops in prop::collection::vec(op(), 0..20),
        rework in rework(),
        more in prop::collection::vec(op(), 0..5),
    ) {
        let mut old = Editor::new(read(&texts.join("\n\n")).document);
        for (i, op) in ops.iter().enumerate() {
            run(&mut old, op, i as f64 * 400.0);
        }
        let mut new = old.clone();
        new.rework(&rework).unwrap();
        check(&old, &new, &rework)?;
        let mut there = (old.clone(), new.clone());
        while there.0.undo().unwrap() {
            prop_assert!(there.1.undo().unwrap());
            check(&there.0, &there.1, &rework)?;
        }
        prop_assert!(!there.1.undo().unwrap());
        while there.0.redo().unwrap() {
            prop_assert!(there.1.redo().unwrap());
            check(&there.0, &there.1, &rework)?;
        }
        prop_assert!(!there.1.redo().unwrap());

        // Taken back, it is as it was.
        let none = (Rework::default(), Relink::default());
        let mut back = new.clone();
        back.rework_back(&none.0, &none.1).unwrap();
        prop_assert_eq!(back.document().contents(), old.document().contents());
        back.document().check_selection(back.selection()).unwrap();
        while old.undo().unwrap() {
            prop_assert!(back.undo().unwrap());
            prop_assert_eq!(back.document().contents(), old.document().contents());
        }

        // With something written since, nothing breaks.
        for (i, op) in more.iter().enumerate() {
            run(&mut new, op, 1e5 + i as f64 * 400.0);
        }
        new.rework_back(&none.0, &none.1).unwrap();
        new.document().check_selection(new.selection()).unwrap();
        while new.undo().unwrap() {
            new.document().check_invariants().unwrap();
        }
        while new.redo().unwrap() {}
    }

    /// The text of a file says the same as the document would.
    #[test]
    fn a_file_reads_as_its_document(
        texts in prop::collection::vec(text(), 1..5),
        rework in rework(),
        header in prop::sample::select(vec!["", "---\nlinks:\n  - to: '[[Mara]]'\n---\n\n"]),
    ) {
        let text = format!("{header}{}\n", texts.join("\n\n"));
        let (new, failed) = with_rework(&text, &rework);
        prop_assert_eq!(failed, 0, "{:?}", text);
        let mut editor = Editor::new(read(&text).document);
        editor.rework(&rework).unwrap();
        prop_assert!(read(&new).document.same_content(editor.document()), "{:?}\n{:?}", text, new);
        prop_assert_eq!(&metadata_of(&new).metadata, editor.document().metadata());
        prop_assert_eq!(taken_back(&new, &text, &new).0, text.clone());
        let more = format!("{new}\nMore.\n");
        let (back, is_all) = taken_back(&more, &text, &new);
        if is_all {
            prop_assert_eq!(back, format!("{text}\nMore.\n"));
        }
        let _ = write(editor.document(), &read(&text).source);
    }
}
