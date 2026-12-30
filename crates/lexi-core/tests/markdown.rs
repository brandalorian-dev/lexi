//! Tests for the Lexi Markdown dialect (ADR-0010).

use lexi_core::markdown::{Source, read, saved_form, write};
use lexi_core::{
    Align, BlockContent, BlockKind, Document, Editor, Format, Marks, ParagraphSetting, Position,
    Run, Selection, Step, Web,
};
use proptest::prelude::*;

const CHAPTER: &str = include_str!("fixtures/markdown/chapter.md");
const NOTE: &str = include_str!("fixtures/markdown/obsidian-note.md");

fn doc(contents: Vec<BlockContent>) -> Document {
    Document::from_contents(contents).unwrap()
}

fn para(text: &str) -> BlockContent {
    BlockContent::paragraph(text).unwrap()
}

/// Writes a document that was not read from a file.
fn fresh(doc: &Document) -> String {
    write(doc, &Source::default())
}

/// The blocks of `text` as (kind, alignment, text).
fn shape(text: &str) -> Vec<(BlockKind, Align, String)> {
    read(text)
        .document
        .blocks()
        .iter()
        .map(|b| (b.kind(), b.align(), b.text().to_owned()))
        .collect()
}

fn marked(text: &str, runs: Vec<Run>) -> BlockContent {
    para(text).with_runs(runs).unwrap()
}

fn link(target: &str) -> Marks {
    Marks {
        link: Some(target.into()),
        ..Marks::default()
    }
}

// Reading

#[test]
fn names_the_raw_blocks_of_a_note_and_keeps_them_around_edits() {
    use lexi_core::markdown::RawKind::{self, *};
    let mut file = read(NOTE);
    let kinds: Vec<_> = file
        .document
        .blocks()
        .iter()
        .filter(|b| b.kind() == BlockKind::Raw)
        .map(|b| RawKind::of(b.text()))
        .collect();
    assert_eq!(
        kinds,
        [
            List, Table, Code, Code, Other, Other, Other, Image, Other, Other, Other, Other, Other
        ]
    );

    // Removing each one and undoing it gives the file back exactly.
    let source = file.source.clone();
    for i in 0..file.document.len() {
        let mut ed = Editor::new(file.document.clone());
        let id = ed.document().blocks()[i].id();
        if ed.document().blocks()[i].kind() != BlockKind::Raw {
            continue;
        }
        ed.set_selection(Selection::caret(Position::new(id, 0)))
            .unwrap();
        ed.delete_forward(0.0).unwrap();
        assert!(ed.document().block(id).is_none());
        ed.undo().unwrap();
        file.document = ed.into_document();
        assert_eq!(write(&file.document, &source), NOTE);
    }
}

#[test]
fn reads_the_chapter_fixture() {
    use BlockKind::*;
    let file = read(CHAPTER);
    assert!(
        file.source
            .header()
            .unwrap()
            .starts_with("---\ntitle: The Lighthouse\n")
    );
    assert!(file.source.header().unwrap().ends_with("---\n"));
    let shape: Vec<_> = file
        .document
        .blocks()
        .iter()
        .map(|b| (b.kind(), b.align(), b.text()))
        .collect();
    assert_eq!(
        shape,
        [
            (Heading(1), Align::Left, "Chapter One"),
            (Paragraph, Align::Center, "The year of the long storm"),
            (
                Paragraph,
                Align::Left,
                "Mira climbed the last of the hundred and twelve steps before dawn, as she had \
                 every morning since the storm. Below her the sea lay flat and grey."
            ),
            (
                Paragraph,
                Align::Left,
                "\"Café au lait,\" her father had written in the log, and under it: Ship sighted. \
                 No flag.\nShe read it twice, and then a third fourth time."
            ),
            (
                BlockQuote,
                Align::Left,
                "The keeper keeps the light; the light keeps the ships."
            ),
            (BlockQuote, Align::Right, "— Old saying"),
            (SceneBreak, Align::Left, ""),
            (
                Paragraph,
                Align::Left,
                "She went down to wake Tomas, and found his bed empty."
            ),
            (Heading(2), Align::Left, "Two"),
            (Paragraph, Align::Left, "The end."),
        ]
    );
    let blocks = file.document.blocks();
    assert_eq!(blocks[1].runs(), &[Run::new(0, 26, Marks::italic())]);
    let underline = Marks {
        underline: true,
        ..Marks::default()
    };
    let text = blocks[3].text();
    let at = |s: &str| text.find(s).unwrap();
    assert_eq!(
        blocks[3].runs(),
        &[
            Run::new(at("Ship"), at(". No"), underline),
            Run::new(
                at("third"),
                at(" fourth"),
                Marks {
                    strikethrough: true,
                    ..Marks::default()
                }
            ),
        ]
    );
    let text = blocks[7].text();
    let at = |s: &str| text.find(s).unwrap();
    assert_eq!(
        blocks[7].runs(),
        &[
            Run::new(at("Tomas"), at(", and"), link("Tomas")),
            Run::new(at("his bed"), at(" empty"), link("Tomas Vell")),
        ]
    );
}

#[test]
fn keeps_what_it_cannot_edit_as_raw_blocks() {
    let file = read(NOTE);
    let raw: Vec<&str> = file
        .document
        .blocks()
        .iter()
        .filter(|b| b.kind() == BlockKind::Raw)
        .map(|b| b.text())
        .collect();
    assert_eq!(
        raw,
        [
            "- Fresnel lens\n- [ ] check the date\n  1. nested",
            "| Light | Range |\n|---|---|\n| Fixed | 20 nm |",
            "```rust\nfn main() {}\n```",
            "    indented code",
            "> [!note] Callout\n> Body of the callout.",
            "> Outer\n> > nested quote",
            "A paragraph with `code` in it.",
            "![[map.png]]",
            "Text with a footnote[^1].",
            "[^1]: The footnote.",
            "[ref]: https://example.com/ref",
            "<div class=\"aside\">\nHTML block\n</div>",
            "<!-- center -->",
        ]
    );
    let text: Vec<_> = file
        .document
        .blocks()
        .iter()
        .filter(|b| b.kind() != BlockKind::Raw)
        .map(|b| (b.kind(), b.text()))
        .collect();
    assert_eq!(
        text,
        [
            (BlockKind::Heading(1), "Research: lighthouses"),
            (BlockKind::Paragraph, "An ordinary link here."),
            (
                BlockKind::Paragraph,
                "Not aligned: a blank line comes between."
            ),
            (BlockKind::Paragraph, "Last line without a newline"),
        ]
    );
}

