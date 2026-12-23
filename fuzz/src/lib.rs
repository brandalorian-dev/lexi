//! Checks that several fuzz targets share. They are the guarantees of ADR-0010.

use lexi_core::markdown::{Source, read, saved_form, write};
use lexi_core::{BlockContent, BlockKind, Document};

/// A block, or a run of raw blocks in a row as their text without spaces: two raw blocks
/// that come together may read back as one, and one that ran to the end of the file may
/// gain a closing line (ADR-0010).
#[derive(Debug, PartialEq)]
enum Unit {
    Block(BlockContent),
    Raw(String),
}

fn units(blocks: &[BlockContent]) -> Vec<Unit> {
    let mut units: Vec<Unit> = Vec::new();
    for b in blocks {
        if b.kind() != BlockKind::Raw {
            units.push(Unit::Block(without_risky_links(b)));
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

/// A link whose target can start a code span or HTML is dropped where it would, so it is
/// left out of the comparison.
fn without_risky_links(block: &BlockContent) -> BlockContent {
    let mut runs = block.runs().to_vec();
    for run in &mut runs {
        run.marks.link.take_if(|t| t.contains(['`', '<']));
    }
    block.clone().with_runs(runs).unwrap()
}

fn is_subsequence(part: &str, whole: &str) -> bool {
    let mut rest = whole.chars();
    part.chars().all(|c| rest.any(|w| w == c))
}

/// Saves `doc` and reads it again: every block that is still as in `original` must be as
/// it was, and every other one in its saved form. Returns the saved text.
pub fn assert_reads_back(doc: &Document, source: &Source, original: Option<&Document>) -> String {
    let saved = write(doc, source);
    let back = read(&saved).document;
    let mut expected: Vec<BlockContent> = doc
        .blocks()
        .iter()
        .filter_map(|b| match original.and_then(|o| o.block(b.id())) {
            Some(o) if o.content() == b.content() && !b.text().is_empty() => {
                Some(b.content().clone())
            }
            _ => saved_form(b.content()),
        })
        .collect();
    if expected.is_empty() {
        expected.push(BlockContent::paragraph("").unwrap());
    }
    let (got, expected) = (units(&back.contents()), units(&expected));
    let same = |g: &Unit, e: &Unit| match (g, e) {
        (Unit::Raw(g), Unit::Raw(e)) => is_subsequence(e, g),
        _ => g == e,
    };
    if got.len() != expected.len() || !got.iter().zip(&expected).all(|(g, e)| same(g, e)) {
        panic!("saved as {saved:?}\n     got {got:?}\nexpected {expected:?}");
    }
    saved
}
