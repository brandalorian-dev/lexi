//! Tests for the editing commands and the undo history (M1_PLAN section 3.2).

use lexi_core::find::{Finder, Query};
use lexi_core::style::Setting;
use lexi_core::words::{WordCount, count_words};
use lexi_core::{
    Align, BlockContent, BlockKind, Coverage, Document, Editor, Format, GROUP_PAUSE_MS, LinkAt,
    MarkKind, Marks, ParagraphSetting, Position, Run, Selection, SelectionState,
};
use proptest::prelude::*;

fn editor(contents: Vec<BlockContent>) -> Editor {
    Editor::new(Document::from_contents(contents).unwrap())
}

fn para(text: &str) -> BlockContent {
    BlockContent::paragraph(text).unwrap()
}

/// The document as (kind, text) pairs, for short assertions.
fn shape(ed: &Editor) -> Vec<(BlockKind, String)> {
    ed.document()
        .blocks()
        .iter()
        .map(|b| (b.kind(), b.text().to_owned()))
        .collect()
}

fn texts(ed: &Editor) -> Vec<String> {
    shape(ed).into_iter().map(|(_, t)| t).collect()
}

fn pos(ed: &Editor, block: usize, offset: usize) -> Position {
    Position::new(ed.document().blocks()[block].id(), offset)
}

fn caret_at(ed: &mut Editor, block: usize, offset: usize) {
    let p = pos(ed, block, offset);
    ed.set_selection(Selection::caret(p)).unwrap();
}

fn select(ed: &mut Editor, from: (usize, usize), to: (usize, usize)) {
    let sel = Selection::new(pos(ed, from.0, from.1), pos(ed, to.0, to.1));
    ed.set_selection(sel).unwrap();
}

fn type_keys(ed: &mut Editor, text: &str, start: f64) {
    for (i, c) in text.chars().enumerate() {
        ed.insert_text(&c.to_string(), start + i as f64 * 100.0)
            .unwrap();
    }
}

fn undo_all(ed: &mut Editor) -> usize {
    let mut groups = 0;
    while ed.undo().unwrap() {
        groups += 1;
    }
    groups
}

// Replacing

fn find(ed: &Editor, text: &str) -> Vec<lexi_core::find::Match> {
    let query = Query {
        text: text.into(),
        ..Query::default()
    };
    Finder::new(&query).find(ed.document())
}

#[test]
fn replace_all_is_one_undo_step_and_keeps_the_selection() {
    let mut ed = editor(vec![
        para("one two one"),
        BlockContent::raw("- one").unwrap(),
        heading("One"),
    ]);
    select(&mut ed, (0, 4), (0, 7));
    let matches = find(&ed, "one");
    assert_eq!(ed.replace_matches(&matches, "three", true, 0.0), Ok(3));
    assert_eq!(texts(&ed), ["three two three", "- one", "three"]);
    let sel = Selection::new(pos(&ed, 0, 6), pos(&ed, 0, 9));
    assert_eq!(ed.selection(), sel);
    assert_eq!(undo_all(&mut ed), 1);
    assert_eq!(texts(&ed), ["one two one", "- one", "One"]);

    // Nothing to do is no undo step.
    let matches = find(&ed, "two");
    assert_eq!(ed.replace_matches(&matches, "two", true, 0.0), Ok(0));
    assert_eq!(ed.replace_matches(&[], "two", true, 0.0), Ok(0));
    assert!(!ed.can_undo());
}

#[test]
fn replacing_one_match_leaves_the_caret_after_it() {
    let mut ed = editor(vec![para("one one")]);
    let matches = find(&ed, "one");
    ed.replace_matches(&matches[..1], "a\nb", true, 0.0)
        .unwrap();
    assert_eq!(texts(&ed), ["a b one"]);
    assert_eq!(ed.selection(), Selection::caret(pos(&ed, 0, 3)));
    let matches = find(&ed, "one");
    ed.replace_matches(&matches, "", true, 0.0).unwrap();
    assert_eq!(texts(&ed), ["a b "]);
    assert_eq!(ed.selection(), Selection::caret(pos(&ed, 0, 4)));
}

#[test]
fn replaced_text_keeps_its_formatting_and_link() {
    let link = Marks {
        link: Some("Tomas".into()),
        ..Marks::none()
    };
    let mut ed = editor(vec![
        para("ab ab Tomas Tomas")
            .with_runs(vec![
                Run::new(0, 1, Marks::bold()),
                Run::new(4, 5, Marks::italic()),
                Run::new(6, 11, link.clone()),
            ])
            .unwrap(),
    ]);
    let matches = find(&ed, "ab");
    ed.replace_matches(&matches, "xyz", true, 0.0).unwrap();
    let matches = find(&ed, "tomas");
    ed.replace_matches(&matches, "Tom", true, 0.0).unwrap();
    assert_eq!(texts(&ed), ["xyz xyz Tom Tom"]);
    assert_eq!(
        ed.document().blocks()[0].runs(),
        [Run::new(0, 3, Marks::bold()), Run::new(8, 11, link)]
    );
}

#[test]
fn replace_all_moves_what_is_between_the_matches() {
    let mut ed = editor(vec![
        para("a one b one c TWO d")
            .with_runs(vec![
                Run::new(0, 1, Marks::bold()),
                Run::new(5, 10, Marks::italic()),
                Run::new(14, 19, Marks::bold()),
            ])
            .unwrap(),
    ]);
    // From inside the second match to the end of the last word.
    select(&mut ed, (0, 9), (0, 19));
    let matches = find(&ed, "one");
    ed.replace_matches(&matches, "three", true, 0.0).unwrap();
    assert_eq!(texts(&ed), ["a three b three c TWO d"]);
    assert_eq!(
        ed.document().blocks()[0].runs(),
        [
            Run::new(0, 1, Marks::bold()),
            Run::new(7, 15, Marks::italic()),
            Run::new(18, 23, Marks::bold()),
        ]
    );
    let sel = Selection::new(pos(&ed, 0, 10), pos(&ed, 0, 23));
    assert_eq!(ed.selection(), sel);

    // Matches that are the same already stay, also as the first and the last.
    let before = ed.document().blocks()[0].runs().to_vec();
    let matches = find(&ed, "t");
    assert_eq!(ed.replace_matches(&matches, "T", true, 0.0), Ok(2));
    assert_eq!(texts(&ed), ["a Three b Three c TWO d"]);
    assert_eq!(ed.document().blocks()[0].runs(), before);
    ed.undo().unwrap();
    assert_eq!(ed.replace_matches(&matches, "t", true, 0.0), Ok(1));
    assert_eq!(texts(&ed), ["a three b three c tWO d"]);
    assert_eq!(ed.document().blocks()[0].runs(), before);
}

#[test]
fn replace_all_is_quick_in_one_long_paragraph() {
    let mut ed = editor(vec![para(&"the end of ".repeat(50_000))]);
    let matches = find(&ed, "the");
    // Anew for each match it would take minutes in a debug build.
    let started = std::time::Instant::now();
    let replaced = ed.replace_matches(&matches, "\"a\"", true, 0.0);
    assert!(started.elapsed().as_secs() < 10);
    assert_eq!(replaced, Ok(50_000));
    assert_eq!(texts(&ed), ["“a” end of ".repeat(50_000)]);
    ed.undo().unwrap();
    assert_eq!(texts(&ed), ["the end of ".repeat(50_000)]);
}

#[test]
fn replacing_uses_the_typing_aids() {
    let mut ed = editor(vec![para("x a x")]);
    let matches = find(&ed, "x");
    ed.replace_matches(&matches, "\"y\"--", true, 0.0).unwrap();
    assert_eq!(texts(&ed), ["“y”— a “y”—"]);
    ed.undo().unwrap();
    ed.replace_matches(&matches, "\"y\"--", false, 0.0).unwrap();
    assert_eq!(texts(&ed), ["\"y\"-- a \"y\"--"]);
    // The text before the match stays.
    let mut ed = editor(vec![para("a-x")]);
    let matches = find(&ed, "x");
    ed.replace_matches(&matches, "-", true, 0.0).unwrap();
    assert_eq!(texts(&ed), ["a--"]);
}

#[test]
fn pasted_plain_text_loses_what_nobody_sees() {
    let mut ed = editor(vec![para("")]);
    // Word gives a line break inside a paragraph as a vertical tab.
    ed.paste_text("\u{feff}one\u{b}two\u{0}\r\nthr\u{1f}ee\tx\u{2029}y", 0.0)
        .unwrap();
    assert_eq!(texts(&ed), ["one", "two", "three\tx", "y"]);
    let mut ed = editor(vec![para("")]);
    ed.paste_text("end.\u{c}Chapter 2\u{85}well\u{1e}known", 0.0)
        .unwrap();
    assert_eq!(texts(&ed), ["end.", "Chapter 2", "well-known"]);
}

// Typing aids

#[test]
fn undo_gives_back_what_was_typed() {
    let mut ed = Editor::new(Document::new());
    for (i, c) in "a \"b--".chars().enumerate() {
        ed.type_text(&c.to_string(), i as f64).unwrap();
    }
    assert_eq!(texts(&ed), ["a “b—"]);
    let mut seen = Vec::new();
    while ed.undo().unwrap() {
        seen.push(texts(&ed).remove(0));
    }
    assert_eq!(seen, ["a “b--", "a “", "a \"", ""]);
    while ed.redo().unwrap() {}
    assert_eq!(texts(&ed), ["a “b—"]);
    assert_eq!(ed.selection(), Selection::caret(pos(&ed, 0, 9)));

    // Typing goes on from what undo gave back.
    ed.undo().unwrap();
    ed.type_text("-", 10.0).unwrap();
    ed.type_text("c", 11.0).unwrap();
    assert_eq!(texts(&ed), ["a “b---c"]);
}