#[test]
fn reads_other_spellings() {
    use BlockKind::*;
    let shape = shape(
        "Setext\n======\n\n__bold__ <strong>too</strong> <em>it</em> <del>s</del> ~one~\n\nwrapped\nline  \nbreak &amp; &mdash; \\*\n\n---\n\n<!-- justify -->\n### Three ###",
    );
    assert_eq!(
        shape,
        [
            (Heading(1), Align::Left, "Setext".into()),
            (Paragraph, Align::Left, "bold too it s one".into()),
            (Paragraph, Align::Left, "wrapped line\nbreak & — *".into()),
            (SceneBreak, Align::Left, "".into()),
            (Heading(3), Align::Justify, "Three".into()),
        ]
    );
}

#[test]
fn unbalanced_or_unknown_html_makes_a_raw_block() {
    for text in ["a <u>b", "a </u>b", "a <span>b</span>", "a <b>b</i>"] {
        assert_eq!(shape(text)[0].0, BlockKind::Raw, "{text:?}");
    }
}

/// Writes every block in Lexi's form, as if all had been edited.
fn all_edited(text: &str) -> String {
    let file = read(text);
    write(&file.document, &file.source.without_blocks())
}

#[test]
fn link_definitions_are_never_lost() {
    // Found by the property tests: the parser gives no event for a definition.
    // Inside a quote, the quote is raw.
    assert_eq!(shape(">[r]: /u\n**")[0].0, BlockKind::Raw);
    assert_eq!(
        all_edited(">[r]: /u\n**\n\na[r]: /ua"),
        ">[r]: /u\n**\n\na[r]: /ua\n"
    );
    // Right before a block, the two stay together.
    assert_eq!(
        shape("[r]: /u\n    <u>| a | b |\n|---|---|"),
        [(
            BlockKind::Raw,
            Align::Left,
            "[r]: /u\n    <u>| a | b |\n|---|---|".into()
        )]
    );
    // After a list, the definition is a block of its own.
    assert_eq!(all_edited("1. \n[r]: /u\n-"), "1. \n\n[r]: /u\n-\n");
}

#[test]
fn spaces_ending_a_raw_block_are_kept() {
    // The tab makes the last line no table delimiter row.
    let text = "*<u>\n| a | b |\n|---|---|\t";
    assert_eq!(shape(text), [(BlockKind::Raw, Align::Left, text.into())]);
    assert_eq!(all_edited(text), format!("{text}\n"));
}

#[test]
fn a_link_text_starting_with_markup_is_written_with_an_entity() {
    // The parser ignores a backslash escape right after "[[target|".
    let d = doc(vec![marked("*x", vec![Run::new(0, 2, link("Mira"))])]);
    assert_eq!(fresh(&d), "[[Mira|&#42;x]]\n");
    let d = doc(vec![marked("!é", vec![Run::new(1, 3, link("Mira"))])]);
    assert_eq!(fresh(&d), "\\![[Mira|é]]\n");
}

fn web(address: &str, title: &str) -> Marks {
    Marks {
        web: Some(Web {
            address: address.into(),
            title: title.into(),
        }),
        ..Marks::default()
    }
}

#[test]
fn links_to_web_addresses_can_be_edited() {
    let cases = [
        // What is read, where it leads, and how it is written.
        (
            "[a](https://b.org)",
            ("https://b.org", ""),
            "[a](https://b.org)",
        ),
        (
            "[a](HTTP://b 'c')",
            ("HTTP://b", "c"),
            "[a](HTTP://b \"c\")",
        ),
        (
            "[a]( <mailto:x y>  (c \"d\") )",
            ("mailto:x y", "c \"d\""),
            "[a](<mailto:x y> \"c \\\"d\\\"\")",
        ),
        (
            "[a](https://b.org/c_(d)?e=1&f=2&amp;lt;)",
            ("https://b.org/c_(d)?e=1&f=2&lt;", ""),
            "[a](https://b.org/c_(d)?e=1&f=2&amp;lt;)",
        ),
        ("[a](https:b\\))", ("https:b)", ""), "[a](<https:b)>)"),
    ];
    for (text, (address, title), written) in cases {
        let content = vec![marked("a", vec![Run::new(0, 1, web(address, title))])];
        assert_eq!(read(text).document.contents(), content, "{text}");
        assert_eq!(fresh(&doc(content)), format!("{written}\n"));
        // As it was as long as nothing in the paragraph changes.
        let file = read(text);
        assert_eq!(write(&file.document, &file.source), text);
    }
    let runs = |from: usize| {
        let bold = Marks {
            bold: true,
            ..web("https://b", "")
        };
        vec![
            Run::new(from, from + 2, web("https://b", "")),
            Run::new(from + 2, from + 3, bold),
        ]
    };
    let d = doc(vec![marked("x!^ [ y", runs(2))]);
    assert_eq!(fresh(&d), "x\\![&#94; **\\[**](https://b) y\n");
}

#[test]
fn other_links_stay_as_they_are() {
    for text in [
        "a [b](c.md) d",
        "a [b](ftp://c)",
        "a [b](javascript:c)",
        "a [](https://c)",
        "a [&nbsp; ](https://c)",
        "a <https://c>",
        "a [b](https:)",
        "a [![b](c.png)](https://d)",
        "a [[[b]]](https://c) `d`",
    ] {
        let raw = (BlockKind::Raw, Align::Left, text.to_owned());
        assert_eq!(shape(text), [raw], "{text}");
    }
    let text = "a [b][c]\n\n[c]: https://d";
    assert_eq!(shape(text)[0].0, BlockKind::Raw);
}

#[test]
fn an_empty_file_is_one_empty_paragraph() {
    assert_eq!(
        shape(""),
        [(BlockKind::Paragraph, Align::Left, String::new())]
    );
    assert_eq!(
        shape("\n\n  \n"),
        [(BlockKind::Paragraph, Align::Left, String::new())]
    );
}

// Writing back what was read

#[test]
fn unedited_files_are_written_back_exactly() {
    for text in [
        CHAPTER,
        NOTE,
        "",
        "\n\n",
        "---\na: 1\n---",
        "---\na: 1\n---\n",
        "  indented paragraph\n\n\n\ntrailing blank lines\n\n\n",
        "> a\n>\n> b\n",
    ] {
        let file = read(text);
        assert_eq!(write(&file.document, &file.source), text);
    }
}

