//! Links that follow a file with another name, in a document with its undo history (ADR-0018).

use lexi_core::markdown::{
    MarkdownFile, differs_in_links, metadata_of, read, same_but_title, unread_links, with_links,
    write,
};
use lexi_core::metadata::Link;
use lexi_core::{BlockContent, Editor, MarkKind, Position, Relink, Run, Selection, link_name};
use proptest::prelude::*;

fn relink() -> Relink {
    let pairs = [
        ("Mara", "Nora Voss"),
        ("map.png", "Maps/map.png"),
        ("a", "b"),
    ];
    let owned = pairs.map(|(old, new)| (old.to_owned(), new.to_owned()));
    owned.into_iter().collect()
}

fn follow(text: &str) -> (String, usize) {
    with_links(text, &relink())
}

#[test]
fn a_name_is_read_from_a_target() {
    let name = |t| {
        let (name, place) = link_name(t);
        [name, place]
    };
    assert_eq!(name(" Mara "), ["Mara", ""]);
    assert_eq!(name("Mara\n  Voss # Youth#x"), ["Mara Voss", "# Youth#x"]);
    assert_eq!(name("#Youth"), ["", "#Youth"]);
    // Found by fuzzing: this ends a line too.
    assert_eq!(name("Mara\rVoss"), ["Mara Voss", ""]);
    assert_eq!(name("Mara\r\n Voss"), ["Mara Voss", ""]);
}

#[test]
fn the_links_of_a_file_follow() {
    for (before, after) in [
        ("[[Mara]], [[Maras]]", "[[Nora Voss|Mara]], [[Maras]]"),
        ("[[Mara |she]]", "[[Nora Voss|she]]"),
        ("[[Mara#Youth|she]]", "[[Nora Voss#Youth|she]]"),
        ("[[Mara|Nora Voss]]", "[[Nora Voss]]"),
        (
            "| [[Mara\\|Nora Voss]] |\n|---|",
            "| [[Nora Voss]] |\n|---|",
        ),
        ("![[map.png]]", "![[Maps/map.png]]"),
        (
            "---\nlinks:\n  - to: \"[[Mara]]\" # x\n    kind: friend of\n---\n[[Mara]]\n",
            "---\nlinks:\n  - to: \"[[Nora Voss]]\" # x\n    kind: friend of\n---\n[[Nora Voss|Mara]]\n",
        ),
    ] {
        assert_eq!(follow(before), (after.to_owned(), 0));
    }
    // Whatever another program has written around it.
    let header = |mara: &str| {
        format!("---\nlinks: [{{to: '[[{mara}|it''s she]]', x: 1}}, {{to: \"[[c]]\"}}] # y\n---\n")
    };
    assert_eq!(follow(&header("Mara")), (header("Nora Voss"), 0));
    // A header that cannot be read keeps nothing else back.
    let text = "---\nlinks: [a: b\n---\n[[Mara]]\n";
    assert_eq!(
        follow(text).0,
        text.replace("[[Mara]]", "[[Nora Voss|Mara]]")
    );
}

#[test]
fn no_undo_brings_an_old_name_back() {
    let table = "| ![[map.png]] | [[a\\|x]] |\n|---|---|";
    let MarkdownFile { document, source } = read(&format!("[[Mara]] ran.\n\n{table}\n"));
    let mut source = source;
    let mut editor = Editor::new(document);
    let first = editor.document().blocks()[0].id();
    let end = editor.document().end();
    let caret = Selection::caret(Position::new(first, 4));
    editor.set_selection(caret).unwrap();
    editor.type_text("!", 0.0).unwrap();
    // All of it goes, with the table that cannot be edited.
    let all = Selection::new(Position::new(first, 0), end);
    editor.set_selection(all).unwrap();
    editor.delete_selection(9e9).unwrap();
    let names: Vec<String> = editor.link_names().into_iter().collect();
    assert_eq!(names, ["Mara", "a", "map.png"]);
    editor.follow_links(&relink());
    source.follow_links(&relink());
    let names: Vec<String> = editor.link_names().into_iter().collect();
    assert_eq!(names, ["Maps/map.png", "Nora Voss", "b"]);
    assert!(editor.undo().unwrap());
    let end = editor.document().end();
    assert_eq!(editor.selection().head, end);
    let table = table
        .replace("map.png", "Maps/map.png")
        .replace("[[a", "[[b");
    let text = |words: &str| format!("[[Nora Voss|{words}]] ran.\n\n{table}\n");
    assert_eq!(
        write(editor.document(), &source),
        "[[Nora Voss|Mara]]! ran.\n\n".to_owned() + &table + "\n"
    );
    assert!(editor.undo().unwrap());
    assert_eq!(write(editor.document(), &source), text("Mara"));
    assert!(editor.redo().unwrap() && editor.redo().unwrap());
    editor.document().check_invariants().unwrap();
    assert!(editor.undo().unwrap());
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
    let place = (0..6usize, 0..12usize);
    prop_oneof![
        4 => (place.clone(), place).prop_map(|((a, b), (c, d))| Op::Select(a, b, c, d)),
        3 => prop::sample::select(vec!["x", "[[", "]]", " "]).prop_map(Op::Type),
        2 => Just(Op::Delete),
        1 => Just(Op::Split),
        1 => Just(Op::Mark),
        2 => text().prop_map(Op::Paste),
        1 => prop::sample::select(vec!["Mara", "other", "a#b"]).prop_map(Op::Link),
        3 => Just(Op::Undo),
        2 => Just(Op::Redo),
    ]
}

