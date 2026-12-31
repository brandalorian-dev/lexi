//! Property tests for steps and transactions (M1_PLAN section 3.2):
//!
//! - every step either fails and leaves the document unchanged, or keeps every
//!   model rule;
//! - every applied step is undone exactly by its inverse, and the inverse of the
//!   inverse does the step again;
//! - a transaction applies all its steps or none, and its inverse undoes it exactly;
//! - mapping moves every valid position to a valid position.

use lexi_core::{
    Bias, BlockContent, BlockKind, Document, Format, Marks, Position, Run, Selection, Step,
    Transaction, Web,
};
use proptest::prelude::*;

/// One random edit, read against the document it is applied to.
#[derive(Clone, Debug)]
struct Op {
    kind: u8,
    a: u16,
    b: u16,
    c: u16,
    text: String,
    marks: u8,
}

fn op() -> impl Strategy<Value = Op> {
    (
        0u8..9,
        any::<u16>(),
        any::<u16>(),
        any::<u16>(),
        // Plain letters, a two-byte and a four-byte character, a space and a line break.
        "[ab é🙂\n]{0,5}",
        any::<u8>(),
    )
        .prop_map(|(kind, a, b, c, text, marks)| Op {
            kind,
            a,
            b,
            c,
            text,
            marks,
        })
}

fn marks(bits: u8) -> Marks {
    Marks {
        bold: bits & 1 != 0,
        italic: bits & 2 != 0,
        underline: bits & 4 != 0,
        strikethrough: bits & 8 != 0,
        link: (bits & 16 != 0).then(|| format!("Target {}", (bits >> 5) % 2)),
        web: (bits & 144 == 128).then(|| Web {
            address: format!("https://{}", (bits >> 5) % 2),
            title: String::new(),
        }),
    }
}

/// The caret offsets of a text: every character boundary.
fn offsets(text: &str) -> Vec<usize> {
    text.char_indices()
        .map(|(i, _)| i)
        .chain([text.len()])
        .collect()
}

fn pick_offset(text: &str, n: u16) -> usize {
    let all = offsets(text);
    all[n as usize % all.len()]
}

fn text_kind(n: u16) -> BlockKind {
    match n % 4 {
        0 => BlockKind::Paragraph,
        1 => BlockKind::BlockQuote,
        level => BlockKind::Heading(level as u8 - 1),
    }
}

fn format(n: u16) -> Format {
    let all = [
        "left",
        "center",
        "indent: -1in",
        "right; font: Arial; line-spacing: 2",
    ];
    Format::parse(all[n as usize % 4]).unwrap()
}

/// Turns a random op into a step for this document. Some steps are invalid on
/// purpose (a line break in a heading, a join with a scene break...).
fn step_for(doc: &mut Document, op: &Op) -> Step {
    let blocks = doc.blocks();
    let block = &blocks[op.a as usize % blocks.len()];
    let id = block.id();
    let text = block.text().to_owned();
    let range = || {
        let x = pick_offset(&text, op.b);
        let y = pick_offset(&text, op.c);
        (x.min(y), x.max(y))
    };
    match op.kind {
        0 => Step::InsertText {
            at: Position::new(id, pick_offset(&text, op.b)),
            runs: vec![Run::new(0, op.text.len(), marks(op.marks))],
            text: op.text.clone(),
        },
        1 => {
            let (start, end) = range();
            Step::DeleteText {
                block: id,
                start,
                end,
            }
        }
        2 => {
            let (start, end) = range();
            Step::SetRuns {
                block: id,
                start,
                end,
                runs: vec![Run::new(0, end - start, marks(op.marks))],
            }
        }
        3 => Step::SplitBlock {
            at: Position::new(id, pick_offset(&text, op.b)),
            new_id: doc.new_block_id(),
            kind: text_kind(op.c),
            format: format(op.c / 4),
        },
        4 => Step::JoinBlocks { block: id },
        5 => Step::SetKind {
            block: id,
            kind: text_kind(op.c),
        },
        6 => Step::SetFormat {
            block: id,
            format: format(op.c),
        },
        7 => {
            let content = match op.c % 3 {
                0 => BlockContent::scene_break(),
                1 => BlockContent::raw("- item").unwrap(),
                _ => BlockContent::paragraph(op.text.replace('\n', " ")).unwrap(),
            };
            Step::InsertBlock {
                index: op.b as usize % (doc.len() + 1),
                id: doc.new_block_id(),
                content,
            }
        }
        _ => Step::RemoveBlock { block: id },
    }
}