#[test]
fn line_endings_and_byte_order_mark_are_kept() {
    let crlf = format!("\u{feff}{}", CHAPTER.replace('\n', "\r\n"));
    let file = read(&crlf);
    assert!(
        file.document
            .blocks()
            .iter()
            .all(|b| !b.text().contains('\r'))
    );
    assert_eq!(write(&file.document, &file.source), crlf);
}

/// Opens the chapter, puts the caret at the end of the block with `text`, types
/// `typed`, and returns the editor and the source.
fn type_at_end(text: &str, typed: &str) -> (Editor, Source) {
    let file = read(CHAPTER);
    let mut ed = Editor::new(file.document);
    let block = ed
        .document()
        .blocks()
        .iter()
        .find(|b| b.text().starts_with(text))
        .unwrap();
    let caret = Position::new(block.id(), block.text().len());
    ed.set_selection(Selection::caret(caret)).unwrap();
    ed.insert_text(typed, 0.0).unwrap();
    (ed, file.source)
}

#[test]
fn editing_a_paragraph_changes_only_that_paragraph() {
    let (ed, source) = type_at_end("The end.", " Really.");
    assert_eq!(
        write(ed.document(), &source),
        CHAPTER.replace("The end.", "The end. Really.")
    );

    let (ed, source) = type_at_end("Mira climbed", " Gulls.");
    let expected = CHAPTER.replace(
        "Mira climbed the last of the hundred and twelve steps before dawn, as she had\n\
         every morning since the **storm**. Below her the sea lay flat and grey.",
        "Mira climbed the last of the hundred and twelve steps before dawn, as she had \
         every morning since the **storm**. Below her the sea lay flat and grey. Gulls.",
    );
    assert_eq!(write(ed.document(), &source), expected);
}

#[test]
fn an_undone_edit_writes_the_original_again() {
    // The edited quote paragraph is rewritten; the quote stays one quote and its
    // other paragraph keeps its source.
    let (mut ed, source) = type_at_end("The keeper", " Always.");
    assert_eq!(
        write(ed.document(), &source),
        CHAPTER.replace(
            "> The keeper keeps the light;\n> the light keeps the ships.",
            "> The keeper keeps the light; the light keeps the ships. Always."
        )
    );
    ed.undo().unwrap();
    assert_eq!(write(ed.document(), &source), CHAPTER);
}

/// Reads `text`, lets `edit` change the editor, and writes the result.
fn edited(text: &str, edit: impl FnOnce(&mut Editor)) -> String {
    let file = read(text);
    let mut ed = Editor::new(file.document);
    edit(&mut ed);
    write(ed.document(), &file.source)
}

fn caret_at(ed: &mut Editor, block: usize, offset: usize) {
    let id = ed.document().blocks()[block].id();
    ed.set_selection(Selection::caret(Position::new(id, offset)))
        .unwrap();
}

#[test]
fn editing_one_quote_paragraph_keeps_the_others() {
    // From the review of step 6.
    let out = edited("> a\n>\n> b_x_\nwrapped\n", |ed| {
        caret_at(ed, 0, 1);
        ed.insert_text("!", 0.0).unwrap();
    });
    assert_eq!(out, "> a!\n>\n> b_x_\nwrapped\n");
    let out = edited("> a\n>\n> b\n>\n> c\n", |ed| {
        caret_at(ed, 1, 1);
        ed.insert_text("!", 0.0).unwrap();
    });
    assert_eq!(out, "> a\n>\n> b!\n>\n> c\n");
}

#[test]
fn the_blank_line_after_the_header_stays_when_the_first_block_changes() {
    let text = "---\ntitle: x\n---\n\n# One\n\nTwo\n";
    let edited = |edit: fn(&mut Editor)| {
        let file = read(text);
        let mut ed = Editor::new(file.document);
        edit(&mut ed);
        write(ed.document(), &file.source)
    };
    let header = "---\ntitle: x\n---\n\n";
    let typed = edited(|ed| ed.insert_text("A", 0.0).unwrap());
    assert_eq!(typed, format!("{header}# AOne\n\nTwo\n"));
    // A new first block, and a first block that is gone.
    let added = edited(|ed| ed.insert_scene_break(0.0).unwrap());
    assert_eq!(added, format!("{header}***\n\n# One\n\nTwo\n"));
    let removed = edited(|ed| {
        let start = ed.document().start();
        let second = Position::new(ed.document().blocks()[1].id(), 0);
        ed.set_selection(Selection::new(start, second)).unwrap();
        ed.delete_selection(0.0).unwrap();
        ed.set_block_kind(BlockKind::Paragraph, 0.0).unwrap();
    });
    assert_eq!(removed, format!("{header}Two\n"));
}

#[test]
fn a_scene_break_at_the_top_does_not_become_a_header() {
    // From the review of step 6: deleting "Intro" leaves `---` on the first line.
    let text = "Intro\n\n---\n\nText\n\n---\n";
    let out = edited(text, |ed| {
        let id = ed.document().blocks()[0].id();
        ed.set_selection(Selection::new(Position::new(id, 0), Position::new(id, 5)))
            .unwrap();
        ed.delete_selection(0.0).unwrap();
        // The empty paragraph too.
        ed.delete_forward(0.0).unwrap();
    });
    assert_eq!(out, "***\n\nText\n\n---\n");
    let back = read(&out);
    assert_eq!(back.source.header(), None);
    assert_eq!(back.document.blocks()[1].text(), "Text");
}

#[test]
fn blocks_after_a_raw_block_that_runs_on_stay_out_of_it() {
    // From the review of step 6: an unclosed fence or comment runs to the end
    // of the file, so it is closed before anything written after it.
    for (text, closed) in [
        ("Para\n\n```\ncode", "Para\n\n```\ncode\n```"),
        ("Para\n\n~~~~ rust\ncode", "Para\n\n~~~~ rust\ncode\n~~~~"),
        ("Para\n\n<!-- note", "Para\n\n<!-- note\n-->"),
        ("Para\n\n<pre>\nkept", "Para\n\n<pre>\nkept\n</pre>"),
    ] {
        let out = edited(text, |ed| {
            caret_at(ed, 1, 0);
            ed.insert_text("New", 0.0).unwrap();
        });
        assert_eq!(out, format!("{closed}\n\nNew\n"), "{text:?}");
        let back = read(&out).document;
        let last = back.blocks().last().unwrap();
        assert_eq!((last.kind(), last.text()), (BlockKind::Paragraph, "New"));
    }
    // Left alone when nothing comes after it.
    assert_eq!(edited("Para\n\n```\ncode", |_| {}), "Para\n\n```\ncode");
}