#[test]
fn typing_aids_keep_the_formatting() {
    let mut ed = editor(vec![para("ab")]);
    select(&mut ed, (0, 1), (0, 2));
    ed.toggle_mark(MarkKind::Italic, 0.0).unwrap();
    // Over the selection, then on at the caret.
    ed.type_text("\"", 1.0).unwrap();
    ed.type_text("c", 2.0).unwrap();
    assert_eq!(texts(&ed), ["a”c"]);
    assert_eq!(
        ed.document().blocks()[0].runs(),
        [Run::new(1, 5, Marks::italic())]
    );
    ed.undo().unwrap();
    ed.undo().unwrap();
    assert_eq!(texts(&ed), ["a\""]);
    ed.undo().unwrap();
    assert_eq!(texts(&ed), ["ab"]);

    // A mark chosen at the caret is for the changed character too.
    let mut ed = editor(vec![para("a")]);
    caret_at(&mut ed, 0, 1);
    ed.toggle_mark(MarkKind::Bold, 0.0).unwrap();
    ed.type_text("'", 1.0).unwrap();
    assert_eq!(
        ed.document().blocks()[0].runs(),
        [Run::new(1, 4, Marks::bold())]
    );
}

#[test]
fn a_paragraph_can_be_added_before_the_first_block() {
    let mut ed = editor(vec![BlockContent::raw("- a").unwrap(), para("b")]);
    ed.insert_paragraph_before(0.0).unwrap();
    assert_eq!(texts(&ed), ["", "- a", "b"]);
    assert_eq!(ed.selection(), Selection::caret(pos(&ed, 0, 0)));
    ed.undo().unwrap();
    assert_eq!(texts(&ed), ["- a", "b"]);
    assert_eq!(ed.selection(), Selection::caret(pos(&ed, 0, 0)));
}

#[test]
fn an_empty_paragraph_before_the_first_block_is_removed_by_deleting() {
    for forward in [false, true] {
        let delete = |ed: &mut Editor| {
            if forward {
                ed.delete_forward(1.0).unwrap();
            } else {
                ed.delete_backward(1.0).unwrap();
            }
        };
        let mut ed = editor(vec![BlockContent::raw("- a").unwrap(), para("b")]);
        ed.insert_paragraph_before(0.0).unwrap();
        delete(&mut ed);
        assert_eq!(texts(&ed), ["- a", "b"]);
        assert_eq!(ed.selection(), Selection::caret(pos(&ed, 0, 0)));
        ed.undo().unwrap();
        assert_eq!(texts(&ed), ["", "- a", "b"]);

        // Further down, deleting there still removes the block next to it.
        let mut ed = editor(vec![para("a"), para(""), BlockContent::scene_break()]);
        caret_at(&mut ed, 1, 0);
        delete(&mut ed);
        assert_eq!(ed.document().len(), 2);
        assert_eq!(texts(&ed)[0], "a");
    }
}

#[test]
fn an_unused_paragraph_keeps_what_can_be_redone() {
    let start = || {
        let mut ed = editor(vec![BlockContent::scene_break(), para("b")]);
        caret_at(&mut ed, 1, 1);
        ed.insert_text("1", 0.0).unwrap();
        ed.split_block(1.0).unwrap();
        ed.undo().unwrap();
        ed.undo().unwrap();
        caret_at(&mut ed, 0, 0);
        ed.insert_paragraph_before(2.0).unwrap();
        assert_eq!(texts(&ed), ["", "", "b"]);
        assert!(ed.can_redo());
        ed
    };
    let redone = |mut ed: Editor| {
        while ed.redo().unwrap() {}
        assert_eq!(texts(&ed), ["", "b1", ""]);
        assert!(!ed.can_redo());
        while ed.undo().unwrap() {}
        assert_eq!(texts(&ed), ["", "b"]);
    };
    redone(start());
    // Also after moving away, taking it back, or deleting it.
    let mut ed = start();
    caret_at(&mut ed, 2, 0);
    redone(ed);
    let mut ed = start();
    ed.undo().unwrap();
    assert_eq!(texts(&ed), ["", "b"]);
    redone(ed);
    let mut ed = start();
    ed.delete_backward(3.0).unwrap();
    redone(ed);
    let mut ed = start();
    ed.delete_forward(3.0).unwrap();
    redone(ed);

    // Writing in it is a change like any other.
    let mut ed = start();
    ed.insert_text("x", 3.0).unwrap();
    assert!(!ed.can_redo());
    ed.undo().unwrap();
    ed.undo().unwrap();
    assert_eq!(texts(&ed), ["", "b"]);
    ed.redo().unwrap();
    ed.redo().unwrap();
    assert_eq!(texts(&ed), ["x", "", "b"]);
    assert!(!ed.can_redo());
}

// Typing and undo groups

#[test]
fn a_typing_burst_is_one_undo_group() {
    let mut ed = Editor::new(Document::new());
    type_keys(&mut ed, "Hello", 0.0);
    assert_eq!(texts(&ed), ["Hello"]);
    assert_eq!(ed.selection(), Selection::caret(pos(&ed, 0, 5)));
    assert!(ed.undo().unwrap());
    assert_eq!(texts(&ed), [""]);
    assert!(!ed.can_undo());
    assert!(ed.redo().unwrap());
    assert_eq!(texts(&ed), ["Hello"]);
    assert_eq!(ed.selection(), Selection::caret(pos(&ed, 0, 5)));
}

#[test]
fn a_pause_starts_a_new_group() {
    let mut ed = Editor::new(Document::new());
    type_keys(&mut ed, "ab", 0.0);
    type_keys(&mut ed, "cd", 100.0 + GROUP_PAUSE_MS + 1.0);
    ed.undo().unwrap();
    assert_eq!(texts(&ed), ["ab"]);
}

#[test]
fn moving_the_caret_starts_a_new_group() {
    let mut ed = Editor::new(Document::new());
    type_keys(&mut ed, "ab", 0.0);
    caret_at(&mut ed, 0, 1);
    type_keys(&mut ed, "X", 300.0);
    assert_eq!(texts(&ed), ["aXb"]);
    ed.undo().unwrap();
    assert_eq!(texts(&ed), ["ab"]);
    assert_eq!(ed.selection(), Selection::caret(pos(&ed, 0, 1)));
}

#[test]
fn setting_the_same_selection_keeps_the_group() {
    // The editor view reports the selection after each keystroke; that must not
    // split a typing burst.
    let mut ed = Editor::new(Document::new());
    for (i, c) in "abc".chars().enumerate() {
        ed.insert_text(&c.to_string(), i as f64 * 100.0).unwrap();
        let sel = ed.selection();
        ed.set_selection(sel).unwrap();
    }
    assert_eq!(undo_all(&mut ed), 1);
}

#[test]
fn typing_and_deleting_are_separate_groups() {
    let mut ed = Editor::new(Document::new());
    type_keys(&mut ed, "abcd", 0.0);
    ed.delete_backward(500.0).unwrap();
    ed.delete_backward(600.0).unwrap();
    type_keys(&mut ed, "XY", 700.0);
    assert_eq!(texts(&ed), ["abXY"]);
    ed.undo().unwrap();
    assert_eq!(texts(&ed), ["ab"]);
    ed.undo().unwrap();
    assert_eq!(texts(&ed), ["abcd"]);
    ed.undo().unwrap();
    assert_eq!(texts(&ed), [""]);
}

#[test]
fn typing_over_a_selection_is_one_undo_group() {
    let mut ed = editor(vec![para("Hello world")]);
    select(&mut ed, (0, 6), (0, 11));
    type_keys(&mut ed, "there", 0.0);
    assert_eq!(texts(&ed), ["Hello there"]);
    ed.undo().unwrap();
    assert_eq!(texts(&ed), ["Hello world"]);
    let sel = Selection::new(pos(&ed, 0, 6), pos(&ed, 0, 11));
    assert_eq!(ed.selection(), sel);
    assert!(!ed.can_undo());
    ed.redo().unwrap();
    assert_eq!(texts(&ed), ["Hello there"]);
}

#[test]
fn typing_over_a_selection_does_not_join_the_typing_before() {
    let mut ed = Editor::new(Document::new());
    type_keys(&mut ed, "ab", 0.0);
    select(&mut ed, (0, 0), (0, 2));
    type_keys(&mut ed, "c", 300.0);
    ed.undo().unwrap();
    assert_eq!(texts(&ed), ["ab"]);
}

#[test]
fn an_input_method_replaces_a_selection_in_one_group() {
    // The selection goes when the composition starts, the text comes when it ends.
    let mut ed = editor(vec![para("one two")]);
    select(&mut ed, (0, 4), (0, 7));
    ed.insert_text("", 0.0).unwrap();
    assert_eq!(texts(&ed), ["one "]);
    // However long it took, and typing on without a pause joins too.
    ed.insert_text("日本", 5000.0).unwrap();
    ed.insert_text("語", 5900.0).unwrap();
    assert_eq!(texts(&ed), ["one 日本語"]);
    assert_eq!(undo_all(&mut ed), 1);
    assert_eq!(texts(&ed), ["one two"]);

    // After the text, a pause ends the group as usual.
    select(&mut ed, (0, 4), (0, 7));
    ed.insert_text("", 10_000.0).unwrap();
    ed.insert_text("日", 15_000.0).unwrap();
    ed.insert_text("本", 17_000.0).unwrap();
    assert_eq!(undo_all(&mut ed), 2);

    // So does moving the caret before any text came.
    select(&mut ed, (0, 4), (0, 7));
    ed.insert_text("", 20_000.0).unwrap();
    caret_at(&mut ed, 0, 0);
    ed.insert_text("x", 20_100.0).unwrap();
    assert_eq!(undo_all(&mut ed), 2);
}

