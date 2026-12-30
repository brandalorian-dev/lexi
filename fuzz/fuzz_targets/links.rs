//! Whatever is in a file, letting its links lead elsewhere changes only where they lead
//! (ADR-0018).
#![no_main]

use lexi_core::markdown::{links, read, with_links, with_rework, with_targets};
use lexi_core::{BlockKind, Editor, LinkWords, Relink, Rework, link_name};
use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;

#[derive(Arbitrary, Debug)]
struct Input<'a> {
    /// Which links change, by their place.
    chosen: u8,
    /// Their links go, or show other words.
    removes: bool,
    target: &'a str,
    text: &'a str,
}

fuzz_target!(|input: Input| {
    let text = input.text;
    let found = links(text);
    for link in &found {
        assert_eq!(text[link.range.clone()], link.target);
    }
    // All links with one of these targets.
    let chosen: Vec<&str> = found
        .iter()
        .enumerate()
        .filter(|(i, _)| input.chosen >> (i % 8) & 1 == 1)
        .map(|(_, link)| &*link.target)
        .collect();
    let change = |t: &str| chosen.contains(&t).then(|| input.target.to_owned());
    let (written, failed) = with_targets(text, change);
    let new = links(&written);
    assert_eq!(new.len(), found.len(), "{written}");
    let mut stayed = 0;
    for (old, new) in found.iter().zip(&new) {
        let wanted = change(&old.target).unwrap_or_else(|| old.target.clone());
        if new.target != wanted {
            assert_eq!(new.target, old.target, "{written}");
            stayed += 1;
        }
        assert_eq!(new.embed, old.embed);
    }
    assert_eq!(stayed, failed, "{written}");
    let (old, new) = (read(text), read(&written));
    assert_eq!(old.source.header(), new.source.header());
    assert_eq!(old.document.len(), new.document.len(), "{written}");
    for (a, b) in old.document.blocks().iter().zip(new.document.blocks()) {
        assert_eq!(a.kind(), b.kind(), "{written}");
        assert_eq!(a.format(), b.format());
        if a.kind() != BlockKind::Raw {
            assert_eq!(a.text(), b.text(), "{written}");
        }
    }

    // The same for links that go, or show the target as their words.
    let words = if input.removes {
        LinkWords::Remove
    } else {
        let words = found.iter().map(|l| (l.words.clone(), "z z".to_owned()));
        LinkWords::Say(words.collect())
    };
    let mut rework = Rework::default();
    rework.add(chosen.iter().map(|t| link_name(t).0.to_string()), words);
    let (written, failed) = with_rework(text, &rework);
    let mut editor = Editor::new(old.document.clone());
    let done = editor.rework(&rework);
    if failed == 0 {
        done.unwrap();
        let new = read(&written).document;
        assert!(
            editor.document().same_content(&new),
            "{written:?}\n{:?}\n{new:?}",
            editor.document()
        );
    }

    // An open document whose links follow says the same as the file that is written, with a
    // target as Lexi makes them: the name of a file.
    if link_name(input.target) != (input.target.to_owned(), String::new())
        || input
            .target
            .contains(|c: char| c.is_control() || "[]|\\".contains(c))
    {
        return;
    }
    let to: Relink = chosen
        .iter()
        .map(|t| (link_name(t).0.to_string(), input.target.to_owned()))
        .collect();
    let mut editor = Editor::new(old.document);
    editor.follow_links(&to);
    let (written, failed) = with_links(text, &to);
    if failed == 0 {
        let new = read(&written).document;
        assert!(
            editor.document().same_content(&new),
            "{written:?}\n{:?}\n{new:?}",
            editor.document()
        );
    }
});
