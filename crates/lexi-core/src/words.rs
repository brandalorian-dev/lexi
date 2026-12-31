//! Counting words (M3_PLAN section 3.8).
//!
//! A word is text between spaces that has a letter or a digit. A long dash separates words
//! too, unlike in Word (owner's decision). Chinese and Japanese characters count one each.

use std::collections::HashMap;

use crate::{BlockId, BlockKind, Changes, Document, Selection};

/// How many words a text has.
pub fn count_words(text: &str) -> usize {
    let mut count = 0;
    let mut in_word = false;
    for c in text.chars() {
        if c.is_ascii() {
            if c.is_ascii_alphanumeric() {
                count += usize::from(!in_word);
                in_word = true;
            } else if c.is_ascii_whitespace() {
                in_word = false;
            }
        } else if c.is_whitespace() || matches!(c, '\u{2014}' | '\u{2015}') {
            in_word = false;
        } else if is_word_alone(c) {
            count += 1;
            in_word = false;
        } else if c.is_alphanumeric() {
            count += usize::from(!in_word);
            in_word = true;
        }
    }
    count
}

/// Whether a character counts as a word: Chinese characters and Japanese syllables, which
/// are written without spaces.
pub(crate) fn is_word_alone(c: char) -> bool {
    matches!(c,
        '\u{3005}'..='\u{3007}'
        | '\u{3041}'..='\u{3096}'
        | '\u{309d}'..='\u{309f}'
        | '\u{30a1}'..='\u{30fa}'
        | '\u{30fc}'..='\u{30ff}'
        | '\u{31f0}'..='\u{31ff}'
        | '\u{3400}'..='\u{4dbf}'
        | '\u{4e00}'..='\u{9fff}'
        | '\u{f900}'..='\u{faff}'
        | '\u{ff66}'..='\u{ff9d}'
        | '\u{20000}'..='\u{3fffd}')
}

/// Whether the words of a block count. Those kept as they are (lists, tables, code) do not.
fn counts(kind: BlockKind) -> bool {
    kind.is_text()
}

/// The words of a document, kept for each block, so that an edit counts only what it changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WordCount {
    blocks: HashMap<BlockId, usize>,
    total: usize,
}

impl WordCount {
    pub fn new(doc: &Document) -> Self {
        let mut count = Self::default();
        for block in doc.blocks() {
            count.update(doc, block.id());
        }
        count
    }

    /// Follows the changes of the document.
    pub fn follow(&mut self, doc: &Document, changes: &Changes) {
        for id in changes.removed.iter().chain(&changes.updated) {
            self.update(doc, *id);
        }
    }

    fn update(&mut self, doc: &Document, id: BlockId) {
        self.total -= self.blocks.remove(&id).unwrap_or(0);
        if let Some(block) = doc.block(id).filter(|b| counts(b.kind())) {
            let words = count_words(block.text());
            self.blocks.insert(id, words);
            self.total += words;
        }
    }

    pub fn total(&self) -> usize {
        self.total
    }

    /// The words in the selected text; `None` if no text is selected.
    pub fn selected(&self, doc: &Document, selection: Selection) -> Option<usize> {
        let (from, to) = doc.selection_range(selection).ok()?;
        if from == to {
            return None;
        }
        let (first, last) = (doc.index_of(from.block)?, doc.index_of(to.block)?);
        let words = doc.blocks()[first..=last].iter().map(|block| {
            if !counts(block.kind()) {
                return 0;
            }
            let text = block.text();
            let start = if block.id() == from.block {
                from.offset
            } else {
                0
            };
            let end = if block.id() == to.block {
                to.offset
            } else {
                text.len()
            };
            if start == 0 && end == text.len() {
                self.blocks.get(&block.id()).copied().unwrap_or(0)
            } else {
                count_words(&text[start..end])
            }
        });
        Some(words.sum())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Position;

    #[test]
    fn counts_what_a_reader_calls_words() {
        for (text, words) in [
            ("", 0),
            ("  \t ", 0),
            ("One", 1),
            (" One  two\nthree ", 3),
            ("Well-known, don\u{2019}t \u{2018}tis", 3),
            ("wait\u{2014}what \u{2014} no\u{2014}", 3),
            ("1914\u{2013}1918 a\u{2013}b", 2),
            ("* - ... \u{2026} &", 0),
            ("3.14 is \u{a3}5", 3),
            ("two\u{a0}words", 2),
            ("\u{c9}t\u{e9} \u{431}\u{435}\u{433} na\u{ef}ve", 3),
            // Chinese and Japanese: one per character, without the punctuation.
            (
                "\u{543e}\u{8f29}\u{306f}\u{732b}\u{3067}\u{3042}\u{308b}\u{3002}",
                7,
            ),
            ("\u{30b3}\u{30fc}\u{30d2}\u{30fc}", 4),
            ("Lexi\u{306f}app", 3),
            // Korean has spaces.
            ("\u{b098}\u{b294} \u{ace0}\u{c591}\u{c774}", 2),
            // An emoji is no word.
            ("\u{1f600} ok", 1),
        ] {
            assert_eq!(count_words(text), words, "{text:?}");
        }
    }

    #[test]
    fn counts_the_selection_but_not_raw_blocks() {
        let doc =
            crate::markdown::read("One two three\n\n- a list\n\n***\n\n# Four five\n").document;
        let count = WordCount::new(&doc);
        assert_eq!(count.total(), 5);
        let ids: Vec<BlockId> = doc.blocks().iter().map(|b| b.id()).collect();
        let selected = |a: (usize, usize), b: (usize, usize)| {
            let at = |(i, offset): (usize, usize)| Position::new(ids[i], offset);
            count.selected(&doc, Selection::new(at(a), at(b)))
        };
        assert_eq!(selected((0, 3), (0, 3)), None);
        assert_eq!(selected((0, 0), (3, 9)), Some(5));
        // Backwards, and from the middle of a word.
        assert_eq!(selected((3, 4), (0, 5)), Some(3));
        assert_eq!(selected((0, 3), (0, 4)), Some(0));
    }
}