#[test]
fn a_new_edit_clears_redo() {
    let mut ed = Editor::new(Document::new());
    type_keys(&mut ed, "ab", 0.0);
    ed.undo().unwrap();
    type_keys(&mut ed, "c", 5000.0);
    assert!(!ed.can_redo());
}

// Enter, line breaks, paste

#[test]
fn enter_splits_and_carries_the_kind() {
    let mut ed = editor(vec![BlockContent::quote("onetwo").unwrap()]);
    caret_at(&mut ed, 0, 3);
    ed.split_block(0.0).unwrap();
    assert_eq!(
        shape(&ed),
        [
            (BlockKind::BlockQuote, "one".into()),
            (BlockKind::BlockQuote, "two".into())
        ]
    );
    assert_eq!(ed.selection(), Selection::caret(pos(&ed, 1, 0)));
}

#[test]
fn enter_at_the_end_of_a_heading_starts_a_paragraph() {
    let mut ed = editor(vec![
        BlockContent::heading(2, "Title")
            .unwrap()
            .with_align(Align::Center)
            .unwrap(),
    ]);
    caret_at(&mut ed, 0, 5);
    ed.split_block(0.0).unwrap();
    let blocks = ed.document().blocks();
    assert_eq!(blocks[1].kind(), BlockKind::Paragraph);
    assert_eq!(blocks[1].align(), Align::Left);
}

#[test]
fn enter_in_an_empty_quote_paragraph_leaves_the_quote() {
    let mut ed = editor(vec![BlockContent::quote("said").unwrap()]);
    caret_at(&mut ed, 0, 4);
    ed.split_block(0.0).unwrap();
    ed.split_block(100.0).unwrap();
    assert_eq!(
        shape(&ed),
        [
            (BlockKind::BlockQuote, "said".into()),
            (BlockKind::Paragraph, "".into())
        ]
    );
}

#[test]
fn line_break_in_a_paragraph_and_in_a_heading() {
    let mut ed = editor(vec![para("ab"), BlockContent::heading(1, "cd").unwrap()]);
    caret_at(&mut ed, 0, 1);
    ed.insert_line_break(0.0).unwrap();
    assert_eq!(texts(&ed), ["a\nb", "cd"]);
    caret_at(&mut ed, 1, 1);
    ed.insert_line_break(100.0).unwrap();
    assert_eq!(texts(&ed), ["a\nb", "c", "d"]);
}

#[test]
fn paste_makes_paragraphs_and_is_one_group() {
    let mut ed = editor(vec![para("[]")]);
    caret_at(&mut ed, 0, 1);
    ed.paste_text("one\r\ntwo\nthree", 0.0).unwrap();
    assert_eq!(texts(&ed), ["[one", "two", "three]"]);
    assert_eq!(ed.selection(), Selection::caret(pos(&ed, 2, 5)));
    assert_eq!(undo_all(&mut ed), 1);
    assert_eq!(texts(&ed), ["[]"]);
}

#[test]
fn selected_text_is_one_line_per_block() {
    let mut ed = editor(vec![
        para("one"),
        para("two"),
        BlockContent::scene_break(),
        para("three"),
        BlockContent::scene_break(),
    ]);
    assert_eq!(ed.selected_text(), "");
    select(&mut ed, (0, 1), (1, 2));
    assert_eq!(ed.selected_text(), "ne\ntw");
    // Backward selections read the same.
    select(&mut ed, (3, 2), (0, 0));
    assert_eq!(ed.selected_text(), "one\ntwo\n***\nth");
    // Starting or ending on an atomic block includes it, and so does a caret on it.
    select(&mut ed, (2, 0), (4, 0));
    assert_eq!(ed.selected_text(), "***\nthree\n***");
    caret_at(&mut ed, 2, 0);
    assert_eq!(ed.selected_text(), "***");
}

#[test]
fn copied_text_pastes_back_as_the_same_paragraphs() {
    let mut ed = editor(vec![para("one"), para("two"), para("three")]);
    select(&mut ed, (0, 0), (2, 5));
    let copied = ed.selected_text();
    ed.paste_text(&copied, 0.0).unwrap();
    assert_eq!(texts(&ed), ["one", "two", "three"]);
}

// Copying and pasting blocks

fn heading(text: &str) -> BlockContent {
    BlockContent::heading(2, text).unwrap()
}

fn quote(text: &str) -> BlockContent {
    BlockContent::quote(text).unwrap()
}

/// Pastes into one block with the caret at `[` or the selection `[…]`, and shows each
/// block after it as its kind and text, with the caret as `|`.
fn pasted(into: BlockContent, blocks: Vec<BlockContent>) -> Vec<String> {
    let text = into.text().to_owned();
    let from = text.find('[').unwrap();
    let to = text.find(']').map_or(from, |i| i - 1);
    let mut ed = editor(vec![
        BlockContent::new(into.kind(), text.replace(['[', ']'], "")).unwrap(),
    ]);
    let before = shape(&ed);
    select(&mut ed, (0, from), (0, to));
    ed.paste_blocks(blocks, 0.0).unwrap();
    let head = ed.selection().head;
    let shown = ed
        .document()
        .blocks()
        .iter()
        .map(|b| {
            let mut text = b.text().to_owned();
            if b.id() == head.block {
                text.insert(head.offset, '|');
            }
            let kind = match b.kind() {
                BlockKind::Paragraph => "p",
                BlockKind::Heading(_) => "h",
                BlockKind::BlockQuote => "q",
                BlockKind::SceneBreak => "break",
                BlockKind::Raw => "raw",
            };
            format!("{kind} {text}")
        })
        .collect();
    assert_eq!(undo_all(&mut ed), 1);
    assert_eq!(shape(&ed), before);
    shown
}

#[test]
fn one_pasted_block_goes_into_the_text() {
    assert_eq!(pasted(para("a[b"), vec![para("x")]), ["p ax|b"]);
    assert_eq!(pasted(para("a[bc]d"), vec![heading("x")]), ["p ax|d"]);
    assert_eq!(pasted(heading("a[b"), vec![para("x\ny")]), ["h ax y|b"]);
    // An empty block takes its kind, but a paragraph has none to bring.
    assert_eq!(pasted(para("["), vec![heading("x")]), ["h x|"]);
    assert_eq!(pasted(quote("["), vec![para("x")]), ["q x|"]);
    let mut ed = Editor::new(Document::new());
    let centred = para("x").with_align(Align::Center).unwrap();
    ed.paste_blocks(vec![centred], 0.0).unwrap();
    assert_eq!(ed.document().blocks()[0].align(), Align::Center);
}

#[test]
fn several_pasted_blocks_join_the_text_around_them() {
    let two = || vec![para("x"), para("y")];
    assert_eq!(pasted(para("a[b"), two()), ["p ax", "p y|b"]);
    assert_eq!(pasted(para("["), two()), ["p x", "p y|"]);
    assert_eq!(pasted(para("[b"), two()), ["p x", "p y|b"]);
    assert_eq!(pasted(para("a["), two()), ["p ax", "p y|"]);
    assert_eq!(pasted(heading("a[b"), two()), ["h ax", "h y|b"]);
    // A heading or quote stays a block of its own.
    let mixed = || vec![heading("x"), para("y"), quote("z")];
    assert_eq!(
        pasted(para("a[b"), mixed()),
        ["p a", "h x", "p y", "q z|", "p b"]
    );
    assert_eq!(
        pasted(quote("a[b"), mixed()),
        ["q a", "h x", "p y", "q z|b"]
    );
    // An empty last block: what was copied went on to the next paragraph.
    let ended = || vec![para("x"), para("")];
    assert_eq!(pasted(para("a[b"), ended()), ["p ax", "p |b"]);
    assert_eq!(pasted(para("a["), ended()), ["p ax", "p |"]);
}

#[test]
fn pasted_scene_breaks_and_raw_blocks_stand_alone() {
    let brk = BlockContent::scene_break;
    let list = || BlockContent::raw("- a").unwrap();
    assert_eq!(pasted(para("a[b"), vec![brk()]), ["p a", "break ", "p |b"]);
    assert_eq!(pasted(para("a["), vec![list()]), ["p a", "raw - a", "p |"]);
    assert_eq!(pasted(para("[b"), vec![brk()]), ["break ", "p |b"]);
    assert_eq!(pasted(para("["), vec![brk()]), ["break ", "p |"]);
    assert_eq!(
        pasted(para("a[b"), vec![para("x"), brk(), para("y")]),
        ["p ax", "break ", "p y|b"]
    );
}

#[test]
fn the_text_after_a_paste_stays_what_it_was() {
    let mut ed = editor(vec![heading("Title"), para("one two")]);
    select(&mut ed, (0, 2), (1, 3));
    ed.paste_blocks(vec![para("x"), para("y")], 0.0).unwrap();
    assert_eq!(
        shape(&ed),
        [
            (BlockKind::Heading(2), "Tix".into()),
            (BlockKind::Paragraph, "y two".into())
        ]
    );
}

