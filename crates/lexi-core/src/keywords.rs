//! The names and keywords of the Compendium in a text (M4_PLAN section 3.8,
//! `docs/profiles/character.md` section 3.5).

use std::collections::HashMap;
use std::ops::Range;

use aho_corasick::{AhoCorasick, MatchKind};

use crate::block::Block;
use crate::find::{Fold, is_word_character};
use crate::words::is_word_alone;

/// How a word leads to its entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    /// Only in front of a name, such as "Captain".
    InFront,
    /// Only next to a name, such as a middle name.
    Within,
    /// By itself.
    Name,
    /// Only behind a name, such as "Jr." or "-san".
    Behind,
}

impl Role {
    /// Parts of one mention come in this order.
    fn place(self) -> u8 {
        match self {
            Self::InFront => 0,
            Self::Within | Self::Name => 1,
            Self::Behind => 2,
        }
    }
}

/// A word that leads to an entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keyword {
    pub text: String,
    /// The number of the entry.
    pub entry: u32,
    pub role: Role,
}

/// A place in a text that names one or more entries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mention {
    pub start: usize,
    pub end: usize,
    /// In order, each once.
    pub entries: Vec<u32>,
}

/// Which characters count as the same. The capitals are looked at afterwards.
const LOOSE: Fold = Fold {
    case: true,
    quotes: true,
    dashes: false,
    dots: false,
    spaces: true,
};

/// The keywords, ready to be looked for in many texts.
#[derive(Debug, Default)]
pub struct Keywords {
    /// `None` if there are no words.
    machine: Option<AhoCorasick>,
    /// For each of its patterns the words that are the same but for capitals.
    words: Vec<Vec<Keyword>>,
}

/// A word that was found, for one entry.
#[derive(Clone, Copy)]
struct Part {
    start: usize,
    end: usize,
    role: Role,
    /// The number of its pattern: the same word twice is two mentions.
    word: usize,
}

