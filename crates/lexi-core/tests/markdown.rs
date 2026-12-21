//! Tests for the Lexi Markdown dialect (ADR-0010).

use lexi_core::markdown::{Source, read, saved_form, write};
use lexi_core::{
    Align, BlockContent, BlockKind, Document, Editor, Marks, Position, Run, Selection,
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
            "An [ordinary link](https://example.com) here.",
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
    let (mut ed, source) = type_at_end("The keeper", " Always.");
    assert!(write(ed.document(), &source).contains(
        "> The keeper keeps the light; the light keeps the ships. Always.\n\n\
         > <!-- right -->\n> — Old saying"
    ));
    ed.undo().unwrap();
    assert_eq!(write(ed.document(), &source), CHAPTER);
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
    assert_eq!(fresh(&d), "spaced\\\nout\n\n\u{3000}字下げ\n");
    assert_eq!(fresh(&doc(vec![para(" ")])), "");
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
    (kind, align, chars).prop_map(|(kind, align, chars)| {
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
            .with_align(align)
            .unwrap()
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
    "&",
    "[",
    "]",
    "(",
    ")",
    "![",
    "[^1]",
    "[^1]: n",
    "[r]: /u",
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
        let mut expected: Vec<BlockContent> =
            d.blocks().iter().filter_map(|b| saved_form(b.content())).collect();
        if expected.is_empty() {
            expected.push(para(""));
        }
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

    /// Guarantee 4: any text is read and written without a panic.
    #[test]
    fn no_crash(text in any::<String>()) {
        let file = read(&text);
        let _ = write(&file.document, &file.source);
        let _ = write(&file.document, &file.source.without_blocks());
    }
}