#[test]
fn the_text_after_a_paste_keeps_its_line_breaks() {
    let verse = para("one\ntwo\nthree")
        .with_runs(vec![Run::new(4, 9, Marks::bold())])
        .unwrap();
    let mut ed = editor(vec![heading("Title"), verse.clone()]);
    select(&mut ed, (0, 2), (1, 3));
    ed.paste_blocks(vec![para("x"), para("y")], 0.0).unwrap();
    assert_eq!(texts(&ed), ["Tix", "y\ntwo\nthree"]);
    assert_eq!(
        ed.document().blocks()[1].runs(),
        [Run::new(2, 7, Marks::bold())]
    );
    ed.undo().unwrap();
    assert_eq!(texts(&ed), ["Title", verse.text()]);
    // From the start of the heading, whose block the text after the paste then is.
    select(&mut ed, (0, 0), (1, 3));
    ed.paste_blocks(vec![para("x"), heading("y")], 0.0).unwrap();
    assert_eq!(texts(&ed), ["x", "y", "\ntwo\nthree"]);
}

#[test]
fn pasting_on_a_raw_block_goes_after_it() {
    let mut ed = editor(vec![BlockContent::raw("- a").unwrap(), para("b")]);
    caret_at(&mut ed, 0, 0);
    ed.paste_blocks(vec![heading("x"), para("y")], 0.0).unwrap();
    assert_eq!(texts(&ed), ["- a", "x", "y", "b"]);
    assert_eq!(ed.selection(), Selection::caret(pos(&ed, 2, 1)));
}

#[test]
fn copied_blocks_keep_their_formatting() {
    let bold = para("one two")
        .with_runs(vec![Run::new(4, 7, Marks::bold())])
        .unwrap();
    let title = heading("Title").with_align(Align::Center).unwrap();
    let mut ed = editor(vec![
        title.clone(),
        bold,
        BlockContent::scene_break(),
        quote("q"),
    ]);
    assert!(ed.selected_blocks().is_empty());
    // A part of one block is only text; all of it is the block.
    select(&mut ed, (0, 1), (0, 3));
    assert_eq!(ed.selected_blocks(), [para("it")]);
    select(&mut ed, (0, 5), (0, 0));
    assert_eq!(ed.selected_blocks(), [title]);
    select(&mut ed, (1, 5), (3, 0));
    let wo = para("wo")
        .with_runs(vec![Run::new(0, 2, Marks::bold())])
        .unwrap();
    assert_eq!(
        ed.selected_blocks(),
        [wo, BlockContent::scene_break(), quote("")]
    );
    caret_at(&mut ed, 2, 0);
    assert_eq!(ed.selected_blocks(), [BlockContent::scene_break()]);
}

#[test]
fn typing_on_a_scene_break_adds_a_paragraph_after_it() {
    let mut ed = editor(vec![para("a"), BlockContent::scene_break()]);
    caret_at(&mut ed, 1, 0);
    ed.insert_text("x", 0.0).unwrap();
    assert_eq!(
        shape(&ed),
        [
            (BlockKind::Paragraph, "a".into()),
            (BlockKind::SceneBreak, "".into()),
            (BlockKind::Paragraph, "x".into())
        ]
    );
}

#[test]
fn enter_on_a_scene_break_or_raw_block_adds_one_paragraph() {
    for enter in [Editor::split_block, Editor::insert_line_break] {
        let raw = BlockContent::raw("- list").unwrap();
        let mut ed = editor(vec![raw, BlockContent::scene_break()]);
        caret_at(&mut ed, 0, 0);
        enter(&mut ed, 0.0).unwrap();
        assert_eq!(texts(&ed), ["- list", "", ""]);
        assert_eq!(ed.document().blocks()[1].kind(), BlockKind::Paragraph);
        assert_eq!(ed.selection(), Selection::caret(pos(&ed, 1, 0)));
        // Over both of them, it takes their place.
        ed.undo().unwrap();
        select(&mut ed, (0, 0), (1, 0));
        enter(&mut ed, 0.0).unwrap();
        assert_eq!(shape(&ed), [(BlockKind::Paragraph, "".into())]);
    }
}

// Deleting

#[test]
fn deleting_a_raw_block_keeps_the_caret_next_to_it() {
    let raw = |text: &str| BlockContent::raw(text).unwrap();
    let blocks = || vec![para("one"), raw("- a"), raw("- b"), raw("- c")];
    let after = |at: usize, delete: fn(&mut Editor, f64) -> Result<(), lexi_core::ModelError>| {
        let mut ed = editor(blocks());
        caret_at(&mut ed, at, 0);
        delete(&mut ed, 0.0).unwrap();
        let caret = ed.selection().head;
        (ed.document().index_of(caret.block).unwrap(), caret.offset)
    };
    // On the block that comes in its place, or the last one.
    assert_eq!(after(1, Editor::delete_forward), (1, 0));
    assert_eq!(after(2, Editor::delete_forward), (2, 0));
    assert_eq!(after(3, Editor::delete_forward), (2, 0));
    // Backspace prefers the text before it.
    assert_eq!(after(1, Editor::delete_backward), (0, 3));
    assert_eq!(after(2, Editor::delete_backward), (2, 0));
}

#[test]
fn backspace_deletes_whole_characters() {
    let mut ed = editor(vec![para("aé🙂")]);
    caret_at(&mut ed, 0, "aé🙂".len());
    ed.delete_backward(0.0).unwrap();
    assert_eq!(texts(&ed), ["aé"]);
    ed.delete_backward(100.0).unwrap();
    assert_eq!(texts(&ed), ["a"]);
}

#[test]
fn backspace_at_a_block_start_joins_with_the_one_before() {
    let mut ed = editor(vec![para("one"), para("two")]);
    caret_at(&mut ed, 1, 0);
    ed.delete_backward(0.0).unwrap();
    assert_eq!(texts(&ed), ["onetwo"]);
    assert_eq!(ed.selection(), Selection::caret(pos(&ed, 0, 3)));
}

#[test]
fn backspace_at_the_start_of_a_heading_or_quote_makes_it_a_paragraph_first() {
    for block in [
        BlockContent::heading(2, "two").unwrap(),
        BlockContent::quote("two").unwrap(),
    ] {
        let block = block.with_align(Align::Center).unwrap();
        let mut ed = editor(vec![para("one"), block]);
        caret_at(&mut ed, 1, 0);
        ed.delete_backward(0.0).unwrap();
        assert_eq!(shape(&ed)[1], (BlockKind::Paragraph, "two".into()));
        assert_eq!(ed.document().blocks()[1].align(), Align::Center);
        assert_eq!(ed.selection(), Selection::caret(pos(&ed, 1, 0)));
        ed.delete_backward(100.0).unwrap();
        assert_eq!(texts(&ed), ["onetwo"]);
    }
    // Also in the first block, where there is nothing to join.
    let mut ed = editor(vec![BlockContent::heading(1, "Title").unwrap()]);
    ed.delete_backward(0.0).unwrap();
    assert_eq!(shape(&ed), [(BlockKind::Paragraph, "Title".into())]);
}

#[test]
fn backspace_after_a_scene_break_removes_it() {
    let mut ed = editor(vec![para("one"), BlockContent::scene_break(), para("two")]);
    caret_at(&mut ed, 2, 0);
    ed.delete_backward(0.0).unwrap();
    assert_eq!(texts(&ed), ["one", "two"]);
    assert_eq!(ed.selection(), Selection::caret(pos(&ed, 1, 0)));
}

#[test]
fn backspace_on_a_scene_break_goes_to_the_text_before() {
    let mut ed = editor(vec![para("one"), BlockContent::scene_break(), para("two")]);
    caret_at(&mut ed, 1, 0);
    ed.delete_backward(0.0).unwrap();
    assert_eq!(texts(&ed), ["one", "two"]);
    assert_eq!(ed.selection(), Selection::caret(pos(&ed, 0, 3)));
}

#[test]
fn delete_at_a_block_end_joins_the_next() {
    let mut ed = editor(vec![para("one"), para("two")]);
    caret_at(&mut ed, 0, 3);
    ed.delete_forward(0.0).unwrap();
    assert_eq!(texts(&ed), ["onetwo"]);
    assert_eq!(ed.selection(), Selection::caret(pos(&ed, 0, 3)));
}

#[test]
fn joining_into_a_heading_turns_line_breaks_into_spaces() {
    let mut ed = editor(vec![
        BlockContent::heading(1, "Title").unwrap(),
        para("a\nb"),
    ]);
    caret_at(&mut ed, 1, 0);
    ed.delete_backward(0.0).unwrap();
    assert_eq!(shape(&ed), [(BlockKind::Heading(1), "Titlea b".into())]);
}

#[test]
fn deleting_a_selection_over_blocks() {
    let mut ed = editor(vec![
        para("keep this"),
        BlockContent::scene_break(),
        BlockContent::raw("- list").unwrap(),
        para("drop that tail"),
    ]);
    select(&mut ed, (3, 10), (0, 5));
    ed.delete_selection(0.0).unwrap();
    assert_eq!(texts(&ed), ["keep tail"]);
    assert_eq!(ed.selection(), Selection::caret(pos(&ed, 0, 5)));
    ed.undo().unwrap();
    assert_eq!(ed.document().len(), 4);
}