/// Found by fuzzing: below a list, an indented block is part of the list's last item, and
/// a closing line that is not indented is not.
#[test]
fn a_raw_block_in_a_list_item_is_closed_there() {
    for raw in [
        "   <? note",
        "   <!-- note",
        "   <![CDATA[ note",
        "   <pre>\n   kept",
        "   ```\n   code",
        "  ~~~~\n  code",
    ] {
        for list in ["1. one", "- one"] {
            let raw = BlockContent::raw(raw).unwrap();
            let list = BlockContent::raw(list).unwrap();
            let saved = fresh(&doc(vec![list, raw, para("Two"), para("Three")]));
            let back = read(&saved).document;
            let texts: Vec<&str> = back
                .blocks()
                .iter()
                .filter(|b| b.kind() != BlockKind::Raw)
                .map(|b| b.text())
                .collect();
            assert_eq!(texts, ["Two", "Three"], "{saved}");
        }
    }
}

#[test]
fn edited_blocks_keep_the_blank_lines_around_them() {
    let out = edited("One\n\n\n\nTwo\n\n\nThree\n", |ed| {
        caret_at(ed, 1, 3);
        ed.insert_text("!", 0.0).unwrap();
    });
    assert_eq!(out, "One\n\n\n\nTwo!\n\n\nThree\n");
    // A single line break is kept only between blocks as read: a paragraph
    // turned into a quote right above a paragraph would take it in.
    let out = edited("# Head\nText\n", |ed| {
        caret_at(ed, 0, 0);
        ed.set_block_kind(BlockKind::BlockQuote, 0.0).unwrap();
    });
    assert_eq!(out, "> Head\n\nText\n");
}

// Writing in Lexi's form

#[test]
fn writes_blocks_in_lexis_form() {
    let bold_italic = Marks {
        bold: true,
        italic: true,
        ..Marks::default()
    };
    let underline_strike = Marks {
        underline: true,
        strikethrough: true,
        ..Marks::default()
    };
    let d = doc(vec![
        BlockContent::heading(2, "Part # One").unwrap(),
        BlockContent::heading(1, "")
            .unwrap()
            .with_align(Align::Center)
            .unwrap(),
        marked(
            "bold, both, under",
            vec![
                Run::new(0, 4, Marks::bold()),
                Run::new(6, 10, bold_italic),
                Run::new(12, 17, underline_strike),
            ],
        ),
        marked(
            "Mira met Tomas",
            vec![
                Run::new(0, 4, link("Mira")),
                Run::new(9, 14, link("Tomas Vell")),
            ],
        ),
        para("line one\nline two").with_align(Align::Right).unwrap(),
        BlockContent::quote("first\nsecond")
            .unwrap()
            .with_align(Align::Justify)
            .unwrap(),
        BlockContent::scene_break(),
        para("*not bold* [[no link]] a|b <u> ~x~ &amp; & `c` \\"),
        para(
            "# not a heading\n> not a quote\n- not a list\n1. not a list\n2) nor this\n=== nor this",
        ),
    ]);
    assert_eq!(
        fresh(&d),
        "## Part \\# One\n\n\
         <!-- center -->\n#\n\n\
         **bold**, ***both***, ~~<u>under</u>~~\n\n\
         [[Mira]] met [[Tomas Vell|Tomas]]\n\n\
         <!-- right -->\nline one\\\nline two\n\n\
         > <!-- justify -->\n> first\\\n> second\n\n\
         ***\n\n\
         \\*not bold\\* \\[\\[no link\\]\\] a\\|b \\<u> \\~x\\~ \\&amp; & \\`c\\` \\\\\n\n\
         \\# not a heading\\\n\\> not a quote\\\n\\- not a list\\\n1\\. not a list\\\n2\\) nor this\\\n\\=== nor this\n"
    );
}

#[test]
fn falls_back_to_html_where_markdown_marks_would_not_read() {
    // CommonMark does not read "a**(x)**b" as bold.
    let d = doc(vec![marked("a(x)b", vec![Run::new(1, 4, Marks::bold())])]);
    let written = fresh(&d);
    assert_eq!(written, "a<b>(x)</b>b\n");
    assert_eq!(read(&written).document.contents(), d.contents());
}

#[test]
fn saving_reduces_to_the_saved_form() {
    let d = doc(vec![
        para(""),
        para("  spaced  \n\n\n  out  "),
        BlockContent::quote(" ").unwrap(),
        para("\u{3000}字下げ"),
    ]);
    assert_eq!(
        fresh(&d),
        "&nbsp;\n\nspaced\\\nout\n\n> &nbsp;\n\n\u{3000}字下げ\n"
    );
    assert_eq!(fresh(&doc(vec![para(" ")])), "");
}

/// ADR-0013 (the owner's decision).
#[test]
fn blank_paragraphs_are_kept() {
    let centred = para("").with_align(Align::Center).unwrap();
    let quote = |text| BlockContent::quote(text).unwrap();
    for (blocks, text) in [
        // At the start, in a row, before other blocks and at the end.
        (
            vec![
                para(""),
                para("a"),
                para(""),
                para(""),
                BlockContent::scene_break(),
                para(""),
            ],
            "&nbsp;\n\na\n\n&nbsp;\n\n&nbsp;\n\n***\n\n&nbsp;\n",
        ),
        (vec![para(""), para("")], "&nbsp;\n\n&nbsp;\n"),
        (vec![centred], "<!-- center -->\n&nbsp;\n"),
        // In a quote, and between two.
        (
            vec![quote("a"), quote(""), quote("b"), para(""), quote("c")],
            "> a\n>\n> &nbsp;\n>\n> b\n\n&nbsp;\n\n> c\n",
        ),
        // Typed, it is only text.
        (vec![para("&nbsp;")], "\\&nbsp;\n"),
    ] {
        assert_eq!(fresh(&doc(blocks.clone())), text);
        let file = read(text);
        assert_eq!(file.document.contents(), blocks, "{text:?}");
        assert_eq!(write(&file.document, &file.source), text);
    }
    // The character itself is read like its name, and stays as written.
    let text = "a\n\n\u{a0}\n\nb\n";
    assert_eq!(shape(text)[1].2, "");
    assert_eq!(
        edited(text, |ed| ed.insert_text("x", 0.0).unwrap()),
        format!("x{text}")
    );
    // More blank lines between paragraphs are not blank paragraphs.
    assert_eq!(shape("a\n\n\n\n\nb\n").len(), 2);
}

