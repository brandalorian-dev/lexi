//! Tests for finding links in a text and letting them lead elsewhere (ADR-0018).

use lexi_core::markdown::{links, read, with_targets};
use proptest::prelude::*;

fn targets(text: &str) -> Vec<String> {
    links(text).into_iter().map(|l| l.target).collect()
}

/// The text after "Mara" was renamed.
fn renamed(text: &str) -> (String, usize) {
    with_targets(text, |t| {
        let rest = t.strip_prefix("Mara")?;
        (rest.is_empty() || rest.starts_with('#')).then(|| format!("Nora Voss{rest}"))
    })
}

#[test]
fn finds_links_wherever_they_are() {
    let text = "\u{feff}---\r\nlinks: '[[no]]'\r\n---\r\n[[a]] and **[[b|*c*]]**\r\n\r\n- ![[d.png]]\r\n\r\n| [[e\\|f]] | [[g]] |\r\n|---|---|\r\n\r\n> > [[h#i]]\r\n\r\n`[[no]]` <!-- [[no]] --> \\[[no]]\r\n\r\n    [[no]]\r\n";
    assert_eq!(targets(text), ["a", "b", "d.png", "e", "g", "h#i"]);
    for link in links(text) {
        assert_eq!(text[link.range.clone()], link.target);
        assert_eq!(link.embed, link.target == "d.png");
    }
    assert_eq!(targets("no links"), [""; 0]);
}

#[test]
fn only_the_target_changes() {
    for (before, after) in [
        ("[[Mara]] ran.", "[[Nora Voss|Mara]] ran."),
        ("[[Mara|She]] ran.", "[[Nora Voss|She]] ran."),
        (
            "[[Mara#Youth]], [[Mar]]",
            "[[Nora Voss#Youth|Mara#Youth]], [[Mar]]",
        ),
        (
            "- a `b` **[[Mara]]**\n- ![[Mara]]",
            "- a `b` **[[Nora Voss|Mara]]**\n- ![[Nora Voss]]",
        ),
        (
            "| [[Mara]] | [[Mara\\|she]] |\n|---|---|",
            "| [[Nora Voss\\|Mara]] | [[Nora Voss\\|she]] |\n|---|---|",
        ),
        (
            "---\na: '[[Mara]]'\n---\n[[Mara|x]]\r\n",
            "---\na: '[[Mara]]'\n---\n[[Nora Voss|x]]\r\n",
        ),
        ("`[[Mara]]` \\[[Mara]]", "`[[Mara]]` \\[[Mara]]"),
        ("![[Mara|300]]", "![[Nora Voss|300]]"),
    ] {
        assert_eq!(renamed(before), (after.to_owned(), 0));
    }
}

#[test]
fn the_words_stay_as_they_look() {
    let (text, failed) = with_targets("[[_a_]] and [[&amp;]]", |_| Some("x".into()));
    assert_eq!(failed, 0);
    let before = read("[[_a_]] and [[&amp;]]").document;
    let after = read(&text).document;
    assert_eq!(
        before.blocks()[0].text(),
        after.blocks()[0].text(),
        "{text}"
    );
}

#[test]
fn a_link_that_cannot_be_written_stays() {
    let change = |t: &str| Some(if t == "a" { "x]y" } else { "z" }.to_owned());
    let (text, failed) = with_targets("[[a|1]] [[b|2]]", change);
    assert_eq!((&*text, failed), ("[[a|1]] [[z|2]]", 1));
}

proptest! {
    #[test]
    fn nothing_else_changes(
        pieces in prop::collection::vec(
            prop_oneof![
                Just("[["), Just("]]"), Just("|"), Just("a"), Just("_b_"), Just("`"), Just("*"),
                Just("\n"), Just("\r\n"), Just("\n\n"), Just("> "), Just("- "), Just("!"),
                Just("[[a]]"), Just("[[a|b]]"), Just("![[a]]"), Just("| [[a]] |\n|---|\n"),
                Just("\\"), Just("<"), Just("&lt;"), Just("---\n"), Just(" "),
            ],
            0..14,
        ),
        target in "[a-z`<_ #&]{1,4}",
    ) {
        let text = pieces.concat();
        let is_a = |t: &str| (t == "a").then(|| target.clone());
        let (written, failed) = with_targets(&text, is_a);
        let (old, new) = (targets(&text), targets(&written));
        prop_assert_eq!(old.len(), new.len(), "{}", written);
        let changed = old.iter().zip(&new).filter(|(a, b)| a != b).count();
        let all = old.iter().filter(|t| *t == "a").count();
        if target != "a" {
            prop_assert_eq!(changed + failed, all, "{}", written);
        }
        // The document says the same.
        let (old, new) = (read(&text).document, read(&written).document);
        prop_assert_eq!(old.len(), new.len());
        for (a, b) in old.blocks().iter().zip(new.blocks()) {
            prop_assert_eq!(a.kind(), b.kind());
            if a.kind() != lexi_core::BlockKind::Raw {
                prop_assert_eq!(a.text(), b.text(), "{}", written);
            }
        }
        // And back again.
        if failed == 0 && target != "a" && !text.contains(&format!("[[{target}")) {
            let (back, _) = with_targets(&written, |t| (t == target).then(|| "a".to_owned()));
            prop_assert_eq!(targets(&back), targets(&text));
        }
    }
}