#[test]
fn deleting_everything_leaves_one_empty_paragraph() {
    let mut ed = editor(vec![BlockContent::scene_break(), para("ab")]);
    select(&mut ed, (0, 0), (1, 2));
    ed.delete_selection(0.0).unwrap();
    assert_eq!(shape(&ed), [(BlockKind::Paragraph, "".into())]);
}

#[test]
fn the_only_position_in_an_atomic_block_is_its_start() {
    let mut ed = editor(vec![para("a"), BlockContent::raw("abc<div>").unwrap()]);
    let raw = pos(&ed, 1, 0).block;
    assert_eq!(
        ed.set_selection(Selection::caret(Position::new(raw, 5))),
        Err(lexi_core::ModelError::InsideAtomicBlock(raw))
    );
    assert_eq!(ed.document().end(), Position::new(raw, 0));
}

#[test]
fn a_selection_ending_at_an_atomic_block_includes_it() {
    let blocks = || {
        let raw = BlockContent::raw("<div>").unwrap();
        vec![para("one"), raw, BlockContent::scene_break(), para("two")]
    };
    let mut ed = editor(blocks());
    select(&mut ed, (0, 1), (1, 0));
    ed.delete_selection(0.0).unwrap();
    assert_eq!(texts(&ed), ["o", "", "two"]);
    assert_eq!(ed.selection(), Selection::caret(pos(&ed, 0, 1)));
    ed.undo().unwrap();
    assert_eq!(texts(&ed), ["one", "<div>", "", "two"]);

    // From one to another, in either direction.
    for (from, to) in [((1, 0), (2, 0)), ((2, 0), (1, 0))] {
        let mut ed = editor(blocks());
        select(&mut ed, from, to);
        ed.delete_selection(0.0).unwrap();
        assert_eq!(texts(&ed), ["one", "two"]);
        // Text takes their place.
        ed.undo().unwrap();
        ed.insert_text("X", 0.0).unwrap();
        assert_eq!(texts(&ed), ["one", "X", "two"]);
        assert_eq!(undo_all(&mut ed), 1);
        assert_eq!(texts(&ed), ["one", "<div>", "", "two"]);
    }
}

#[test]
fn everything_can_be_selected_when_the_text_ends_in_a_raw_block() {
    let raw = || BlockContent::raw("- list").unwrap();
    for blocks in [vec![para("a"), raw()], vec![raw(), raw()]] {
        let mut ed = editor(blocks);
        let all = Selection::new(ed.document().start(), ed.document().end());
        ed.set_selection(all).unwrap();
        assert!(ed.selected_text().ends_with("\n- list"));
        ed.delete_selection(0.0).unwrap();
        assert_eq!(shape(&ed), [(BlockKind::Paragraph, "".into())]);
    }
}

#[test]
fn typing_replaces_the_selection() {
    let mut ed = editor(vec![para("one two"), para("three")]);
    select(&mut ed, (0, 4), (1, 2));
    ed.insert_text("X", 0.0).unwrap();
    assert_eq!(texts(&ed), ["one Xree"]);
}

// Scene breaks

#[test]
fn a_scene_break_splits_a_paragraph() {
    let mut ed = editor(vec![para("onetwo")]);
    caret_at(&mut ed, 0, 3);
    ed.insert_scene_break(0.0).unwrap();
    assert_eq!(
        shape(&ed),
        [
            (BlockKind::Paragraph, "one".into()),
            (BlockKind::SceneBreak, "".into()),
            (BlockKind::Paragraph, "two".into())
        ]
    );
    assert_eq!(ed.selection(), Selection::caret(pos(&ed, 2, 0)));
    assert_eq!(undo_all(&mut ed), 1);
    assert_eq!(texts(&ed), ["onetwo"]);
}

#[test]
fn a_scene_break_at_the_ends_of_a_paragraph() {
    let kinds = |ed: &Editor| shape(ed).into_iter().map(|(k, _)| k).collect::<Vec<_>>();
    // At the end: writing goes on in a new paragraph.
    let mut ed = editor(vec![para("one"), para("two")]);
    caret_at(&mut ed, 0, 3);
    ed.insert_scene_break(0.0).unwrap();
    assert_eq!(texts(&ed), ["one", "", "", "two"]);
    assert_eq!(kinds(&ed)[1], BlockKind::SceneBreak);
    assert_eq!(ed.selection(), Selection::caret(pos(&ed, 2, 0)));
    // At the start: no empty paragraph before the break.
    let mut ed = editor(vec![para("one"), para("two")]);
    caret_at(&mut ed, 1, 0);
    ed.insert_scene_break(0.0).unwrap();
    assert_eq!(texts(&ed), ["one", "", "two"]);
    assert_eq!(kinds(&ed)[1], BlockKind::SceneBreak);
    assert_eq!(ed.selection(), Selection::caret(pos(&ed, 2, 0)));
}

#[test]
fn a_scene_break_after_other_blocks_leads_to_a_paragraph() {
    let after = |block: BlockContent| {
        let mut ed = editor(vec![block]);
        let end = ed.document().end();
        ed.set_selection(Selection::caret(end)).unwrap();
        ed.insert_scene_break(0.0).unwrap();
        let caret = ed.selection().head;
        assert_eq!(caret, pos(&ed, ed.document().len() - 1, 0));
        shape(&ed).into_iter().map(|(k, _)| k).collect::<Vec<_>>()
    };
    let (scene, para) = (BlockKind::SceneBreak, BlockKind::Paragraph);
    let title = BlockContent::heading(1, "Title").unwrap();
    assert_eq!(after(title), [BlockKind::Heading(1), scene, para]);
    assert_eq!(after(BlockContent::quote("").unwrap()), [scene, para]);
    let raw = BlockContent::raw("- list").unwrap();
    assert_eq!(after(raw), [BlockKind::Raw, scene, para]);
}

#[test]
fn a_scene_break_at_the_end_of_a_heading_or_quote_leads_to_a_paragraph() {
    for block in [
        BlockContent::heading(1, "two").unwrap(),
        BlockContent::quote("two").unwrap(),
    ] {
        let kind = block.kind();
        let mut ed = editor(vec![block]);
        caret_at(&mut ed, 0, 3);
        ed.insert_scene_break(0.0).unwrap();
        assert_eq!(
            shape(&ed),
            [
                (kind, "two".into()),
                (BlockKind::SceneBreak, "".into()),
                (BlockKind::Paragraph, "".into())
            ]
        );
        assert_eq!(ed.selection(), Selection::caret(pos(&ed, 2, 0)));
    }
}

#[test]
fn a_scene_break_replaces_the_selection() {
    let mut ed = editor(vec![para("one two"), para("three")]);
    select(&mut ed, (0, 3), (1, 2));
    ed.insert_scene_break(0.0).unwrap();
    assert_eq!(texts(&ed), ["one", "", "ree"]);
    assert_eq!(undo_all(&mut ed), 1);
    assert_eq!(texts(&ed), ["one two", "three"]);
}

// The state of the selection

#[test]
fn the_state_at_a_caret_is_what_typing_gets() {
    let mut ed = editor(vec![
        para("ab")
            .with_runs(vec![Run::new(0, 1, Marks::bold())])
            .unwrap(),
        BlockContent::scene_break(),
    ]);
    caret_at(&mut ed, 0, 1);
    let state = ed.selection_state();
    assert_eq!(state.bold, Coverage::All);
    assert_eq!(state.italic, Coverage::None);
    assert_eq!(state.kinds, [BlockKind::Paragraph]);
    assert_eq!(state.aligns, [Align::Left]);
    ed.toggle_mark(MarkKind::Bold, 0.0).unwrap();
    ed.toggle_mark(MarkKind::Italic, 0.0).unwrap();
    assert_eq!(ed.selection_state().bold, Coverage::None);
    assert_eq!(ed.selection_state().italic, Coverage::All);
    // A scene break has no text to format.
    caret_at(&mut ed, 1, 0);
    assert_eq!(ed.selection_state(), SelectionState::default());
}

#[test]
fn the_state_of_a_selection_over_blocks() {
    let bold_italic = Marks {
        italic: true,
        ..Marks::bold()
    };
    let mut ed = editor(vec![
        BlockContent::heading(1, "xab")
            .unwrap()
            .with_runs(vec![Run::new(1, 3, Marks::bold())])
            .unwrap(),
        BlockContent::scene_break(),
        para(""),
        para("cdy")
            .with_align(Align::Center)
            .unwrap()
            .with_runs(vec![Run::new(0, 2, bold_italic)])
            .unwrap(),
    ]);
    // Backwards; empty blocks and scene breaks do not count against a mark.
    select(&mut ed, (3, 2), (0, 1));
    let state = ed.selection_state();
    assert_eq!(state.bold, Coverage::All);
    assert_eq!(state.italic, Coverage::Some);
    assert_eq!(state.underline, Coverage::None);
    assert_eq!(state.kinds, [BlockKind::Heading(1), BlockKind::Paragraph]);
    assert_eq!(state.aligns, [Align::Left, Align::Center]);
    select(&mut ed, (0, 0), (3, 2));
    assert_eq!(ed.selection_state().bold, Coverage::Some);
}

// Marks