#[test]
fn enter_and_deleting_leave_blank_paragraphs() {
    let out = edited("One\n\nTwo\n", |ed| {
        caret_at(ed, 0, 3);
        ed.split_block(0.0).unwrap();
        ed.split_block(0.0).unwrap();
    });
    assert_eq!(out, "One\n\n&nbsp;\n\n&nbsp;\n\nTwo\n");
    // The blank lines around a paragraph stay when its text goes.
    let out = edited("One\n\n\nTwo\n\nThree\n", |ed| {
        let id = ed.document().blocks()[1].id();
        ed.set_selection(Selection::new(Position::new(id, 0), Position::new(id, 3)))
            .unwrap();
        ed.delete_selection(0.0).unwrap();
    });
    assert_eq!(out, "One\n\n\n&nbsp;\n\nThree\n");
}

#[test]
fn a_paragraph_lexi_added_is_saved_once_it_is_used() {
    let text = "- list\n\n***\n";
    let file = read(text);
    let saved = |ed: &Editor| write(&ed.document_to_save(), &file.source);
    // Up at the top of the document.
    let above = || {
        let mut ed = Editor::new(file.document.clone());
        ed.insert_paragraph_before(0.0).unwrap();
        ed
    };
    let mut ed = above();
    assert_eq!(ed.document().len(), 3);
    assert_eq!(saved(&ed), text);
    // Also after an edit somewhere else.
    caret_at(&mut ed, 2, 0);
    ed.split_block(0.0).unwrap();
    assert_eq!(saved(&ed), format!("{text}\n&nbsp;\n"));
    let mut ed = above();
    ed.split_block(0.0).unwrap();
    assert_eq!(saved(&ed), format!("&nbsp;\n\n&nbsp;\n\n{text}"));
    let mut ed = above();
    ed.insert_text("a", 0.0).unwrap();
    assert_eq!(saved(&ed), format!("a\n\n{text}"));

    // An input method that is about to write.
    let mut ed = Editor::new(file.document.clone());
    ed.insert_text("", 0.0).unwrap();
    assert_eq!(ed.document().len(), 3);
    assert_eq!(saved(&ed), text);
    ed.insert_text("日", 0.0).unwrap();
    assert_eq!(saved(&ed), "- list\n\n日\n\n***\n");

    // After a scene break, or something pasted that cannot hold text.
    let file = read("a\n\nb\n");
    let saved = |ed: &Editor| write(&ed.document_to_save(), &file.source);
    let with_break = "a\n\n***\n\nb\n";
    let after_break = |paste: bool| {
        let mut ed = Editor::new(file.document.clone());
        caret_at(&mut ed, 0, 1);
        if paste {
            ed.paste_blocks(vec![BlockContent::scene_break()], 0.0)
                .unwrap();
        } else {
            ed.insert_scene_break(0.0).unwrap();
        }
        assert_eq!(ed.document().len(), 4);
        assert_eq!(saved(&ed), with_break);
        ed
    };
    for paste in [false, true] {
        let mut ed = after_break(paste);
        ed.insert_text("x", 1.0).unwrap();
        assert_eq!(saved(&ed), "a\n\n***\n\nx\n\nb\n");
        // Undo makes it unused again, and redo used.
        ed.undo().unwrap();
        assert_eq!(saved(&ed), with_break);
        ed.redo().unwrap();
        ed.delete_backward(2.0).unwrap();
        assert_eq!(saved(&ed), "a\n\n***\n\n&nbsp;\n\nb\n");
    }
    // The break takes the place of a blank paragraph, which undo gives back.
    let mut ed = Editor::new(file.document.clone());
    caret_at(&mut ed, 0, 1);
    ed.split_block(0.0).unwrap();
    let with_blank = "a\n\n&nbsp;\n\nb\n";
    assert_eq!(saved(&ed), with_blank);
    ed.insert_scene_break(0.0).unwrap();
    assert_eq!(saved(&ed), with_break);
    ed.undo().unwrap();
    assert_eq!(saved(&ed), with_blank);
    ed.redo().unwrap();
    assert_eq!(saved(&ed), with_break);
    // A second break leaves the caret in the same paragraph.
    ed.insert_scene_break(0.0).unwrap();
    assert_eq!(saved(&ed), "a\n\n***\n\n***\n\nb\n");
    ed.undo().unwrap();
    assert_eq!(saved(&ed), with_break);

    // In a blank paragraph that was there, nothing is added.
    let file = read("&nbsp;\n\na\n");
    let mut ed = Editor::new(file.document.clone());
    ed.insert_text("", 0.0).unwrap();
    assert_eq!(write(&ed.document_to_save(), &file.source), "&nbsp;\n\na\n");
}

/// Found by fuzzing (fuzz/).
#[test]
fn formatting_stays_after_a_byte_order_mark_in_the_text() {
    let block = marked("\u{feff}one two", vec![Run::new(7, 10, Marks::bold())]);
    let written = fresh(&doc(vec![para("x"), block.clone()]));
    assert_eq!(written, "x\n\n\u{feff}one **two**\n");
    assert_eq!(read(&written).document.blocks()[1].content(), &block);
    // At the start of the file, it is not taken for the file's own.
    let written = fresh(&doc(vec![block.clone()]));
    assert_eq!(read(&written).document.contents(), [block]);
}

/// Found by fuzzing (fuzz/).
#[test]
fn a_vertical_tab_or_form_feed_is_a_space_at_the_ends() {
    assert_eq!(
        fresh(&doc(vec![para("\u{b}"), para("\u{c}a\u{b}")])),
        "&nbsp;\n\na\n"
    );
    assert_eq!(fresh(&doc(vec![para("a\u{b}\n\u{c}b")])), "a\\\nb\n");
}

