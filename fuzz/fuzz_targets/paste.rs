//! Whatever a web page describes as its content can be pasted anywhere in any document:
//! it keeps the rules of the model, can be saved and read again, and can be undone.
#![no_main]

use lexi_core::markdown::{read, write};
use lexi_core::{Document, Editor, Marks, ParagraphSetting, Position, Selection, Web};
use lexi_fuzz::assert_reads_back;
use lexi_wasm::fragment::Fragment;
use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;

#[derive(Arbitrary, Debug)]
struct Input<'a> {
    text: &'a str,
    from: (u8, u16),
    to: (u8, u16),
    pieces: Vec<Piece<'a>>,
}

#[derive(Arbitrary, Debug)]
enum Piece<'a> {
    Block {
        kind: u8,
        level: u8,
        align: u8,
        settings: Vec<(u8, &'a str)>,
    },
    Text {
        text: &'a str,
        bold: bool,
        italic: bool,
        underline: bool,
        strikethrough: bool,
        link: Option<&'a str>,
        web: Option<(&'a str, &'a str)>,
    },
    Raw(&'a str),
}

fn place(doc: &Document, (block, offset): (u8, u16)) -> Position {
    let block = &doc.blocks()[usize::from(block) % doc.len()];
    let mut offset = usize::from(offset) % (block.end_offset() + 1);
    while !block.text().is_char_boundary(offset) {
        offset -= 1;
    }
    Position::new(block.id(), offset)
}

fuzz_target!(|input: Input| {
    let mut fragment = Fragment::default();
    for piece in &input.pieces {
        // Refused pieces are left out, as the interface does.
        match *piece {
            Piece::Block {
                kind,
                level,
                align,
                ref settings,
            } => {
                let kind = ["paragraph", "quote", "heading", "sceneBreak"][usize::from(kind % 4)];
                let align = ["left", "center", "right", "justify"][usize::from(align % 4)];
                if fragment.start_block(kind, level % 8, align).is_ok() {
                    for (setting, value) in settings {
                        let setting = ParagraphSetting::ALL[usize::from(setting % 7)];
                        fragment.set_setting(setting.key(), value);
                    }
                }
            }
            Piece::Text {
                text,
                bold,
                italic,
                underline,
                strikethrough,
                link,
                web,
            } => {
                let link = link.map(str::to_owned);
                let web = web.filter(|_| link.is_none());
                let web = web.map(|(address, title)| Web {
                    address: format!("https:{address}"),
                    title: title.to_owned(),
                });
                let marks = Marks {
                    bold,
                    italic,
                    underline,
                    strikethrough,
                    link,
                    web,
                };
                let _ = fragment.add_text(text, marks);
            }
            Piece::Raw(source) => fragment.add_raw(source),
        }
    }

    let file = read(input.text);
    let original = file.document.clone();
    let mut ed = Editor::new(file.document);
    let selection = Selection::new(place(&original, input.from), place(&original, input.to));
    ed.set_selection(selection).unwrap();
    ed.paste_blocks(fragment.blocks().to_vec(), 0.0).unwrap();
    ed.document().check_invariants().unwrap();
    ed.document().check_selection(ed.selection()).unwrap();
    // A link definition (`[r]: /u`) changes how `[r]` reads anywhere in the file, and a
    // reference without its definition, pasted or left behind, is text. So with those only the saved text
    // must settle.
    let saved = write(ed.document(), &file.source);
    let refers = |p: &Piece| matches!(p, Piece::Raw(source) if source.contains('['));
    if saved.contains("]:") || input.text.contains("]:") || input.pieces.iter().any(refers) {
        let again = read(&saved);
        assert_eq!(write(&again.document, &again.source), saved);
    } else {
        assert_reads_back(ed.document(), &file.source, Some(&original));
    }

    let pasted = ed.document().clone();
    if ed.undo().unwrap() {
        assert_eq!(ed.document().blocks(), original.blocks());
        assert_eq!(
            write(ed.document(), &file.source),
            write(&original, &file.source)
        );
        ed.redo().unwrap();
    }
    assert_eq!(ed.document().blocks(), pasted.blocks());
});