#[test]
fn toggling_a_mark_over_a_selection() {
    let mut ed = editor(vec![para("plain bold")]);
    select(&mut ed, (0, 6), (0, 10));
    ed.toggle_mark(MarkKind::Bold, 0.0).unwrap();
    let runs = ed.document().blocks()[0].runs().to_vec();
    assert_eq!(runs, [Run::new(6, 10, Marks::bold())]);
    // Partly bold: the next toggle makes all of it bold.
    select(&mut ed, (0, 0), (0, 10));
    ed.toggle_mark(MarkKind::Bold, 100.0).unwrap();
    assert_eq!(
        ed.document().blocks()[0].runs(),
        [Run::new(0, 10, Marks::bold())]
    );
    // All bold: the next toggle removes it.
    ed.toggle_mark(MarkKind::Bold, 200.0).unwrap();
    assert!(ed.document().blocks()[0].runs().is_empty());
}

#[test]
fn a_mark_at_the_caret_applies_to_the_next_typing() {
    let mut ed = editor(vec![para("ab")]);
    caret_at(&mut ed, 0, 1);
    ed.toggle_mark(MarkKind::Italic, 0.0).unwrap();
    assert!(ed.typing_marks().italic);
    type_keys(&mut ed, "XY", 100.0);
    assert_eq!(
        ed.document().blocks()[0].runs(),
        [Run::new(1, 3, Marks::italic())]
    );
    // Moving away forgets a mark chosen at the caret.
    ed.toggle_mark(MarkKind::Bold, 300.0).unwrap();
    caret_at(&mut ed, 0, 0);
    assert!(!ed.typing_marks().bold);
}

#[test]
fn a_command_that_changes_nothing_keeps_the_mark_at_the_caret() {
    let mut ed = editor(vec![para("ab")]);
    ed.toggle_mark(MarkKind::Bold, 0.0).unwrap();
    // Backspace at the very start does nothing; neither does empty input.
    ed.delete_backward(100.0).unwrap();
    ed.insert_text("", 200.0).unwrap();
    assert!(ed.typing_marks().bold);
    ed.insert_text("x", 300.0).unwrap();
    assert_eq!(
        ed.document().blocks()[0].runs(),
        [Run::new(0, 1, Marks::bold())]
    );
}

#[test]
fn typing_marks_are_read_where_typed_text_goes() {
    // "ab" plain, then "CD" bold. A forward selection from after "a" to after "C"
    // is replaced by text at its start, after "a", which is plain.
    let mut ed = editor(vec![
        para("abCD")
            .with_runs(vec![Run::new(2, 4, Marks::bold())])
            .unwrap(),
    ]);
    select(&mut ed, (0, 1), (0, 3));
    assert!(!ed.typing_marks().bold);
    ed.insert_text("x", 0.0).unwrap();
    assert_eq!(ed.document().blocks()[0].marks_at(1), Marks::none());
    // Backwards, the same selection reads the same place.
    select(&mut ed, (0, 2), (0, 1));
    assert!(!ed.typing_marks().bold);
}

#[test]
fn text_typed_over_a_selection_takes_the_marks_of_the_first_replaced_character() {
    let linked_bold = Marks {
        link: Some("Mira".into()),
        ..Marks::bold()
    };
    // "one " plain, "two" bold and linked, " three" plain.
    let start = || {
        let runs = vec![Run::new(4, 7, linked_bold.clone())];
        editor(vec![para("one two three").with_runs(runs).unwrap()])
    };
    let bold = |ed: &Editor| ed.document().blocks()[0].runs().to_vec();

    let mut ed = start();
    select(&mut ed, (0, 4), (0, 13));
    assert_eq!(ed.typing_marks(), Marks::bold());
    ed.insert_text("x", 0.0).unwrap();
    ed.insert_text("y", 100.0).unwrap();
    assert_eq!(texts(&ed), ["one xy"]);
    assert_eq!(bold(&ed), [Run::new(4, 6, Marks::bold())]);

    // An input method deletes first, and its text comes later.
    let mut ed = start();
    select(&mut ed, (0, 7), (0, 4));
    ed.insert_text("", 0.0).unwrap();
    ed.insert_text("xy", 5000.0).unwrap();
    assert_eq!(bold(&ed), [Run::new(4, 6, Marks::bold())]);

    // A selection that starts in plain text gives plain text.
    let mut ed = start();
    select(&mut ed, (0, 0), (0, 7));
    ed.insert_text("x", 0.0).unwrap();
    assert_eq!(bold(&ed), []);

    // A selection that starts at the end of a block replaces text of the next one.
    let mut ed = editor(vec![
        para("a"),
        para("b")
            .with_runs(vec![Run::new(0, 1, Marks::bold())])
            .unwrap(),
    ]);
    select(&mut ed, (0, 1), (1, 1));
    ed.insert_text("x", 0.0).unwrap();
    assert_eq!(texts(&ed), ["ax"]);
    assert_eq!(bold(&ed), [Run::new(1, 2, Marks::bold())]);
}

#[test]
fn typing_over_a_selection_without_text_continues_the_text_it_joins() {
    for first in [BlockContent::scene_break(), para("")] {
        let bold = para("b").with_runs(vec![Run::new(0, 1, Marks::bold())]);
        let mut ed = editor(vec![first, bold.unwrap()]);
        select(&mut ed, (0, 0), (1, 0));
        ed.insert_text("x", 0.0).unwrap();
        assert_eq!(texts(&ed), ["xb"]);
        let runs = ed.document().blocks()[0].runs();
        assert_eq!(runs, [Run::new(0, 2, Marks::bold())]);
    }
}

#[test]
fn a_selection_that_ends_at_the_start_of_a_block_leaves_it_alone() {
    // What a triple click on the first paragraph selects.
    let mut ed = editor(vec![para("title"), para("text")]);
    select(&mut ed, (0, 0), (1, 0));
    assert_eq!(ed.selection_state().kinds, [BlockKind::Paragraph]);
    ed.set_block_kind(BlockKind::Heading(1), 0.0).unwrap();
    ed.set_align(Align::Center, 0.0).unwrap();
    let blocks = ed.document().blocks();
    assert_eq!(blocks[0].kind(), BlockKind::Heading(1));
    assert_eq!(blocks[0].align(), Align::Center);
    assert_eq!(blocks[1].kind(), BlockKind::Paragraph);
    assert_eq!(blocks[1].align(), Align::Left);
    let state = ed.selection_state();
    assert_eq!(state.kinds, [BlockKind::Heading(1)]);
    assert_eq!(state.aligns, [Align::Center]);
    // A caret at the start of a block is in it.
    caret_at(&mut ed, 1, 0);
    assert_eq!(ed.selection_state().kinds, [BlockKind::Paragraph]);
}

#[test]
fn typing_continues_the_formatting_before_the_caret_but_not_links() {
    let linked = Marks {
        link: Some("Mira".into()),
        ..Marks::bold()
    };
    let mut ed = editor(vec![
        para("Mira")
            .with_runs(vec![Run::new(0, 4, linked)])
            .unwrap(),
    ]);
    caret_at(&mut ed, 0, 4);
    ed.insert_text("s", 0.0).unwrap();
    assert_eq!(ed.document().blocks()[0].marks_at(4), Marks::bold());
}

fn to_file(target: &str) -> Marks {
    Marks {
        link: Some(target.into()),
        ..Marks::none()
    }
}

#[test]
fn typing_inside_a_link_belongs_to_it() {
    let link = to_file("Mira");
    let runs = vec![Run::new(1, 5, link.clone())];
    let mut ed = editor(vec![para("aMira").with_runs(runs).unwrap()]);
    for (at, text) in [(1, "x"), (4, "y"), (7, "z")] {
        caret_at(&mut ed, 0, at);
        ed.insert_text(text, 0.0).unwrap();
    }
    assert_eq!(texts(&ed), ["axMiyraz"]);
    assert_eq!(
        ed.document().blocks()[0].runs(),
        [Run::new(2, 7, link.clone())]
    );
    // Also over a part of it, but not over all of it.
    select(&mut ed, (0, 3), (0, 6));
    ed.insert_text("o", 0.0).unwrap();
    assert_eq!(ed.document().blocks()[0].runs(), [Run::new(2, 5, link)]);
    select(&mut ed, (0, 2), (0, 5));
    ed.insert_text("o", 0.0).unwrap();
    assert_eq!(texts(&ed), ["axoz"]);
    assert!(ed.document().blocks()[0].runs().is_empty());
}