/// Found by fuzzing (fuzz/).
#[test]
fn backticks_in_link_targets_make_no_code_span() {
    let block = marked("a` b`", vec![Run::new(0, 2, link("Tom`s"))]);
    let written = fresh(&doc(vec![block.clone()]));
    assert_eq!(written, "[[Tom`s|a&#96;]] b&#96;\n");
    assert_eq!(read(&written).document.contents(), [block]);
    // Edited, links stay whose backticks make no code span with another link's.
    for text in [
        "[[a``b|z]] x",
        "[[a`b`c|z]] x",
        "[[x`|a]] and [[y``|b]]",
        "[[a`b`c|z]] [[d`|x]]",
        "[[a`b``c`|z]] [[d``|x]]",
        "[[a<b|z]] [[c>d|x]]",
    ] {
        let file = read(text);
        let links = |doc: &Document| {
            let runs = doc.blocks()[0].runs().iter();
            runs.filter(|r| r.marks.link.is_some()).count()
        };
        let before = links(&file.document);
        assert!(before > 0, "{text}");
        let mut ed = Editor::new(file.document);
        let block = &ed.document().blocks()[0];
        let end = Position::new(block.id(), block.end_offset());
        ed.set_selection(Selection::caret(end)).unwrap();
        ed.insert_text(" y", 0.0).unwrap();
        let written = write(ed.document(), &file.source);
        assert_eq!(links(&read(&written).document), before, "{written}");
    }
    // Nor HTML with the text after it.
    let block = marked("a ?> b", vec![Run::new(0, 1, link("x <?"))]);
    let written = fresh(&doc(vec![block.clone()]));
    assert_eq!(written, "[[x <?|a]] ?&#62; b\n");
    assert_eq!(read(&written).document.contents(), [block]);
    // Two targets that make one cannot be in one block: the later link's text stays.
    let runs = vec![
        Run::new(0, 1, link("x`")),
        Run::new(2, 3, link("Mira")),
        Run::new(4, 5, link("y`")),
    ];
    let written = fresh(&doc(vec![marked("a b c", runs)]));
    assert_eq!(written, "[[x`|a]] [[Mira|b]] c\n");
}

/// Found by fuzzing (fuzz/).
#[test]
fn a_quote_does_not_become_a_callout() {
    let file = read("> one\n>\n> [!two\n");
    let mut document = file.document;
    let block = document.blocks()[0].id();
    document.apply_step(&Step::RemoveBlock { block }).unwrap();
    let written = write(&document, &file.source);
    assert_eq!(
        shape(&written),
        [(BlockKind::BlockQuote, Align::Left, "[!two".into())]
    );
}

/// Found by fuzzing (fuzz/).
#[test]
fn a_quote_does_not_take_in_the_paragraph_after_it() {
    let text = "> one\n>\n> two\n>\nafter\n";
    let file = read(text);
    let mut ed = Editor::new(file.document);
    let id = ed.document().blocks()[0].id();
    ed.set_selection(Selection::caret(Position::new(id, 3)))
        .unwrap();
    ed.insert_text("!", 0.0).unwrap();
    let written = write(ed.document(), &file.source);
    assert_eq!(written, text.replace("one", "one!"));
    assert_eq!(read(&written).document.len(), 3);
}

/// Found by fuzzing (fuzz/).
#[test]
fn an_open_tag_with_a_vertical_tab_is_closed() {
    let blocks = vec![BlockContent::raw("<script\u{b}>a").unwrap(), para("b")];
    let written = fresh(&doc(blocks.clone()));
    assert_eq!(written, "<script\u{b}>a\n</script>\n\nb\n");
    assert_eq!(read(&written).document.contents()[1], blocks[1]);
}

#[test]
fn closing_a_long_raw_block_is_quick() {
    // A fence of four that is never closed, with thousands of shorter ones in it.
    let text = format!("~~~~\n{}", "```\nx\n".repeat(20_000));
    let file = read(&text);
    let mut ed = Editor::new(file.document);
    let id = ed.document().blocks()[0].id();
    ed.set_selection(Selection::caret(Position::new(id, 0)))
        .unwrap();
    ed.split_block(0.0).unwrap();
    ed.insert_text("after", 0.0).unwrap();
    // Trying each of them took minutes in a debug build.
    let started = std::time::Instant::now();
    let written = write(ed.document(), &file.source);
    assert!(started.elapsed().as_secs() < 10);
    assert!(
        written.ends_with("x\n~~~~\n\nafter\n"),
        "{:?}",
        &written[written.len() - 30..]
    );
}

// Property tests: the guarantees of ADR-0010

/// Characters that exercise escaping, emphasis rules and line starts.
const ALPHABET: &[char] = &[
    'a', 'b', 'Z', '1', '9', ' ', ' ', ' ', '\t', '\n', 'é', '字', '🙂', '\u{3000}', '\u{a0}', '*',
    '_', '`', '[', ']', '<', '>', '~', '|', '#', '-', '+', '=', '.', ')', '(', '&', ';', '\\', '!',
    '\'', '"', '{', '}', '$', ':', '^', '/', '%',
];

/// Marks a character can carry, including links with writable targets.
fn mark_options() -> Vec<Marks> {
    let m = |bold, italic, underline, strikethrough, link: Option<&str>| Marks {
        bold,
        italic,
        underline,
        strikethrough,
        link: link.map(str::to_owned),
        web: None,
    };
    let web = |address: &str, title: &str| Marks {
        web: Some(Web {
            address: address.into(),
            title: title.into(),
        }),
        ..Marks::none()
    };
    vec![
        Marks::none(),
        Marks::none(),
        m(true, false, false, false, None),
        m(false, true, false, false, None),
        m(true, true, false, false, None),
        m(false, false, true, false, None),
        m(false, false, false, true, None),
        m(false, false, true, true, None),
        m(false, false, false, false, Some("Mira")),
        m(true, false, false, false, Some("Mira")),
        m(false, false, false, false, Some("Tomas Vell")),
        m(false, true, true, false, Some("Notes#Part")),
        web("https://example.org/a_(b)?c=1&amp;d=*", ""),
        Marks {
            bold: true,
            ..web("https://example.org/a_(b)?c=1&amp;d=*", "")
        },
        web("mailto:<a) \\b`", "The \"best\" \\ of `them` <b>"),
    ]
}

fn arb_block() -> impl Strategy<Value = BlockContent> {
    let kind = prop_oneof![
        3 => Just(BlockKind::Paragraph),
        1 => (1u8..=6).prop_map(BlockKind::Heading),
        1 => Just(BlockKind::BlockQuote),
        1 => Just(BlockKind::SceneBreak),
    ];
    let align = prop_oneof![
        3 => Just(Align::Left),
        1 => Just(Align::Center),
        1 => Just(Align::Right),
        1 => Just(Align::Justify),
    ];
    let chars = prop::collection::vec((prop::sample::select(ALPHABET), 0..12usize), 0..24);
    let format = (align, arb_settings()).prop_map(|(align, settings)| settings.with_align(align));
    (kind, format, chars).prop_map(|(kind, format, chars)| {
        if kind == BlockKind::SceneBreak {
            return BlockContent::scene_break();
        }
        let options = mark_options();
        let mut text = String::new();
        let mut runs = Vec::new();
        for (c, m) in chars {
            let c = if c == '\n' && !kind.allows_line_breaks() {
                ' '
            } else {
                c
            };
            let start = text.len();
            text.push(c);
            runs.push(Run::new(
                start,
                text.len(),
                options[m % options.len()].clone(),
            ));
        }
        BlockContent::new(kind, text)
            .unwrap()
            .with_runs(runs)
            .unwrap()
            .with_format(format.for_kind(kind))
            .unwrap()
    })
}