fn sample() -> Document {
    Document::from_contents(vec![
        BlockContent::heading(1, "Chapter").unwrap(),
        BlockContent::paragraph("She said é and 🙂.")
            .unwrap()
            .with_runs(vec![
                Run::new(0, 3, Marks::bold()),
                Run::new(4, 8, Marks::italic()),
            ])
            .unwrap(),
        BlockContent::quote("a\nb").unwrap(),
        BlockContent::scene_break(),
        BlockContent::raw("| a | b |\n|---|---|").unwrap(),
        BlockContent::paragraph("").unwrap(),
    ])
    .unwrap()
}

/// Every caret position in the document. Scene breaks and raw blocks are atomic,
/// with offset 0 as their only position.
fn all_positions(doc: &Document) -> Vec<Position> {
    doc.blocks()
        .iter()
        .flat_map(|b| {
            let offsets = if b.kind().is_text() {
                offsets(b.text())
            } else {
                vec![0]
            };
            offsets.into_iter().map(move |o| Position::new(b.id(), o))
        })
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn every_step_inverts_exactly(ops in prop::collection::vec(op(), 1..40)) {
        let mut doc = sample();
        for op in &ops {
            let step = step_for(&mut doc, op);
            let before = doc.blocks().to_vec();
            let positions = all_positions(&doc);
            match doc.apply_step(&step) {
                Err(_) => prop_assert_eq!(doc.blocks(), &before[..], "failed step changed the document: {:?}", step),
                Ok((inverse, map)) => {
                    prop_assert!(doc.check_invariants().is_ok(), "{:?} broke the model", step);
                    for pos in &positions {
                        for bias in [Bias::Before, Bias::After] {
                            let mapped = map.map(*pos, bias);
                            prop_assert!(doc.check_position(mapped).is_ok(),
                                "{:?} mapped {:?} to invalid {:?}", step, pos, mapped);
                        }
                    }
                    let after = doc.blocks().to_vec();
                    let (again, _) = doc.apply_step(&inverse).expect("inverse applies");
                    prop_assert_eq!(doc.blocks(), &before[..], "inverse of {:?} did not restore", step);
                    doc.apply_step(&again).expect("inverse of the inverse applies");
                    prop_assert_eq!(doc.blocks(), &after[..], "redo of {:?} differs", step);
                }
            }
        }
    }

    #[test]
    fn transactions_apply_all_or_nothing(ops in prop::collection::vec(op(), 1..20), fail in any::<bool>()) {
        // Build a transaction from steps that succeed on a scratch copy.
        let mut scratch = sample();
        let original = scratch.clone();
        let start = original.start();
        let mut steps = Vec::new();
        let mut maps = Vec::new();
        for op in &ops {
            let step = step_for(&mut scratch, op);
            if let Ok((_, map)) = scratch.apply_step(&step) {
                steps.push(step);
                maps.push(map);
            }
        }
        let caret_after = lexi_core::Mapping(maps).map(start, Bias::After);
        prop_assert!(scratch.check_position(caret_after).is_ok());
        if fail {
            steps.push(Step::RemoveBlock { block: lexi_core::BlockId(u64::MAX) });
        }
        let tx = Transaction {
            steps,
            selection_before: Selection::caret(start),
            selection_after: Selection::caret(caret_after),
        };

        // A document accepts only block ids it handed out itself, so `doc` hands out
        // the same ids that `scratch` handed out while the steps were built.
        let mut doc = original.clone();
        let next_free = scratch.new_block_id();
        while doc.new_block_id() < next_free {}
        let original = doc.clone();
        match doc.apply(&tx) {
            Err(_) => {
                prop_assert!(fail);
                prop_assert_eq!(doc.blocks(), original.blocks());
            }
            Ok(applied) => {
                prop_assert!(!fail);
                prop_assert_eq!(doc.blocks(), scratch.blocks());
                doc.apply(&applied.inverse).expect("inverse transaction applies");
                prop_assert_eq!(doc.blocks(), original.blocks());
            }
        }
    }
}
