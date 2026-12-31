//! Finding text in a document (M2_PLAN section 3.9).

use std::borrow::Cow;

use crate::block::{Block, BlockId};
use crate::document::Document;

/// What to find.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    pub text: String,
    /// Tell capital and small letters apart.
    pub match_case: bool,
    /// Only where no letter or digit stands right before or after.
    pub whole_words: bool,
}

/// A place where the text was found, inside one block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Match {
    pub block: BlockId,
    pub start: usize,
    pub end: usize,
}

/// A query ready to be used on many blocks.
///
/// What a keyboard has also finds what the typing aids make of it: a straight quote finds
/// a curly one, `--` a dash, `...` an ellipsis and a space a no-break space. A curly quote
/// finds only itself.
#[derive(Debug)]
pub struct Finder {
    needle: String,
    whole_words: bool,
    fold: Fold,
}

impl Finder {
    pub fn new(query: &Query) -> Self {
        let fold = Fold::for_query(query);
        Self {
            needle: fold.apply(&query.text).text.into_owned(),
            whole_words: query.whole_words,
            fold,
        }
    }

    /// All matches in the document's text, in order. They do not overlap. Scene breaks
    /// and raw blocks are not searched, so replacing cannot touch what Lexi keeps as it is.
    pub fn find(&self, doc: &Document) -> Vec<Match> {
        doc.blocks().iter().flat_map(|b| self.find_in(b)).collect()
    }

    /// The matches in one block.
    pub fn find_in(&self, block: &Block) -> Vec<Match> {
        let mut found = Vec::new();
        if self.needle.is_empty() || !block.kind().is_text() {
            return found;
        }
        let text = block.text();
        let folded = self.fold.apply(text);
        let mut from = 0;
        while let Some(at) = folded.text[from..].find(&self.needle) {
            let (start, end) = (from + at, from + at + self.needle.len());
            let place = folded.original(start).zip(folded.original(end));
            let fits = |&(s, e): &(usize, usize)| {
                // An accent of its own after the match makes its last letter another one.
                !text[e..].starts_with(is_accent) && (!self.whole_words || stands_alone(text, s, e))
            };
            match place.filter(fits) {
                Some((s, e)) => {
                    found.push(Match {
                        block: block.id(),
                        start: s,
                        end: e,
                    });
                    from = end;
                }
                // The next one may start inside this one.
                None => {
                    from = start
                        + folded.text[start..]
                            .chars()
                            .next()
                            .map_or(1, char::len_utf8);
                }
            }
        }
        found
    }
}

/// Whether no word goes on across either end of `start..end`.
fn stands_alone(text: &str, start: usize, end: usize) -> bool {
    let inside = &text[start..end];
    let runs_on = |a: Option<char>, b: Option<char>| {
        a.is_some_and(is_word_character) && b.is_some_and(is_word_character)
    };
    !runs_on(text[..start].chars().next_back(), inside.chars().next())
        && !runs_on(inside.chars().next_back(), text[end..].chars().next())
}

/// Letters, digits and the accents that follow a letter. An apostrophe is none, so that
/// the whole word "Anna" is found in "Anna's".
pub(crate) fn is_word_character(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || is_accent(c)
}

/// A character that puts an accent on the one before it.
fn is_accent(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}')
}

/// Which characters count as the same.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Fold {
    pub case: bool,
    pub quotes: bool,
    pub dashes: bool,
    pub dots: bool,
    pub spaces: bool,
}

/// Text with characters that count as the same made equal.
pub(crate) struct Folded<'a> {
    pub text: Cow<'a, str>,
    /// For each byte of `text`, and its end, the offset in the original text, or `None`
    /// inside a character. Left out if the offsets are the same.
    offsets: Option<Vec<Option<usize>>>,
}

impl Folded<'_> {
    pub fn original(&self, offset: usize) -> Option<usize> {
        match &self.offsets {
            Some(offsets) => offsets[offset],
            None => Some(offset),
        }
    }
}

impl Fold {
    fn for_query(query: &Query) -> Self {
        let text = &query.text;
        Self {
            case: !query.match_case,
            quotes: text.contains(['\'', '"'])
                && !text.contains(['\u{2018}', '\u{2019}', '\u{201c}', '\u{201d}']),
            dashes: text.contains("--"),
            dots: text.contains("..."),
            spaces: text.contains(' ') && !text.contains('\u{a0}'),
        }
    }