const FONT_PARTS: [&str; 16] = [
    "Courier", " ", "  ", "-", ">", "<!", "&amp;", ":", "'", "\"", "\\", "é", "*", "`", "]]",
    "\u{a0}",
];

/// A format with some settings, in any unit, and no alignment.
fn arb_settings() -> impl Strategy<Value = Format> {
    let unit = prop::sample::select(&["in", "cm", "mm", "pt"][..]);
    // What a font can be called, as far as the comment or Markdown could care.
    let name = prop::collection::vec(prop::sample::select(&FONT_PARTS[..]), 1..5);
    let one = (0usize..7, -40_000i32..40_000, unit, name);
    prop::collection::vec(one, 0..4).prop_map(|settings| {
        let mut format = Format::default();
        for (setting, thousandths, unit, name) in settings {
            let setting = ParagraphSetting::ALL[setting];
            let unit = if setting == ParagraphSetting::LineSpacing {
                ""
            } else {
                unit
            };
            let value = if setting == ParagraphSetting::Font {
                name.concat()
            } else {
                format!("{}{unit}", lexi_core::style::Decimal(thousandths))
            };
            // Those that cannot be used are left out.
            let _ = format.set(setting, &value);
        }
        format
    })
}

/// Pieces of Markdown, for input that exercises the reader.
const TOKENS: &[&str] = &[
    "a",
    "b c",
    "é",
    "🙂",
    "#",
    "# ",
    "## ",
    ">",
    "> ",
    "-",
    "- ",
    "* ",
    "*",
    "**",
    "_",
    "__",
    "`",
    "```",
    "~",
    "~~",
    "[[",
    "]]",
    "[[x|y]]",
    "[[Mira]]",
    "|",
    "<u>",
    "</u>",
    "<b>",
    "</b>",
    "<!-- center -->",
    "<!-- x",
    "-->",
    "\n",
    "\n",
    "\n",
    "\n\n",
    "---",
    "***",
    "    ",
    "\t",
    "1. ",
    "2)",
    "\\",
    "&amp;",
    "&nbsp;",
    "\n\n&nbsp;\n\n",
    "&",
    "[",
    "]",
    "(",
    ")",
    "![",
    "[^1]",
    "[^1]: n",
    "[r]: /u",
    "<!-- indent: 0in -->\n",
    "<!-- center; left-indent: 1in -->\n",
    "<!-- indent: 9in -->\n",
    "<!-- center -->\n",
    "<div>",
    "</div>",
    "=",
    "===",
    "  \n",
    "$",
    " ",
    " ",
    "...",
    "| a | b |\n|---|---|",
];

/// A block, or a run of raw blocks in a row as their text without spaces.
#[derive(Debug, PartialEq)]
enum Unit {
    Block(BlockContent),
    Raw(String),
}

/// Joins raw blocks in a row: two raw blocks that come together when the text
/// between them is deleted may read back as one (two lists become one list, as
/// in any Markdown editor), and one that ran to the end of the file may gain a
/// closing line. Text must not be lost, which `is_subsequence` checks.
fn raw_runs(blocks: &[BlockContent]) -> Vec<Unit> {
    let mut units: Vec<Unit> = Vec::new();
    for b in blocks {
        if b.kind() != BlockKind::Raw {
            units.push(Unit::Block(b.clone()));
            continue;
        }
        let text: String = b.text().chars().filter(|c| !c.is_whitespace()).collect();
        match units.last_mut() {
            Some(Unit::Raw(run)) => run.push_str(&text),
            _ => units.push(Unit::Raw(text)),
        }
    }
    units
}

fn is_subsequence(part: &str, whole: &str) -> bool {
    let mut rest = whole.chars();
    part.chars().all(|c| rest.any(|w| w == c))
}

