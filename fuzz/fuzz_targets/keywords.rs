//! Whatever is in a text and whatever the entries are called, the names found in it are whole
//! characters, in order, apart from each other and from links, and each has a name in it
//! (M4_PLAN section 3.8). That the right ones are found is for the property tests, which
//! compare with a slow version.
#![no_main]

use lexi_core::keywords::{Keyword, Keywords, Mention, Role};
use lexi_core::markdown::read;
use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;

#[derive(Arbitrary, Debug)]
struct Word<'a> {
    text: &'a str,
    entry: u8,
    role: u8,
}

#[derive(Arbitrary, Debug)]
struct Input<'a> {
    words: [Word<'a>; 4],
    /// Words that are in the text too, by their number there.
    known: [(u8, u8, u8); 4],
    own: u8,
    text: &'a str,
}

fn role(number: u8) -> Role {
    [Role::Name, Role::InFront, Role::Within, Role::Behind][usize::from(number % 4)]
}

fn check(text: &str, found: &[Mention], own: Option<u32>, words: &[Keyword]) {
    let mut last = 0;
    for m in found {
        assert!(last <= m.start && m.start < m.end, "{found:?}");
        last = m.end;
        // It panics between the bytes of a character.
        let said = &text[m.start..m.end];
        assert!(said.contains(char::is_alphanumeric), "{said:?}");
        assert!(m.entries.is_sorted_by(|a, b| a < b), "{found:?}");
        assert!(!m.entries.is_empty());
        for entry in &m.entries {
            assert_ne!(Some(*entry), own);
            let is_named = |w: &Keyword| w.entry == *entry && w.role == Role::Name;
            assert!(words.iter().any(is_named), "{said:?} has no name");
        }
    }
}

fuzz_target!(|input: Input| {
    let there: Vec<&str> = input.text.split_whitespace().collect();
    let known = input.known.iter().filter_map(|&(at, entry, kind)| {
        let text = there.get(usize::from(at) % there.len().max(1))?;
        Some((*text, entry, kind))
    });
    let all = input.words.iter().map(|w| (w.text, w.entry, w.role));
    let words: Vec<Keyword> = all
        .chain(known)
        .map(|(text, entry, kind)| Keyword {
            text: text.to_owned(),
            entry: u32::from(entry % 4),
            role: role(kind),
        })
        .collect();
    let keywords = Keywords::new(words.iter().cloned());
    let own = (input.own < 4).then(|| u32::from(input.own));
    check(input.text, &keywords.find(input.text, own), own, &words);

    for block in read(input.text).document.blocks() {
        let found = keywords.find_in(block, own);
        check(block.text(), &found, own, &words);
        for link in block.runs().iter().filter(|r| r.marks.is_link()) {
            for m in &found {
                assert!(m.end <= link.start || link.end <= m.start, "in a link");
            }
        }
    }
});