    pub fn apply<'a>(&self, text: &'a str) -> Folded<'a> {
        if text.is_ascii() {
            let text = if self.case && text.bytes().any(|b| b.is_ascii_uppercase()) {
                Cow::Owned(text.to_ascii_lowercase())
            } else {
                Cow::Borrowed(text)
            };
            return Folded {
                text,
                offsets: None,
            };
        }
        let mut out = String::with_capacity(text.len());
        let mut offsets = Vec::with_capacity(text.len() + 1);
        for (i, c) in text.char_indices() {
            match c {
                '\u{2018}' | '\u{2019}' if self.quotes => out.push('\''),
                '\u{201c}' | '\u{201d}' if self.quotes => out.push('"'),
                '\u{2014}' if self.dashes => out.push_str("--"),
                '\u{2026}' if self.dots => out.push_str("..."),
                '\u{a0}' if self.spaces => out.push(' '),
                // The form of σ at the end of a word.
                'ς' if self.case => out.push('σ'),
                _ if self.case => out.extend(c.to_lowercase()),
                _ => out.push(c),
            }
            offsets.push(Some(i));
            offsets.resize(out.len(), None);
        }
        offsets.push(Some(text.len()));
        Folded {
            text: Cow::Owned(out),
            offsets: Some(offsets),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::BlockContent;

    fn found(text: &str, needle: &str, match_case: bool, whole_words: bool) -> Vec<String> {
        let doc = Document::from_contents(vec![BlockContent::paragraph(text).unwrap()]).unwrap();
        let query = Query {
            text: needle.into(),
            match_case,
            whole_words,
        };
        Finder::new(&query)
            .find(&doc)
            .iter()
            .map(|m| text[m.start..m.end].to_owned())
            .collect()
    }

    #[test]
    fn letters_match_in_either_case_unless_asked() {
        assert_eq!(
            found("The the THE", "the", false, false),
            ["The", "the", "THE"]
        );
        assert_eq!(found("The the THE", "the", true, false), ["the"]);
        assert_eq!(found("Élan élan", "ÉLAN", false, false), ["Élan", "élan"]);
        assert_eq!(found("ΟΔΟΣ οδος", "οδοσ", false, false), ["ΟΔΟΣ", "οδος"]);
        // A small letter that is longer than its capital, before and in the match.
        assert_eq!(found("İ ab İ", "ab", false, false), ["ab"]);
        assert_eq!(found("aİb", "aİb", false, false), ["aİb"]);
        assert!(found("İ", "i", false, false).is_empty());
        assert!(found("abc", "", false, false).is_empty());
    }

    #[test]
    fn whole_words_stand_alone() {
        assert_eq!(
            found("cat concat cats cat's (cat)", "cat", false, true).len(),
            3
        );
        assert_eq!(found("élan lan", "lan", false, true).len(), 1);
        assert_eq!(found("cafe\u{301} cafe", "cafe", false, true).len(), 1);
        // One that does not stand alone may overlap one that does.
        assert_eq!(found("ax x x", "x x", false, true), ["x x"]);
        // Signs at the ends need nothing around them.
        assert_eq!(found("no!yes", "!", false, true), ["!"]);
    }

    #[test]
    fn accents_count_however_they_are_stored() {
        assert_eq!(
            found("caf\u{e9} cafe\u{301} cafe", "cafe", false, false).len(),
            1
        );
        assert_eq!(
            found("cafe\u{301}s cafes", "cafe\u{301}", false, false),
            ["cafe\u{301}"]
        );
    }

    #[test]
    fn keyboard_characters_find_what_the_typing_aids_make() {
        assert_eq!(
            found("don’t don't", "don't", false, false),
            ["don’t", "don't"]
        );
        assert_eq!(found("“Hi” \"Hi\"", "\"hi\"", false, false).len(), 2);
        assert_eq!(found("don’t don't", "don’t", true, false), ["don’t"]);
        assert_eq!(
            found("wait… wait...", "wait...", false, false),
            ["wait…", "wait..."]
        );
        assert_eq!(found("a—b a--b a-b", "a--b", false, false), ["a—b", "a--b"]);
        assert_eq!(found("20\u{a0}nm 20 nm", "20 nm", false, false).len(), 2);
        // Not a part of one character.
        assert_eq!(found("no…", "...", false, false), ["…"]);
        assert!(found("no…", "o.", false, false).is_empty());
    }

    #[test]
    fn matches_do_not_overlap_and_stay_in_text_blocks() {
        assert_eq!(found("aaaa", "aa", false, false).len(), 2);
        let doc = Document::from_contents(vec![
            BlockContent::heading(1, "one").unwrap(),
            BlockContent::raw("- one").unwrap(),
            BlockContent::quote("two one").unwrap(),
        ])
        .unwrap();
        let query = Query {
            text: "one".into(),
            ..Query::default()
        };
        let at: Vec<_> = Finder::new(&query)
            .find(&doc)
            .iter()
            .map(|m| (doc.index_of(m.block), m.start, m.end))
            .collect();
        assert_eq!(at, [(Some(0), 0, 3), (Some(2), 4, 7)]);
    }
}
