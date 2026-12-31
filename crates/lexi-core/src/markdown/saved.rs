//! The saved form (ADR-0010): what an edited block becomes before it is written.

use crate::block::{BlockContent, BlockKind};
use crate::error::ModelError;
use crate::marks::Run;

/// The block reduced to what Markdown can store.
///
/// In text blocks, spaces and tabs at the start and end, and on either side of a
/// line break, are removed, and several line breaks in a row become one. Links
/// whose target cannot be written in a wikilink lose the link but keep their
/// text, and so do links to a web address that have no words or cannot be written. A
/// paragraph or block quote that is only [`BLANK`] is an empty one. Scene breaks and raw
/// blocks are returned unchanged.
pub fn saved_form(content: &BlockContent) -> BlockContent {
    if !content.kind().is_text() {
        return content.clone();
    }
    let text = content.text();
    let (out, map) = squeeze(text);
    if is_blank(content.kind(), &out) {
        return BlockContent::new(content.kind(), "")
            .and_then(|c| c.with_format(content.format().clone()))
            .unwrap_or_else(|_| content.clone());
    }
    let runs = content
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
            marks.web.take_if(|to| !to.is_writable());
            Run::new(map[r.start], map[r.end], marks)
        })
        .collect();
    let saved = BlockContent::new(content.kind(), out)
        .and_then(|c| c.with_runs(runs))
        .and_then(without_wordless)
        .and_then(|c| c.with_format(content.format().clone()));
    // The reduced block is always valid; keep the original rather than lose text
    // if that ever turns out wrong.
    saved.unwrap_or_else(|_| content.clone())
}

/// Whether nothing of these words of a link would show.
pub(super) fn is_wordless(words: &str) -> bool {
    words.trim().is_empty()
}

/// The block without links to web addresses that have no words.
fn without_wordless(content: BlockContent) -> Result<BlockContent, ModelError> {
    let mut runs = content.runs().to_vec();
    let mut dropped = false;
    for link in runs.chunk_by_mut(|a, b| a.end == b.start && a.marks.web == b.marks.web) {
        let words = &content.text()[link[0].start..link[link.len() - 1].end];
        if link[0].marks.web.is_some() && is_wordless(words) {
            link.iter_mut().for_each(|run| run.marks.web = None);
            dropped = true;
        }
    }
    if dropped {
        content.with_runs(runs)
    } else {
        Ok(content)
    }
}

/// The text of an empty paragraph in a file (ADR-0013), written `&nbsp;`: Markdown has no
/// empty paragraphs, but it has ones that hold only a no-break space.
pub(super) const BLANK: &str = "\u{a0}";

/// Whether a block with this text is written as an empty paragraph, and read as one.
pub(super) fn is_blank(kind: BlockKind, text: &str) -> bool {
    kind.is_text() && !matches!(kind, BlockKind::Heading(_)) && (text.is_empty() || text == BLANK)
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
    use crate::marks::Web;

    fn para(text: &str) -> BlockContent {
        BlockContent::paragraph(text).unwrap()
    }

    #[test]
    fn spaces_at_the_ends_and_around_breaks_go() {
        let saved = saved_form(&para(" \tone  two \n\n  three\n "));
        assert_eq!(saved.text(), "one  two\nthree");
    }

    #[test]
    fn other_spaces_stay() {
        let saved = saved_form(&para("\u{3000}本文\u{a0}"));
        assert_eq!(saved.text(), "\u{3000}本文\u{a0}");
    }

    #[test]
    fn empty_blocks_stay() {
        assert_eq!(saved_form(&para(" \n ")), para(""));
        let quote = |text| BlockContent::quote(text).unwrap();
        assert_eq!(saved_form(&quote("")), quote(""));
        // A no-break space alone could not be told from an empty paragraph.
        let bold = |text: &str| {
            let run = Run::new(0, text.len(), Marks::bold());
            para(text).with_runs(vec![run]).unwrap()
        };
        assert_eq!(saved_form(&bold("\u{a0}")), para(""));
        assert_eq!(saved_form(&bold("\u{a0}\u{a0}")), bold("\u{a0}\u{a0}"));
        let heading = BlockContent::heading(2, "  ")
            .unwrap()
            .with_align(Align::Center)
            .unwrap();
        let saved = saved_form(&heading);
        assert_eq!((saved.text(), saved.align()), ("", Align::Center));
    }

    #[test]
    fn runs_follow_the_text() {
        // "  a b\n\n c " with "b\n\n c" bold.
        let block = para("  a b\n\n c ")
            .with_runs(vec![Run::new(4, 9, Marks::bold())])
            .unwrap();
        let saved = saved_form(&block);
        assert_eq!(saved.text(), "a b\nc");
        assert_eq!(saved.runs(), &[Run::new(2, 5, Marks::bold())]);
    }

    #[test]
    fn links_to_the_web_need_words_and_an_address() {
        let web = |address: &str| Marks {
            web: Some(Web {
                address: address.into(),
                title: String::new(),
            }),
            ..Marks::default()
        };
        let good = Run::new(4, 5, web("https://a"));
        let block = para("a \u{a0}b").with_runs(vec![
            Run::new(0, 1, web("a.md")),
            Run::new(1, 4, web("https://a")),
            good.clone(),
        ]);
        // The spaces belong to the link that has a word.
        let runs = [Run::new(1, 5, web("https://a"))];
        assert_eq!(saved_form(&block.unwrap()).runs(), runs);
        let alone = vec![Run::new(1, 4, web("https://b")), good.clone()];
        let block = para("a \u{a0}b").with_runs(alone).unwrap();
        assert_eq!(saved_form(&block).runs(), [good]);
        // Only the link goes, and not the other formatting with it.
        let odd = Marks {
            bold: true,
            ..web("https://a\0")
        };
        let block = para("a").with_runs(vec![Run::new(0, 1, odd)]).unwrap();
        let runs = [Run::new(0, 1, Marks::bold())];
        assert_eq!(saved_form(&block).runs(), runs);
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
        let saved = saved_form(&block);
        assert_eq!(saved.runs(), &[Run::new(0, 1, link("Good Name"))]);
    }
}