/// An edit at a block (index taken modulo the number of blocks).
#[derive(Clone, Debug)]
enum Edit {
    /// Replace the block's text (a scene break or raw block: add a paragraph after it).
    Retype(usize, &'static str),
    /// Delete the block's text.
    Clear(usize),
    /// Press Enter at the end of the block and type.
    NewAfter(usize, &'static str),
    /// Change a text block's kind.
    Kind(usize, BlockKind),
}

fn arb_edit() -> impl Strategy<Value = Edit> {
    let text =
        prop::sample::select(&["x", "New *text*", "---", "> q", "", "a\nb", "[[L]]", "```"][..]);
    prop_oneof![
        (any::<usize>(), text.clone()).prop_map(|(i, t)| Edit::Retype(i, t)),
        any::<usize>().prop_map(Edit::Clear),
        (any::<usize>(), text).prop_map(|(i, t)| Edit::NewAfter(i, t)),
        (
            any::<usize>(),
            prop::sample::select(
                &[
                    BlockKind::Paragraph,
                    BlockKind::BlockQuote,
                    BlockKind::Heading(2)
                ][..]
            )
        )
            .prop_map(|(i, k)| Edit::Kind(i, k)),
    ]
}

fn apply_edit(ed: &mut Editor, edit: Edit) {
    let pick = |ed: &Editor, i: usize| {
        let blocks = ed.document().blocks();
        let b = &blocks[i % blocks.len()];
        (b.id(), b.end_offset())
    };
    let select = |ed: &mut Editor, id, from, to| {
        ed.set_selection(Selection::new(
            Position::new(id, from),
            Position::new(id, to),
        ))
        .unwrap();
    };
    match edit {
        Edit::Retype(i, t) => {
            let (id, end) = pick(ed, i);
            select(ed, id, 0, end);
            ed.insert_text(t, 0.0).unwrap();
        }
        Edit::Clear(i) => {
            let (id, end) = pick(ed, i);
            select(ed, id, 0, end);
            ed.delete_selection(0.0).unwrap();
        }
        Edit::NewAfter(i, t) => {
            let (id, end) = pick(ed, i);
            select(ed, id, end, end);
            ed.split_block(0.0).unwrap();
            ed.insert_text(t, 0.0).unwrap();
        }
        Edit::Kind(i, kind) => {
            let (id, end) = pick(ed, i);
            select(ed, id, end, end);
            // Refused on scene breaks and raw blocks; that is fine here.
            let _ = ed.set_block_kind(kind, 0.0);
        }
    }
}

/// The settings of a paragraph stand in the comment before it (ADR-0016).
#[test]
fn paragraphs_have_settings() {
    let text = "<!-- left-indent: 0.5in; line-spacing: 1 -->\nMy dear Anna,\n\n\
                > <!-- center; indent: 0in -->\n> The sea\n>\n> gives\n";
    let file = read(text);
    let formats: Vec<String> = file
        .document
        .blocks()
        .iter()
        .map(|b| b.format().to_string())
        .collect();
    assert_eq!(
        formats,
        [
            "left-indent: 0.5in; line-spacing: 1",
            "center; indent: 0in",
            ""
        ]
    );
    assert_eq!(write(&file.document, &file.source), text);
    assert_eq!(fresh(&file.document), text);

    // As someone else may write it: kept, and tidied once the paragraph is edited.
    let text = "<!-- LINE-SPACING:1.50;center;Font:Courier New -->\nOne\n";
    let file = read(text);
    assert_eq!(write(&file.document, &file.source), text);
    assert_eq!(
        fresh(&file.document),
        "<!-- center; font: Courier New; line-spacing: 1.5 -->\nOne\n"
    );
}

#[test]
fn other_comments_stay_as_they_are() {
    for comment in [
        "<!-- indent: 9in -->",
        "<!-- center; todo -->",
        "<!-- indent: 1in; indent: 1in -->",
        "<!-- size: 99pt -->",
    ] {
        let text = format!("{comment}\nOne\n");
        let blocks = read(&text).document.contents();
        assert_eq!(blocks[0].kind(), BlockKind::Raw, "{comment}");
        assert_eq!(blocks.last().unwrap().format(), &Format::default());
        let quoted = read(&format!("> {comment}\n> One\n")).document.contents();
        assert_eq!(quoted[0].kind(), BlockKind::Raw, "{comment}");
    }
    // A heading cannot have settings, and stays one that can be edited.
    let text = "<!-- center; indent: 1in -->\n# One\n";
    let file = read(text);
    let kinds: Vec<BlockKind> = file.document.blocks().iter().map(|b| b.kind()).collect();
    assert_eq!(kinds, [BlockKind::Raw, BlockKind::Heading(1)]);
    assert_eq!(write(&file.document, &file.source), text);
}

/// An indented definition is one only below another: apart from it, it would be code.
#[test]
fn an_indented_footnote_stays_with_the_one_above() {
    for text in [
        "a\n\n[^1]: n\n    [^2]: m",
        "a\n\n[^1]: n\n\n\t[^2]: m\n    [^3]: k",
    ] {
        let file = read(text);
        let blocks = file.document.contents();
        assert_eq!(blocks.len(), 2, "{text:?}");
        assert_eq!(blocks[1], BlockContent::raw(&text[3..]).unwrap());
        assert_eq!(write(&file.document, &file.source), text);
        let mut ed = Editor::new(file.document);
        apply_edit(&mut ed, Edit::NewAfter(1, "x"));
        assert_eq!(write(ed.document(), &file.source), format!("{text}\n\nx\n"));
    }
    // One that is not indented that far needs nothing before it.
    let file = read("[^1]: n\n   [^2]: m");
    assert_eq!(file.document.blocks().len(), 2);
}

fn arb_markdown() -> impl Strategy<Value = String> {
    prop::collection::vec(prop::sample::select(TOKENS), 0..40).prop_map(|t| t.concat())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(500))]

    /// Guarantee 1: writing then reading gives the saved form, and writing that
    /// again gives the same text.
    #[test]
    fn stable(blocks in prop::collection::vec(arb_block(), 1..8)) {
        let d = doc(blocks);
        let written = fresh(&d);
        let back = read(&written).document;
        let expected: Vec<BlockContent> =
            d.blocks().iter().map(|b| saved_form(b.content())).collect();
        prop_assert_eq!(back.contents(), expected, "written: {:?}", written);
        prop_assert_eq!(fresh(&back), written);
    }

    /// Guarantees 2 and 3: an unedited file is written back exactly, and text
    /// written with every block in Lexi's form settles after one round.
    #[test]
    fn settles(text in arb_markdown()) {
        let file = read(&text);
        prop_assert_eq!(write(&file.document, &file.source), text.clone());

        let once = write(&file.document, &file.source.without_blocks());
        let again = read(&once);
        let twice = write(&again.document, &again.source.without_blocks());
        prop_assert_eq!(twice, once.clone(), "from: {:?}", text);
    }

    /// Edited files: after random edits, reading the saved text gives every
    /// unedited block as it was and every edited block in its saved form, in
    /// order. A raw block may gain a closing line (when blocks follow one that
    /// ran to the end of the file).
    #[test]
    fn edits_read_back(text in arb_markdown(), edits in prop::collection::vec(arb_edit(), 1..6)) {
        let file = read(&text);
        let original = file.document.clone();
        let mut ed = Editor::new(file.document);
        for edit in edits {
            apply_edit(&mut ed, edit);
        }
        let saved = write(ed.document(), &file.source);
        let back = read(&saved).document;

        let expected: Vec<BlockContent> = ed
            .document()
            .blocks()
            .iter()
            .map(|b| match original.block(b.id()) {
                // Unedited. One with only spaces (`<u>  </u>`) stays, though Lexi would
                // not write it itself.
                Some(o) if o.content() == b.content() => b.content().clone(),
                _ => saved_form(b.content()),
            })
            .collect();
        let got = raw_runs(&back.contents());
        let expected = raw_runs(&expected);
        prop_assert_eq!(got.len(), expected.len(), "saved: {:?}\nfrom: {:?}", saved, text);
        for (g, e) in got.iter().zip(&expected) {
            match (g, e) {
                (Unit::Raw(g), Unit::Raw(e)) => prop_assert!(
                    is_subsequence(e, g),
                    "raw {:?} lost text of {:?}; saved: {:?}", g, e, saved
                ),
                _ => prop_assert_eq!(g, e, "saved: {:?}\nfrom: {:?}", saved, text),
            }
        }
    }

    /// Guarantee 4: any text is read and written without a panic.
    #[test]
    fn no_crash(text in any::<String>()) {
        let file = read(&text);
        let _ = write(&file.document, &file.source);
        let _ = write(&file.document, &file.source.without_blocks());
    }
}