#[test]
fn links_are_put_in_and_taken_out() {
    let bold = Marks::bold();
    let runs = vec![Run::new(4, 12, bold.clone())];
    let mut ed = editor(vec![
        para("see [[mi now").with_runs(runs).unwrap(),
        para("two"),
    ]);
    caret_at(&mut ed, 0, 8);
    let over = Selection::new(pos(&ed, 0, 4), pos(&ed, 0, 8));
    ed.insert_link(over, &to_file("Mira Vell"), "Mira\nVell", 0.0)
        .unwrap();
    assert_eq!(texts(&ed), ["see Mira Vell now", "two"]);
    assert_eq!(ed.selection(), Selection::caret(pos(&ed, 0, 13)));
    let linked = bold.clone().with_link_of(&to_file("Mira Vell"));
    let link = LinkAt {
        block: ed.document().blocks()[0].id(),
        start: 4,
        end: 13,
        to: to_file("Mira Vell"),
    };
    assert_eq!(
        ed.document().blocks()[0].runs(),
        [Run::new(4, 13, linked), Run::new(13, 17, bold)]
    );
    for at in [4, 9, 13] {
        assert_eq!(ed.link_at(pos(&ed, 0, at)), Some(link.clone()));
    }
    assert_eq!(ed.link_at(pos(&ed, 0, 3)), None);
    ed.undo().unwrap();
    assert_eq!(texts(&ed)[0], "see [[mi now");
    assert_eq!(ed.selection(), Selection::caret(pos(&ed, 0, 8)));
    ed.redo().unwrap();

    // Over the end of the link and into the next paragraph.
    select(&mut ed, (0, 9), (1, 1));
    ed.link_selection(&to_file("Tomas"), 0.0).unwrap();
    let targets = |ed: &Editor| -> Vec<(usize, usize, Option<String>)> {
        let links = ed.links_at_selection().into_iter();
        links.map(|l| (l.start, l.end, l.to.link)).collect()
    };
    let tomas = Some("Tomas".to_owned());
    assert_eq!(targets(&ed), [(9, 17, tomas.clone()), (0, 1, tomas)]);
    select(&mut ed, (0, 8), (0, 10));
    assert_eq!(targets(&ed).len(), 2);
    ed.remove_links(0.0).unwrap();
    assert_eq!(targets(&ed), []);
    assert_eq!(
        ed.document().blocks()[0].runs(),
        [Run::new(4, 17, Marks::bold())]
    );
    caret_at(&mut ed, 1, 1);
    ed.remove_links(0.0).unwrap();
    assert!(ed.document().blocks()[1].runs().is_empty());
    // With nothing to do there is nothing to undo.
    let undone = |ed: &mut Editor| std::iter::from_fn(|| ed.undo().unwrap().then_some(())).count();
    ed.remove_links(0.0).unwrap();
    assert_eq!(undone(&mut ed), 4);
}

// Block kind, alignment and settings

fn formats(ed: &Editor) -> Vec<String> {
    ed.document()
        .blocks()
        .iter()
        .map(|b| b.format().to_string())
        .collect()
}

fn formatted(content: BlockContent, format: &str) -> BlockContent {
    content.with_format(Format::parse(format).unwrap()).unwrap()
}

#[test]
fn settings_go_to_paragraphs_and_quotes_and_with_enter() {
    let blocks = vec![
        heading("H"),
        para("one"),
        BlockContent::scene_break(),
        BlockContent::quote("two").unwrap(),
        para("three"),
    ];
    let mut ed = Editor::new(Document::from_contents(blocks).unwrap());
    let id = |ed: &Editor, i: usize| ed.document().blocks()[i].id();
    let all = Selection::new(Position::new(id(&ed, 0), 0), Position::new(id(&ed, 4), 5));
    ed.set_selection(all).unwrap();
    let flush: Vec<bool> = ed
        .selection_state()
        .settings
        .iter()
        .map(|p| p.starts_flush)
        .collect();
    assert_eq!(flush, [true, false]);
    let indent = |f: &mut Format| {
        assert!(f.set(ParagraphSetting::LeftIndent, "1in"));
        assert!(f.set(ParagraphSetting::Font, "Courier New"));
    };
    ed.change_settings(indent, 0.0).unwrap();
    let set = "font: Courier New; left-indent: 1in";
    assert_eq!(formats(&ed), ["", set, "", set, set]);

    // Enter in the middle and at the end carries them on.
    ed.set_selection(Selection::caret(Position::new(id(&ed, 1), 1)))
        .unwrap();
    ed.split_block(0.0).unwrap();
    assert_eq!(formats(&ed), ["", set, set, "", set, set]);
    ed.undo().unwrap();

    // A heading has none, and undo brings them back in one step.
    ed.set_selection(all).unwrap();
    ed.set_block_kind(BlockKind::Heading(2), 0.0).unwrap();
    assert_eq!(formats(&ed), [""; 5]);
    assert!(ed.selection_state().settings.is_empty());
    ed.undo().unwrap();
    assert_eq!(formats(&ed), ["", set, "", set, set]);
    ed.undo().unwrap();
    assert_eq!(formats(&ed), [""; 5]);
}

#[test]
fn pasted_paragraphs_bring_their_settings() {
    let letter = formatted(para("Dear"), "right; indent: 1in");
    // Into an empty paragraph.
    let mut ed = Editor::new(Document::new());
    ed.paste_blocks(vec![letter.clone()], 0.0).unwrap();
    assert_eq!(formats(&ed), ["right; indent: 1in"]);
    // An empty heading stays one, and has only the alignment.
    let mut ed = Editor::new(Document::from_contents(vec![heading("")]).unwrap());
    ed.paste_blocks(vec![letter.clone()], 0.0).unwrap();
    assert_eq!(formats(&ed), ["right"]);
    // Into text, it takes on what is there; copied whole it goes along.
    let mut ed = Editor::new(Document::from_contents(vec![para("a")]).unwrap());
    ed.paste_blocks(vec![letter.clone()], 0.0).unwrap();
    assert_eq!(formats(&ed), [""]);
    let ed = &mut Editor::new(Document::from_contents(vec![letter.clone()]).unwrap());
    let id = ed.document().blocks()[0].id();
    let select = |to| Selection::new(Position::new(id, 0), Position::new(id, to));
    ed.set_selection(select(4)).unwrap();
    assert_eq!(ed.selected_blocks(), [letter]);
    ed.set_selection(select(3)).unwrap();
    assert_eq!(ed.selected_blocks(), [para("Dea")]);
}

#[test]
fn block_kind_and_alignment_over_a_selection() {
    let mut ed = editor(vec![para("a\nb"), BlockContent::scene_break(), para("c")]);
    select(&mut ed, (0, 0), (2, 1));
    ed.set_block_kind(BlockKind::Heading(2), 0.0).unwrap();
    ed.set_align(Align::Center, 100.0).unwrap();
    let blocks = ed.document().blocks();
    assert_eq!(blocks[0].kind(), BlockKind::Heading(2));
    assert_eq!(blocks[0].text(), "a b");
    assert_eq!(blocks[0].align(), Align::Center);
    assert_eq!(blocks[1].kind(), BlockKind::SceneBreak);
    assert_eq!(blocks[2].align(), Align::Center);
    assert_eq!(undo_all(&mut ed), 2);
    assert_eq!(texts(&ed), ["a\nb", "", "c"]);
}

// Changes for the view

#[test]
fn changes_name_the_blocks_to_redraw() {
    let mut ed = editor(vec![para("one"), para("two")]);
    let (a, b) = (pos(&ed, 0, 0).block, pos(&ed, 1, 0).block);
    caret_at(&mut ed, 0, 3);
    ed.insert_text("!", 0.0).unwrap();
    let changes = ed.take_changes();
    assert_eq!(changes.updated, [a]);
    assert!(!changes.structure);

    ed.delete_forward(100.0).unwrap();
    let changes = ed.take_changes();
    assert_eq!(changes.updated, [a]);
    assert_eq!(changes.removed, [b]);
    assert!(changes.structure);

    ed.undo().unwrap();
    let changes = ed.take_changes();
    assert_eq!(changes.updated, [a, b]);
    assert!(changes.removed.is_empty());
    assert_eq!(ed.take_changes(), Default::default());
}

// Property test: random command sequences

#[derive(Clone, Debug)]
enum Cmd {
    Select(u16, u16, u16, u16),
    Type(String),
    TypeAided(String),
    ParagraphBefore,
    ReplaceAll(String, String),
    Paste(String),
    PasteBlocks(Vec<BlockContent>),
    Enter,
    LineBreak,
    SceneBreak,
    Backspace,
    Delete,
    DeleteSelection,
    Mark(u8),
    Kind(u8),
    Align(u8),
    Setting(u8, Option<u8>),
    Style(u8),
    Undo,
    Redo,
}

fn cmd() -> impl Strategy<Value = Cmd> {
    let text = "[ab é🙂]{1,4}";
    prop_oneof![
        3 => (any::<u16>(), any::<u16>(), any::<u16>(), any::<u16>())
            .prop_map(|(a, b, c, d)| Cmd::Select(a, b, c, d)),
        6 => text.prop_map(Cmd::Type),
        3 => "[a \"'.-]{1,3}".prop_map(Cmd::TypeAided),
        1 => Just(Cmd::ParagraphBefore),
        2 => ("[ab \"é]{1,2}", "[ab '\n🙂]{0,2}").prop_map(|(a, b)| Cmd::ReplaceAll(a, b)),
        1 => "[ab\n\r]{0,6}".prop_map(Cmd::Paste),
        2 => prop::collection::vec(any_content(), 0..4).prop_map(Cmd::PasteBlocks),
        2 => Just(Cmd::Enter),
        1 => Just(Cmd::LineBreak),
        1 => Just(Cmd::SceneBreak),
        3 => Just(Cmd::Backspace),
        2 => Just(Cmd::Delete),
        1 => Just(Cmd::DeleteSelection),
        1 => any::<u8>().prop_map(Cmd::Mark),
        1 => any::<u8>().prop_map(Cmd::Kind),
        1 => any::<u8>().prop_map(Cmd::Align),
        2 => any::<(u8, Option<u8>)>().prop_map(|(s, v)| Cmd::Setting(s, v)),
        1 => any::<u8>().prop_map(Cmd::Style),
        1 => Just(Cmd::Undo),
        1 => Just(Cmd::Redo),
    ]
}