impl Keywords {
    pub fn new(words: impl IntoIterator<Item = Keyword>) -> Self {
        let mut patterns: Vec<String> = Vec::new();
        let mut places: HashMap<String, usize> = HashMap::new();
        let mut same: Vec<Vec<Keyword>> = Vec::new();
        for mut word in words {
            word.text = word.text.trim().to_owned();
            // Signs alone would be found everywhere.
            if !word.text.contains(char::is_alphanumeric) {
                continue;
            }
            let pattern = LOOSE.apply(&word.text).text.into_owned();
            let at = *places.entry(pattern).or_insert_with_key(|pattern| {
                patterns.push(pattern.clone());
                same.push(Vec::new());
                patterns.len() - 1
            });
            if !same[at].contains(&word) {
                same[at].push(word);
            }
        }
        let builder = AhoCorasick::builder()
            .match_kind(MatchKind::Standard)
            .build(&patterns);
        // It fails only for more words than 32 bits can count.
        let machine = builder.ok().filter(|_| !patterns.is_empty());
        Self {
            machine,
            words: same,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.machine.is_none()
    }

    /// The mentions in the text of a block, except in its links. `own` is the entry that the
    /// text belongs to, whose names do not count there.
    pub fn find_in(&self, block: &Block, own: Option<u32>) -> Vec<Mention> {
        if self.is_empty() || !block.kind().is_text() {
            return Vec::new();
        }
        let links = block.runs().iter().filter(|run| run.marks.is_link());
        let links: Vec<_> = links.map(|run| run.start..run.end).collect();
        self.find_outside(block.text(), own, &links)
    }

    /// The mentions in a text, in order. They do not overlap: the first one counts, and of
    /// those that begin together the longest.
    pub fn find(&self, text: &str, own: Option<u32>) -> Vec<Mention> {
        self.find_outside(text, own, &[])
    }

    /// The same without what touches these parts, so that a shorter word next to one counts.
    fn find_outside(&self, text: &str, own: Option<u32>, but: &[Range<usize>]) -> Vec<Mention> {
        let mut whole = self.wholes(text, but);
        whole.sort_unstable_by(|(a, x), (b, y)| {
            (a.0.cmp(&b.0))
                .then_with(|| b.1.cmp(&a.1))
                .then_with(|| x.cmp(y))
        });
        whole.dedup();
        let mut all: Vec<Mention> = Vec::new();
        for ((start, end), entry) in whole {
            match all.last_mut() {
                Some(last) if (last.start, last.end) == (start, end) => last.entries.push(entry),
                Some(last) if start < last.end => {}
                _ => all.push(Mention {
                    start,
                    end,
                    entries: vec![entry],
                }),
            }
        }
        // Only now: another entry with a part of the name is not meant either.
        for mention in &mut all {
            mention.entries.retain(|e| Some(*e) != own);
        }
        all.retain(|m| !m.entries.is_empty());
        all
    }

    /// The longest mention of each entry from each place where one begins.
    fn wholes(&self, text: &str, but: &[Range<usize>]) -> Vec<((usize, usize), u32)> {
        let Some(machine) = &self.machine else {
            return Vec::new();
        };
        let folded = LOOSE.apply(text);
        let mut parts: HashMap<u32, Vec<Part>> = HashMap::new();
        for m in machine.find_overlapping_iter(&*folded.text) {
            let place = folded.original(m.start()).zip(folded.original(m.end()));
            let Some((start, end)) = place.filter(|&(s, e)| stands_alone(text, s, e)) else {
                continue;
            };
            // They are in order.
            let next = but.partition_point(|part| part.end <= start);
            if but.get(next).is_some_and(|part| part.start < end) {
                continue;
            }
            let number = m.pattern().as_usize();
            for word in &self.words[number] {
                if fits_case(&word.text, &text[start..end]) {
                    let role = word.role;
                    let parts = parts.entry(word.entry).or_default();
                    parts.push(Part {
                        start,
                        end,
                        role,
                        word: number,
                    });
                }
            }
        }
        let mut all = Vec::new();
        for (entry, mut parts) in parts {
            parts.sort_unstable_by_key(|p| p.start);
            all.extend(joined(text, &parts).map(|whole| (whole, entry)));
        }
        all
    }
}

/// The longest mention from each of these parts on, which are in order: a name, with what
/// stands before and behind it.
fn joined(text: &str, parts: &[Part]) -> impl Iterator<Item = (usize, usize)> {
    // For each part the furthest end from there on, and that with a name on the way.
    let mut ends: Vec<(usize, Option<usize>)> = vec![(0, None); parts.len()];
    for (i, part) in parts.iter().enumerate().rev() {
        let (mut any, mut named) = (part.end, None);
        for at in next_places(text, part.end).into_iter().flatten() {
            let first = parts.partition_point(|p| p.start < at.start);
            let next = parts[first..].iter().take_while(|p| p.start == at.start);
            for (j, next) in next.enumerate() {
                let is_next = next.role.place() >= part.role.place()
                    && next.word != part.word
                    && (next.role == Role::Behind || !at.only_behind);
                if is_next {
                    let (next_any, next_named) = ends[first + j];
                    any = any.max(next_any);
                    named = named.max(next_named);
                }
            }
        }
        if part.role == Role::Name {
            named = Some(any);
        }
        ends[i] = (any, named);
    }
    let all: Vec<_> = parts
        .iter()
        .zip(ends)
        .filter_map(|(part, (_, named))| Some((part.start, named?)))
        .collect();
    all.into_iter()
}

/// Where the next part of a mention can begin.
struct Place {
    start: usize,
    /// Only for what stands behind a name.
    only_behind: bool,
}

/// After a space, or for what stands behind a name also after a comma or directly, as in
/// "Mara-san".
fn next_places(text: &str, end: usize) -> [Option<Place>; 3] {
    let after = |sign: &str| {
        let rest = text[end..].strip_prefix(sign)?;
        let space = rest.strip_prefix([' ', '\u{a0}'])?;
        Some(text.len() - space.len())
    };
    let place = |only_behind| move |start| Place { start, only_behind };
    [
        after("").map(place(false)),
        after(",").map(place(true)),
        text[end..].starts_with('-').then_some(end).map(place(true)),
    ]
}

/// Whether no word goes on across either end. Chinese and Japanese have no spaces, so there
/// any place will do.
fn stands_alone(text: &str, start: usize, end: usize) -> bool {
    let inside = &text[start..end];
    let runs_on = |a: Option<char>, b: Option<char>| {
        let is_part = |c: char| is_word_character(c) && !is_word_alone(c);
        a.is_some_and(is_part) && b.is_some_and(is_part)
    };
    let is_open = |c: char| !matches!(c, '\u{300}'..='\u{36f}');
    !runs_on(text[..start].chars().next_back(), inside.chars().next())
        && !runs_on(inside.chars().next_back(), text[end..].chars().next())
        && text[end..].chars().next().is_none_or(is_open)
}

/// Whether a word with these capitals is meant (owner's decision): one without any is found in
/// any form, another one only so, or all in capitals. At the start of a sentence the first
/// letter can be one.
fn fits_case(word: &str, found: &str) -> bool {
    if !word.contains(char::is_uppercase) || !found.contains(char::is_lowercase) {
        return true;
    }
    // The two are the same but for capitals, quotes and spaces.
    let exact = Fold {
        case: false,
        ..LOOSE
    };
    let (word, found) = (exact.apply(word).text, exact.apply(found).text);
    let (mut a, mut b) = (word.chars(), found.chars());
    let (Some(first), Some(shown)) = (a.next(), b.next()) else {
        return false;
    };
    let is_first = first == shown || first.to_uppercase().eq([shown]);
    is_first && a.as_str() == b.as_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(all: &[(&str, u32, Role)]) -> Keywords {
        Keywords::new(all.iter().map(|&(text, entry, role)| Keyword {
            text: text.to_owned(),
            entry,
            role,
        }))
    }

    fn found(keywords: &Keywords, text: &str) -> Vec<String> {
        let show = |m: Mention| {
            let entries: Vec<String> = m.entries.iter().map(u32::to_string).collect();
            format!("{}={}", &text[m.start..m.end], entries.join("+"))
        };
        keywords.find(text, None).into_iter().map(show).collect()
    }

    use Role::{Behind, InFront, Name, Within};

    /// The example in `docs/profiles/character.md`, with a brother.
    fn mara() -> Keywords {
        words(&[
            ("Mara Voss", 1, Name),
            ("Mara", 1, Name),
            ("Anne", 1, Within),
            ("Voss", 1, Name),
            ("Red", 1, Name),
            ("Captain", 1, InFront),
            ("Lady", 1, InFront),
            ("-san", 1, Behind),
            ("PhD", 1, Behind),
            ("Tom", 2, Name),
            ("Voss", 2, Name),
        ])
    }

    #[test]
    fn a_title_counts_only_with_a_name() {
        let mara = mara();
        for (text, all) in [
            ("Mara, Red and Tom", &["Mara=1", "Red=1", "Tom=2"][..]),
            ("Mara Voss saw", &["Mara Voss=1"]),
            (
                "Captain Voss, Captain Mara Voss",
                &["Captain Voss=1", "Captain Mara Voss=1"],
            ),
            ("Captain Lady Mara", &["Captain Lady Mara=1"]),
            ("The Captain said nothing. Voss", &["Voss=1+2"]),
            ("Mara Captain", &["Mara=1"]),
            ("Mara Anne Voss, PhD", &["Mara Anne Voss, PhD=1"]),
            ("Anne Voss, Anne", &["Anne Voss=1"]),
            ("Mara-san, Tom-san, -san", &["Mara-san=1", "Tom=2"]),
            (
                "Tom Voss, Mara, Voss",
                &["Tom Voss=2", "Mara=1", "Voss=1+2"],
            ),
            (
                "Captain\u{a0}Voss  Mara",
                &["Captain\u{a0}Voss=1", "Mara=1"],
            ),
            (
                "Mara's, Mara’s, Marans, Red-haired",
                &["Mara=1", "Mara=1", "Red=1"],
            ),
        ] {
            assert_eq!(found(&mara, text), all, "{text}");
        }
    }

    #[test]
    fn its_own_names_do_not_count_in_the_text_of_an_entry() {
        let mara = mara();
        let of_tom = |text| -> Vec<(usize, Vec<u32>)> {
            let found = mara.find(text, Some(2)).into_iter();
            found.map(|m| (m.start, m.entries)).collect()
        };
        assert_eq!(of_tom("Tom Voss and Voss"), [(13, vec![1])]);
    }

    #[test]
    fn capitals_matter_if_the_word_has_one() {
        let all = words(&[
            ("Hope", 1, Name),
            ("lighthouse", 2, Name),
            ("the Queen", 3, Name),
            ("McKay", 4, Name),
        ]);
        assert_eq!(found(&all, "Hope hope HOPE hOpe"), ["Hope=1", "HOPE=1"]);
        assert_eq!(
            found(&all, "lighthouse Lighthouse LIGHTHOUSE"),
            ["lighthouse=2", "Lighthouse=2", "LIGHTHOUSE=2"]
        );
        assert_eq!(
            found(&all, "The Queen, the Queen, the queen"),
            ["The Queen=3", "the Queen=3"]
        );
        assert_eq!(found(&all, "McKay Mckay MCKAY"), ["McKay=4", "MCKAY=4"]);
    }

    #[test]
    fn the_longest_word_wins() {
        let all = words(&[
            ("Harbour", 1, Name),
            ("Harbour Guild", 2, Name),
            ("Guild of Salt", 3, Name),
            ("Old Harbour", 4, Name),
        ]);
        assert_eq!(
            found(&all, "Harbour Guild, Harbour, Old Harbour Guild of Salt"),
            [
                "Harbour Guild=2",
                "Harbour=1",
                "Old Harbour=4",
                "Guild of Salt=3"
            ]
        );
    }

    #[test]
    fn a_link_does_not_take_the_word_next_to_it() {
        let all = words(&[
            ("Mara", 1, Name),
            ("Voss", 1, Name),
            ("Harbour", 2, Name),
            ("Harbour Guild", 3, Name),
        ]);
        let text = "Mara [[Voss]] of the Harbour [[X|Guild]], and Mara Voss.\n";
        let document = crate::markdown::read(text).document;
        let block = &document.blocks()[0];
        let found = all.find_in(block, None);
        let shown: Vec<_> = found
            .iter()
            .map(|m| (&block.text()[m.start..m.end], &*m.entries))
            .collect();
        let expected: [(&str, &[u32]); 3] =
            [("Mara", &[1]), ("Harbour", &[2]), ("Mara Voss", &[1])];
        assert_eq!(shown, expected);
    }

    #[test]
    fn signs_and_other_scripts() {
        let all = words(&[
            ("O'Brien", 1, Name),
            ("Élan", 2, Name),
            ("海", 3, Name),
            ("...", 4, Name),
            ("  ", 5, Name),
            ("Dr.", 1, InFront),
        ]);
        assert_eq!(found(&all, "O’Brien O'Brien"), ["O’Brien=1", "O'Brien=1"]);
        assert_eq!(found(&all, "Dr. O’Brien... Dr."), ["Dr. O’Brien=1"]);
        assert_eq!(found(&all, "ÉLAN Élans Élan"), ["ÉLAN=2", "Élan=2"]);
        assert_eq!(found(&all, "深い海です"), ["海=3"]);
        assert!(words(&[]).is_empty() && found(&words(&[]), "a").is_empty());
    }
}
