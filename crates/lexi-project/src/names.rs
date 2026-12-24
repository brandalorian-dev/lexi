//! Names of files and folders that work on Windows and Linux alike (ADR-0014).

use std::cmp::Ordering;

use crate::project::{FOLDER_FILE, PROJECT_FILE};

/// The longest name Lexi gives a file, in bytes. File systems allow 255; the rest is
/// for the ending and for a number.
const MAX_BYTES: usize = 200;

/// The name on disk, without an ending, for what the user calls a file or folder. It
/// is the same text where that can be a file name on both systems.
#[must_use]
pub fn disk_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        match c {
            // "Part 1: The storm" reads best as "Part 1 - The storm".
            ':' => {
                out.truncate(out.trim_end().len());
                out.push_str(" - ");
            }
            '/' | '\\' | '|' => out.push('-'),
            '"' => out.push('\''),
            '<' | '[' => out.push('('),
            '>' | ']' => out.push(')'),
            // The last two mean something in a link: [[File#Heading]], [[File^block]].
            '?' | '*' | '#' | '^' => {}
            c if c.is_control() || c.is_whitespace() => out.push(' '),
            c => out.push(c),
        }
    }
    let mut out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    // A dot in front hides a file on Linux.
    out = trimmed(&out).to_owned();
    if out.len() > MAX_BYTES {
        let mut end = MAX_BYTES;
        while !out.is_char_boundary(end) {
            end -= 1;
        }
        out.truncate(end);
        out = trimmed(&out).to_owned();
    }
    if out.is_empty() {
        out.push_str("Untitled");
    }
    if is_reserved(&out) {
        out.insert(0, '_');
    }
    out
}

/// Without dots and spaces at either end, which a name may not have there, and without
/// dashes, which may be left over from a character that was replaced.
fn trimmed(name: &str) -> &str {
    name.trim_matches([' ', '.', '-'])
}

/// Whether the name has a meaning: Windows keeps some for devices, with any ending, and
/// Lexi has its own two files.
fn is_reserved(name: &str) -> bool {
    if same_name(name, FOLDER_FILE) || same_name(name, PROJECT_FILE) {
        return true;
    }
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    let upper = stem.to_uppercase();
    let numbered = |prefix: &str| {
        upper.strip_prefix(prefix).is_some_and(|rest| {
            matches!(
                rest,
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    };
    matches!(
        upper.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || numbered("COM")
        || numbered("LPT")
}

/// Whether two names cannot stand in the same folder on every system.
#[must_use]
pub fn same_name(a: &str, b: &str) -> bool {
    folded(a) == folded(b)
}

/// A name for comparing: two names that Windows would take for one give the same.
#[must_use]
pub fn folded(name: &str) -> String {
    name.to_lowercase()
}

/// The order of names as a reader expects it: "Chapter 2" before "Chapter 10",
/// without regard to case.
#[must_use]
pub fn compare(a: &str, b: &str) -> Ordering {
    let (fa, fb) = (folded(a), folded(b));
    let (mut x, mut y) = (fa.as_str(), fb.as_str());
    loop {
        let (nx, ny) = (digits(x), digits(y));
        if nx > 0 && ny > 0 {
            let (dx, dy) = (
                x[..nx].trim_start_matches('0'),
                y[..ny].trim_start_matches('0'),
            );
            let by_value = dx.len().cmp(&dy.len()).then_with(|| dx.cmp(dy));
            if by_value.is_ne() {
                return by_value;
            }
            (x, y) = (&x[nx..], &y[ny..]);
            continue;
        }
        let (mut cx, mut cy) = (x.chars(), y.chars());
        match (cx.next(), cy.next()) {
            (Some(p), Some(q)) if p == q => (x, y) = (cx.as_str(), cy.as_str()),
            (Some(p), Some(q)) => return p.cmp(&q),
            (None, None) => return a.cmp(b),
            (p, q) => return p.is_some().cmp(&q.is_some()),
        }
    }
}

fn digits(text: &str) -> usize {
    text.bytes().take_while(u8::is_ascii_digit).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn keeps_names_that_work_and_replaces_the_rest() {
        for (name, expected) in [
            ("The storm", "The storm"),
            ("Kapitel 1 – für Ä 語", "Kapitel 1 – für Ä 語"),
            ("Mr. Fox", "Mr. Fox"),
            ("Who is there?", "Who is there"),
            ("Part 1: The storm", "Part 1 - The storm"),
            ("Either/or", "Either-or"),
            ("\"Run\", he said", "'Run', he said"),
            ("Chapter #3 [draft]", "Chapter 3 (draft)"),
            ("Wait...", "Wait"),
            ("Wait: -", "Wait"),
            (".hidden", "hidden"),
            ("  two \t lines\n", "two lines"),
            ("con", "_con"),
            ("Aux.old", "_Aux.old"),
            ("COM1", "_COM1"),
            ("Console", "Console"),
            ("Folder.yaml", "_Folder.yaml"),
            ("lexi.yaml", "_lexi.yaml"),
            ("???", "Untitled"),
            (":", "Untitled"),
            ("", "Untitled"),
        ] {
            assert_eq!(disk_name(name), expected, "{name:?}");
        }
        assert!(disk_name(&"語".repeat(300)).len() <= MAX_BYTES);
    }

    #[test]
    fn sorts_as_a_reader_expects() {
        let mut names = ["b", "Chapter 10", "chapter 2", "A", "Chapter 02", "Chapter"];
        names.sort_by(|a, b| compare(a, b));
        assert_eq!(
            names,
            ["A", "b", "Chapter", "Chapter 02", "chapter 2", "Chapter 10"]
        );
        assert!(same_name("Storm.md", "storm.MD"));
    }

    fn name() -> impl Strategy<Value = String> {
        prop_oneof![
            any::<String>(),
            "[ .:/?*\"<>|a-]{0,12}",
            "(con|nul|lpt1)[. ]{0,2}[a-z]{0,2}",
            "[a-cA-C0-2é ]{0,6}",
        ]
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(2000))]

        #[test]
        fn every_name_on_disk_is_allowed(name in name()) {
            let disk = disk_name(&name);
            prop_assert!(!disk.is_empty() && disk.len() <= MAX_BYTES + 1);
            prop_assert!(!disk.contains(['<', '>', ':', '"', '/', '\\', '|', '?', '*']));
            prop_assert!(!disk.contains(char::is_control));
            prop_assert!(!disk.starts_with(['.', ' ']) && !disk.ends_with(['.', ' ']));
            prop_assert!(!is_reserved(&disk));
            // A name on disk stands for itself.
            prop_assert_eq!(disk_name(&disk), disk);
        }

        #[test]
        fn the_order_is_consistent(a in name(), b in name(), c in name()) {
            prop_assert_eq!(compare(&a, &b), compare(&b, &a).reverse());
            prop_assert_eq!(compare(&a, &b).is_eq(), a == b);
            if compare(&a, &b).is_le() && compare(&b, &c).is_le() {
                prop_assert!(compare(&a, &c).is_le(), "{:?} {:?} {:?}", a, b, c);
            }
        }
    }
}
