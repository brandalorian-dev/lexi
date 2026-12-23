//! The saved form (ADR-0010): what an edited block becomes before it is written.

use crate::block::{BlockContent, BlockKind};
use crate::marks::Run;

/// The block reduced to what Markdown can store, or `None` if nothing of it is
/// written (an empty paragraph or block quote).
///
/// In text blocks, spaces and tabs at the start and end, and on either side of a
/// line break, are removed, and several line breaks in a row become one. Links
/// whose target cannot be written in a wikilink lose the link but keep their
/// text; so do links with a backtick in the target if the block has more than one
/// such backtick, as two of them make a code span. Scene breaks and raw blocks are returned unchanged.
pub fn saved_form(content: &BlockContent) -> Option<BlockContent> {
    if !content.kind().is_text() {
        return Some(content.clone());
    }
    let text = content.text();
    let (out, map) = squeeze(text);
    if out.is_empty() && !matches!(content.kind(), BlockKind::Heading(_)) {
        return None;
    }
    let runs: Vec<Run> = content
        .runs()
        .iter()
        .map(|r| {
            let mut marks = r.marks.clone();
            if marks
                .link
                .as_deref()
                .is_some_and(|t| !link_target_is_writable(t))
            {
                marks.link = None;
            }
            Run::new(map[r.start], map[r.end], marks)
        })
        .filter(|r| r.start < r.end)
        .collect();
    let runs = without_code_spans(runs);
    let saved = BlockContent::new(content.kind(), out)
        .and_then(|c| c.with_runs(runs))
        .and_then(|c| c.with_align(content.align()));
    // The reduced block is always valid; keep the original rather than lose text
    // if that ever turns out wrong.
    Some(saved.unwrap_or_else(|_| content.clone()))
}

/// The runs without the links whose targets, written in one block, would make a code span.
fn without_code_spans(mut runs: Vec<Run>) -> Vec<Run> {
    let mut backticks = 0;
    let mut before: Option<&Run> = None;
    for run in &runs {
        // Runs next to each other with the same target are one link.
        let same = before.is_some_and(|b| b.end == run.start && b.marks.link == run.marks.link);
        if !same {
            let target = run.marks.link.as_deref().unwrap_or_default();
            backticks += target.matches('`').count();
        }
        before = Some(run);
    }
    if backticks > 1 {
        for run in &mut runs {
            run.marks.link.take_if(|t| t.contains('`'));
        }
    }
    runs
}

/// True when `target` can be written inside `[[…]]`: not empty, no `[`, `]`,
/// `|`, `\` or line break, and no space at either end.
pub fn link_target_is_writable(target: &str) -> bool {
    !target.is_empty()
        && !target.contains(['[', ']', '|', '\\', '\n', '\r'])
        && target.trim() == target
}

/// The text with its spaces squeezed (see [`saved_form`]), and for every byte
/// offset of the input the matching offset of the output.
fn squeeze(text: &str) -> (String, Vec<usize>) {
    let mut out = String::with_capacity(text.len());
    let mut map = vec![0; text.len() + 1];
    // Markdown takes a vertical tab and a form feed for spaces too.
    let is_space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}');
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = 0;
    while i < chars.len() {
        let (at, c) = chars[i];
        if !is_space(c) {
            for (k, slot) in map.iter_mut().enumerate().skip(at).take(c.len_utf8()) {
                *slot = out.len() + (k - at);
            }
            out.push(c);
            i += 1;
            continue;
        }
        // A run of spaces, tabs and line breaks.
        let mut j = i;
        while j < chars.len() && is_space(chars[j].1) {
            j += 1;
        }
        let at_edge = i == 0 || j == chars.len();
        let first_break = chars[i..j]
            .iter()
            .position(|&(_, c)| c == '\n')
            .map(|p| i + p);
        for &(k, c) in &chars[i..j] {
            match first_break {
                // Dropped: at either end of the text.
                _ if at_edge => map[k] = out.len(),
                // Up to the first break, which becomes the one break written.
                Some(b) if k <= chars[b].0 => map[k] = out.len(),
                // Dropped: after the break.
                Some(_) => map[k] = out.len() + 1,
                None => {
                    map[k] = out.len();
                    out.push(c);
                }
            }
        }
        if !at_edge && first_break.is_some() {
            out.push('\n');
        }
        i = j;
    }
    map[text.len()] = out.len();
    (out, map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::Align;
    use crate::marks::Marks;

    fn para(text: &str) -> BlockContent {
        BlockContent::paragraph(text).unwrap()
    }

    #[test]
    fn spaces_at_the_ends_and_around_breaks_go() {
        let saved = saved_form(&para(" \tone  two \n\n  three\n ")).unwrap();
        assert_eq!(saved.text(), "one  two\nthree");
    }

    #[test]
    fn other_spaces_stay() {
        let saved = saved_form(&para("\u{3000}本文\u{a0}")).unwrap();
        assert_eq!(saved.text(), "\u{3000}本文\u{a0}");
    }

    #[test]
    fn empty_paragraphs_and_quotes_go_but_headings_stay() {
        assert_eq!(saved_form(&para(" \n ")), None);
        assert_eq!(saved_form(&BlockContent::quote("").unwrap()), None);
        let heading = BlockContent::heading(2, "  ")
            .unwrap()
            .with_align(Align::Center)
            .unwrap();
        let saved = saved_form(&heading).unwrap();
        assert_eq!((saved.text(), saved.align()), ("", Align::Center));
    }

    #[test]
    fn runs_follow_the_text() {
        // "  a b\n\n c " with "b\n\n c" bold.
        let block = para("  a b\n\n c ")
            .with_runs(vec![Run::new(4, 9, Marks::bold())])
            .unwrap();
        let saved = saved_form(&block).unwrap();
        assert_eq!(saved.text(), "a b\nc");
        assert_eq!(saved.runs(), &[Run::new(2, 5, Marks::bold())]);
    }

    #[test]
    fn unwritable_links_lose_the_link_only() {
        let link = |t: &str| Marks {
            link: Some(t.into()),
            ..Marks::default()
        };
        let block = para("ab")
            .with_runs(vec![
                Run::new(0, 1, link("Good Name")),
                Run::new(1, 2, link("a|b")),
            ])
            .unwrap();
        let saved = saved_form(&block).unwrap();
        assert_eq!(saved.runs(), &[Run::new(0, 1, link("Good Name"))]);
    }
}