fn text() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec![
        "[[Mara]][[a|x]][[b|y]] ran.",
        "> **[[Mara|She]]** ran.\n>\n> No.\n>\n> [[Mara]]",
        "- [[a]]\n- ![[map.png|300]]",
        "| [[Mara]] | [[a\\|x]] |\n|---|---|",
        "# [[a#b]]",
        "None.",
        "[[Mara]]",
        "***",
    ])
}

/// Where the text is as long before links follow as after it.
fn position(editor: &Editor, block: usize, offset: usize) -> Position {
    let blocks = editor.document().blocks();
    let block = &blocks[block % blocks.len()];
    let (text, is_raw) = (block.text(), block.kind() == lexi_core::BlockKind::Raw);
    let offset = match offset {
        0 => 0,
        _ if is_raw => text.len(),
        n => n.min(text.len()),
    };
    Position::new(block.id(), offset)
}

/// `after`: the links have followed already.
fn run(editor: &mut Editor, op: &Op, now: f64, after: bool) {
    let blocks = |text: &str| -> Vec<BlockContent> {
        let text = if after {
            follow(text).0
        } else {
            text.to_owned()
        };
        read(&text).document.contents()
    };
    let _ = match op {
        Op::Select(a, b, c, d) => {
            let (from, to) = (position(editor, *a, *b), position(editor, *c, *d));
            editor.set_selection(Selection::new(from, to))
        }
        Op::Type(text) => editor.type_text(text, now),
        Op::Delete => editor.delete_backward(now),
        Op::Split => editor.split_block(now),
        Op::Mark => editor.toggle_mark(MarkKind::Bold, now),
        Op::Paste(text) => editor.paste_blocks(blocks(text), now),
        Op::Link(target) => {
            let mut metadata = editor.document().metadata().clone();
            let target = relink()
                .target(target)
                .filter(|_| after)
                .unwrap_or((*target).into());
            metadata.links.push(Link::new(&target, None));
            editor.set_metadata(metadata, now)
        }
        Op::Undo => editor.undo().map(|_| ()),
        Op::Redo => editor.redo().map(|_| ()),
    };
}

/// Whether the selection is between two links that touch and will be one once they have
/// followed: what is typed there is in none of them now, but would be in the one.
fn is_between_links(editor: &Editor) -> bool {
    let sel = editor.selection();
    let Some(block) = editor.document().block(sel.head.block) else {
        return false;
    };
    let (from, to) = (
        sel.anchor.offset.min(sel.head.offset),
        sel.anchor.offset.max(sel.head.offset),
    );
    let is_in_one = |follows: bool| {
        let target = |run: &Run| {
            let link = run.marks.link.clone()?;
            let new = relink().target(&link).filter(|_| follows);
            Some(new.unwrap_or(link))
        };
        let mut links = block
            .runs()
            .chunk_by(|a, b| a.end == b.start && target(a) == target(b));
        links.any(|l| target(&l[0]).is_some() && l[0].start < from && to < l[l.len() - 1].end)
    };
    sel.anchor.block == sel.head.block && is_in_one(true) && !is_in_one(false)
}

proptest! {
    /// It is as if the links had been like that from the start, however much is undone.
    #[test]
    fn a_document_follows_with_its_history(
        texts in prop::collection::vec(text(), 0..5),
        header in prop::sample::select(vec!["", "---\nlinks:\n  - to: '[[Mara]]'\n---\n\n"]),
        ops in prop::collection::vec(op(), 0..14),
        more in prop::collection::vec(op(), 0..10),
    ) {
        let text = format!("{header}{}\n", texts.join("\n\n"));
        let (old, new) = (read(&text), read(&follow(&text).0));
        let (mut a, mut a_source) = (Editor::new(old.document), old.source);
        let mut b = Editor::new(new.document);
        for (i, op) in ops.iter().enumerate() {
            if matches!(op, Op::Type(_) | Op::Mark) && is_between_links(&a) {
                continue;
            }
            run(&mut a, op, i as f64 * 400.0, false);
            run(&mut b, op, i as f64 * 400.0, true);
        }
        let on_disk = write(&a.document_to_save(), &a_source);
        a.follow_links(&relink());
        a_source.follow_links(&relink());
        // Now and then a block that was edited is written in another way, but it says the same.
        let (saved, on_disk) = (write(&a.document_to_save(), &a_source), follow(&on_disk).0);
        if saved != on_disk {
            prop_assert!(!ops.is_empty(), "{:?} {:?}", saved, on_disk);
            let (saved, on_disk) = (read(&saved).document, read(&on_disk).document);
            prop_assert!(saved.same_content(&on_disk), "{:?}\n{:?}", saved, on_disk);
        }
        for (i, op) in more.iter().enumerate() {
            prop_assert!(a.document().same_content(b.document()), "{:?}\n{:?}", a.document(), b.document());
            prop_assert_eq!(a.selection(), b.selection());
            a.document().check_invariants().unwrap();
            run(&mut a, op, 1e5 + i as f64 * 400.0, true);
            run(&mut b, op, 1e5 + i as f64 * 400.0, true);
        }
    }
}