fn any_content() -> impl Strategy<Value = BlockContent> {
    (0u8..6, "[ab é]{0,4}").prop_map(|(kind, text)| match kind {
        0 => BlockContent::scene_break(),
        1 => BlockContent::raw("- item").unwrap(),
        2 => BlockContent::heading(2, text).unwrap(),
        3 => BlockContent::quote(format!("{text}\nq")).unwrap(),
        4 => BlockContent::paragraph(text)
            .unwrap()
            .with_format(Format::parse("center; font: Arial; left-indent: 1in").unwrap())
            .unwrap(),
        _ => {
            let run = Run::new(0, text.len(), Marks::italic());
            BlockContent::paragraph(text)
                .unwrap()
                .with_runs(vec![run])
                .unwrap()
        }
    })
}

fn any_position(doc: &Document, block: u16, offset: u16) -> Position {
    let b = &doc.blocks()[block as usize % doc.len()];
    if !b.kind().is_text() {
        // Scene breaks and raw blocks are atomic: offset 0 is their only position.
        return Position::new(b.id(), 0);
    }
    let offsets: Vec<usize> = b
        .text()
        .char_indices()
        .map(|(i, _)| i)
        .chain([b.text().len()])
        .collect();
    Position::new(b.id(), offsets[offset as usize % offsets.len()])
}

fn run(ed: &mut Editor, cmd: &Cmd, now: f64) {
    let result = match cmd {
        Cmd::Select(a, b, c, d) => {
            let doc = ed.document();
            let sel = Selection::new(any_position(doc, *a, *b), any_position(doc, *c, *d));
            ed.set_selection(sel)
        }
        Cmd::Type(t) => ed.insert_text(t, now),
        Cmd::TypeAided(t) => ed.type_text(t, now),
        Cmd::ReplaceAll(text, with) => {
            let matches = find(ed, text);
            ed.replace_matches(&matches, with, true, now).map(|_| ())
        }
        Cmd::ParagraphBefore => ed.insert_paragraph_before(now),
        Cmd::Paste(t) => ed.paste_text(t, now),
        Cmd::PasteBlocks(blocks) => ed.paste_blocks(blocks.clone(), now),
        Cmd::Enter => ed.split_block(now),
        Cmd::LineBreak => ed.insert_line_break(now),
        Cmd::SceneBreak => ed.insert_scene_break(now),
        Cmd::Style(n) => {
            let mut style = ed.document().style().clone();
            assert!(style.set(Setting::Size, &format!("{}pt", 6 + n % 60)));
            ed.set_style(style, now)
        }
        Cmd::Backspace => ed.delete_backward(now),
        Cmd::Delete => ed.delete_forward(now),
        Cmd::DeleteSelection => ed.delete_selection(now),
        Cmd::Mark(m) => {
            let kinds = [
                MarkKind::Bold,
                MarkKind::Italic,
                MarkKind::Underline,
                MarkKind::Strikethrough,
            ];
            ed.toggle_mark(kinds[*m as usize % 4], now)
        }
        Cmd::Kind(k) => {
            let kinds = [
                BlockKind::Paragraph,
                BlockKind::BlockQuote,
                BlockKind::Heading(1),
                BlockKind::Heading(3),
            ];
            ed.set_block_kind(kinds[*k as usize % 4], now)
        }
        Cmd::Align(a) => {
            let aligns = [Align::Left, Align::Center, Align::Right, Align::Justify];
            ed.set_align(aligns[*a as usize % 4], now)
        }
        Cmd::Setting(setting, value) => {
            let setting = ParagraphSetting::ALL[*setting as usize % 7];
            ed.change_settings(
                |format| match value {
                    // A name, a size in points, and for the others a number that each can be.
                    Some(n) => {
                        let least = if setting == ParagraphSetting::Size {
                            6
                        } else {
                            1
                        };
                        assert!(format.set(setting, &format!("{}", least + n % 3)));
                    }
                    None => format.drop_setting(setting),
                },
                now,
            )
        }
        Cmd::Undo => ed.undo().map(|_| ()),
        Cmd::Redo => ed.redo().map(|_| ()),
    };
    assert!(result.is_ok(), "{cmd:?} failed: {result:?}");
}

fn coverage(state: &SelectionState, mark: u8) -> Coverage {
    [
        state.bold,
        state.italic,
        state.underline,
        state.strikethrough,
    ][mark as usize % 4]
}

/// Whether switching a mark has something to work on: a caret in a text block, or a
/// selection with text of one in it.
fn has_text_to_format(ed: &Editor) -> bool {
    let (from, to) = ed.document().selection_range(ed.selection()).unwrap();
    let index = |p: Position| ed.document().index_of(p.block).unwrap();
    let blocks = &ed.document().blocks()[index(from)..=index(to)];
    blocks.iter().filter(|b| b.kind().is_text()).any(|b| {
        let start = if b.id() == from.block { from.offset } else { 0 };
        let end = if b.id() == to.block {
            to.offset
        } else {
            b.text().len()
        };
        from == to || start < end
    })
}

fn sample() -> Document {
    Document::from_contents(vec![
        BlockContent::heading(1, "Chapter").unwrap(),
        BlockContent::paragraph("She said é and 🙂.")
            .unwrap()
            .with_runs(vec![Run::new(0, 3, Marks::bold())])
            .unwrap(),
        BlockContent::quote("a\nb").unwrap(),
        BlockContent::scene_break(),
        BlockContent::raw("| a | b |").unwrap(),
        BlockContent::paragraph("").unwrap(),
    ])
    .unwrap()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// Counting only the blocks that changed gives the same as counting everything, and the
    /// parts of a selection the same as its text.
    #[test]
    fn the_word_count_follows_every_edit(
        cmds in prop::collection::vec((cmd(), any::<bool>()), 1..60)
    ) {
        let mut ed = Editor::new(sample());
        let mut count = WordCount::new(ed.document());
        for (i, (cmd, look)) in cmds.iter().enumerate() {
            run(&mut ed, cmd, i as f64 * 1000.0);
            if !look {
                continue;
            }
            let changes = ed.take_changes();
            count.follow(ed.document(), &changes);
            prop_assert_eq!(&count, &WordCount::new(ed.document()), "{:?}", cmd);
            let words: usize = ed
                .selected_blocks()
                .iter()
                .filter(|b| b.kind().is_text())
                .map(|b| count_words(b.text()))
                .sum();
            let expected = (!ed.selection().is_collapsed()).then_some(words);
            prop_assert_eq!(count.selected(ed.document(), ed.selection()), expected);
        }
    }

    /// Pasting what was just copied, over the selection it came from, loses no text.
    #[test]
    fn copied_blocks_paste_back_as_they_were(
        a in any::<u16>(), b in any::<u16>(), c in any::<u16>(), d in any::<u16>()
    ) {
        let mut ed = Editor::new(sample());
        let doc = ed.document();
        let sel = Selection::new(any_position(doc, a, b), any_position(doc, c, d));
        ed.set_selection(sel).unwrap();
        prop_assume!(!sel.is_collapsed());
        // Deleting joins what is left to the first block, and a heading has no line breaks.
        let words = |ed: &Editor| -> Vec<String> {
            let filled = texts(ed).into_iter().filter(|t| !t.is_empty());
            filled.map(|t| t.replace('\n', " ")).collect()
        };
        let before = words(&ed);
        ed.paste_blocks(ed.selected_blocks(), 0.0).unwrap();
        prop_assert_eq!(words(&ed), before);
    }

    /// No command fails on a valid editor; every command keeps the model rules and
    /// a valid selection; undoing everything restores the document, and redoing
    /// everything brings back the final one.
    #[test]
    fn commands_keep_the_model_and_undo_exactly(
        cmds in prop::collection::vec((cmd(), 0u16..2500), 1..60)
    ) {
        let original = sample();
        let mut ed = Editor::new(original.clone());
        let mut now = 0.0;
        for (cmd, gap) in &cmds {
            now += f64::from(*gap);
            let state = ed.selection_state();
            let can_toggle = has_text_to_format(&ed);
            // Typed text gets the marks the editor says it would.
            let mut typed = ed.clone();
            typed.insert_text("x", now).unwrap();
            let end = typed.selection().head;
            let block = typed.document().block(end.block).unwrap();
            prop_assert_eq!(block.marks_at(end.offset - 1), ed.typing_marks());
            run(&mut ed, cmd, now);
            if let Cmd::Mark(m) = cmd && can_toggle {
                // The toolbar's state says what the toggle does.
                let expected = match coverage(&state, *m) {
                    Coverage::All => Coverage::None,
                    _ => Coverage::All,
                };
                prop_assert_eq!(coverage(&ed.selection_state(), *m), expected);
            }
            prop_assert!(ed.document().check_invariants().is_ok(), "{:?} broke the model", cmd);
            prop_assert!(ed.document().check_selection(ed.selection()).is_ok(),
                "{:?} left an invalid selection", cmd);
        }
        // Redo first, so that the final state is the one with nothing left to redo.
        while ed.redo().unwrap() {}
        let fin = ed.document().blocks().to_vec();
        let fin_style = ed.document().style().clone();
        undo_all(&mut ed);
        prop_assert_eq!(ed.document().blocks(), original.blocks());
        prop_assert_eq!(ed.document().style(), original.style());
        while ed.redo().unwrap() {}
        prop_assert_eq!(ed.document().blocks(), &fin[..]);
        prop_assert_eq!(ed.document().style(), &fin_style);
        // Redo restores the selection as it was right after the last edit (not
        // where the caret was moved later), the same way every time.
        let redone_sel = ed.selection();
        undo_all(&mut ed);
        while ed.redo().unwrap() {}
        prop_assert_eq!(ed.selection(), redone_sel);
    }
}
