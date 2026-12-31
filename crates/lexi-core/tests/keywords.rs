//! Properties of finding the words of the Compendium, for any words in any text.

use lexi_core::keywords::{Keyword, Keywords, Role};
use proptest::prelude::*;

/// Short texts of pieces that meet often, with letters that change their length in lower case.
fn text(pieces: usize) -> impl Strategy<Value = String> {
    let piece = prop::sample::select(vec![
        "Mara", "mara", "MARA", "Voss", "Red", "a", "İ", "ß", "é", "e\u{301}", "海", "美咲", " ",
        " ", "\u{a0}", "-", "-san", ",", ", ", "'", "\u{2019}", "s", ".", "😀",
    ]);
    prop::collection::vec(piece, 0..pieces).prop_map(|p| p.concat())
}

fn words() -> impl Strategy<Value = Vec<Keyword>> {
    let role = prop::sample::select(vec![
        Role::Name,
        Role::Name,
        Role::Within,
        Role::InFront,
        Role::Behind,
    ]);
    let word =
        (text(4), 0u32..3, role).prop_map(|(text, entry, role)| Keyword { text, entry, role });
    prop::collection::vec(word, 0..8)
}

proptest! {
    #[test]
    fn mentions_are_in_order_and_whole(words in words(), text in text(16)) {
        let keywords = Keywords::new(words.clone());
        let found = keywords.find(&text, None);
        let mut end = 0;
        for mention in &found {
            prop_assert!(mention.start >= end && mention.start < mention.end);
            // Panics if it would cut a character in two.
            prop_assert!(text[mention.start..mention.end].contains(char::is_alphanumeric));
            prop_assert!(mention.entries.is_sorted_by(|a, b| a < b) && !mention.entries.is_empty());
            end = mention.end;
            for entry in &mention.entries {
                let named = |w: &Keyword| w.entry == *entry && w.role == Role::Name;
                prop_assert!(words.iter().any(named), "{entry} has no name of its own");
            }
        }
        // The entry itself is only left out: nothing else is found instead.
        for own in 0..3 {
            let mut others = found.clone();
            for mention in &mut others {
                mention.entries.retain(|e| *e != own);
            }
            others.retain(|m| !m.entries.is_empty());
            prop_assert_eq!(keywords.find(&text, Some(own)), others);
        }
    }

    #[test]
    fn a_name_is_found_by_itself(word in text(5)) {
        let name = word.trim();
        let keywords = Keywords::new([Keyword {
            text: word.clone(),
            entry: 0,
            role: Role::Name,
        }]);
        let found = keywords.find(name, None);
        let is_name = name.contains(char::is_alphanumeric);
        prop_assert_eq!(keywords.is_empty(), !is_name);
        // Shorter if the same word stands in it twice, but always from where it begins.
        if is_name {
            prop_assert_eq!(found.first().map(|m| (m.start, m.end)), Some((0, name.len())));
        }
    }
}