/// All of them lead to one file.
fn merged() -> Relink {
    let pairs = ["Mara", "a", "b", "map.png", "a#b"].map(|old| (old.to_owned(), "Nora".to_owned()));
    pairs.into_iter().collect()
}

#[test]
fn only_links_and_the_title_differ() {
    let old = "---\nx: 1\nlinks:\n  - to: '[[a]]' # mine\n---\n\n[[Mara]] *and*  [[Nora]].\n";
    let now = "---\nx: 1\nlinks:\n  - to: '[[b]]' # mine\n---\n\n[[Nora|Mara]] *and*  [[Nora]].\n";
    assert!(differs_in_links(old, now) && differs_in_links(now, old));
    assert!(!same_but_title(old, now));
    let titled = old.replace("---\n\n", "title: A\n---\n\n");
    assert!(same_but_title(old, &titled) && differs_in_links(now, &titled));
    for (from, to) in [
        ("x: 1", "x: 2"),
        ("# mine", "# yours"),
        ("and", "or"),
        ("[[Nora]]", "[[Nora]] [[b]]"),
        ("[[Nora]]", "Nora"),
        ("  - to: '[[b]]' # mine\n", ""),
    ] {
        assert!(!differs_in_links(old, &now.replace(from, to)), "{to}");
    }
}

#[test]
fn links_in_a_header_that_cannot_be_read_are_known() {
    let unread = |text: &str| unread_links(text, &metadata_of(text));
    let link = "links:\n  - to: '[[Mara#x|her]]'\n";
    assert_eq!(unread(&format!("---\n{link}---\n[[a]]")), [""; 0]);
    assert_eq!(
        unread(&format!("---\n{link}x: a: b\n---\n[[a]]")),
        ["Mara#x"]
    );
    assert_eq!(unread("---\nlinks: '[[Mara]] [[a'\n---\n"), ["Mara"]);
    assert_eq!(unread("[[Mara]]"), [""; 0]);
}

proptest! {
    /// Links that have all got the same target get their own ones back, one by one.
    #[test]
    fn a_document_takes_links_one_by_one(
        texts in prop::collection::vec(text(), 1..5),
        ops in prop::collection::vec(op(), 0..10),
        typed in prop::option::of((0..6usize, 0..12usize)),
        more in prop::collection::vec(op(), 0..10),
    ) {
        let first = read(&format!("{}\n", texts.join("\n\n")));
        let mut editor = Editor::new(first.document);
        for (i, op) in ops.iter().enumerate() {
            run(&mut editor, op, i as f64 * 400.0, false);
        }
        let before = write(editor.document(), &first.source);
        let saved = read(&before).document;
        // Empty paragraphs at the end, for example, are not saved.
        prop_assume!(saved.same_content(editor.document()));
        editor.follow_links(&merged());
        let after = with_links(&before, &merged()).0;
        prop_assume!(with_links(&before, &merged()).1 == 0);
        prop_assert!(differs_in_links(&after, &before), "{after:?} {before:?}");
        if let Some((block, offset)) = typed {
            let caret = Selection::caret(position(&editor, block, offset));
            // There is no caret in what cannot be edited.
            if editor.set_selection(caret).is_err() {
                return Ok(());
            }
            let _ = editor.type_text("x", 1e5);
            // In a block with two links that are one now it cannot be told.
            if !editor.take_links(&saved) {
                return Ok(());
            }
            let links = |d: &lexi_core::Document| lexi_core::markdown::links(&write(d, &Default::default()));
            let targets = |d| links(d).into_iter().map(|l| l.target).collect::<Vec<_>>();
            prop_assert_eq!(targets(editor.document()), targets(&saved));
        } else {
            prop_assert!(editor.take_links(&saved));
            prop_assert!(editor.document().same_content(&saved));
        }
        editor.document().check_invariants().unwrap();
        for (i, op) in more.iter().enumerate() {
            run(&mut editor, op, 2e5 + i as f64 * 400.0, false);
            editor.document().check_invariants().unwrap();
        }
        while editor.undo().unwrap() {}
        editor.document().check_invariants().unwrap();
    }
}
