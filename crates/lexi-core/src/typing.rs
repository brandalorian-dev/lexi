//! Typing aids (M2_PLAN section 3.8): the characters a novel needs, from the keys a
//! keyboard has. Straight quotes become curly ones, `--` a dash and `...` an ellipsis.

/// What typing `typed` after `before` should leave instead: how many bytes at the end of
/// `before` go, and the text that takes the place of those and of `typed`. `None` if
/// everything stays as typed.
pub(crate) fn improve(before: &str, typed: &str) -> Option<(usize, String)> {
    // The rules look at three characters at most, and `before` can be a long paragraph.
    let from = before.char_indices().rev().nth(3).map_or(0, |(i, _)| i);
    let before = &before[from..];
    let mut text = before.to_owned();
    // The part of `before` that is still there.
    let mut kept = before.len();
    let mut changed = false;
    for c in typed.chars() {
        let (gone, put) = match c {
            '"' if opens(&text, '\u{2018}') => (0, '\u{201c}'),
            '"' => (0, '\u{201d}'),
            '\'' if opens(&text, '\u{201c}') => (0, '\u{2018}'),
            '\'' => (0, '\u{2019}'),
            // A longer row is a line the user draws, or one whose change was undone.
            '-' if text.ends_with('-') && !text.ends_with("--") => (1, '\u{2014}'),
            '.' if text.ends_with("..") && !text.ends_with("...") => (2, '\u{2026}'),
            _ => (0, c),
        };
        changed |= put != c;
        text.truncate(text.len() - gone);
        kept = kept.min(text.len());
        text.push(put);
    }
    changed.then(|| (before.len() - kept, text.split_off(kept)))
}

/// Whether a quote mark after `before` opens a quotation: at the start, and after a
/// space, an opening bracket or `outer`, the opening mark of the other kind.
///
/// Not after a dash: speech that breaks off ("Wait\u{2014}") is more common in a novel than
/// speech that starts right after one.
fn opens(before: &str, outer: char) -> bool {
    before.chars().next_back().is_none_or(|c| {
        c.is_whitespace()
            || matches!(c, '(' | '[' | '{' | '\u{ab}' | '\u{a1}' | '\u{bf}')
            || c == outer
    })
}

#[cfg(test)]
mod tests {
    use super::improve;

    /// Types the text one character at a time.
    fn typed(keys: &str) -> String {
        let mut text = String::new();
        for c in keys.chars() {
            let c = c.to_string();
            match improve(&text, &c) {
                Some((gone, put)) => {
                    text.truncate(text.len() - gone);
                    text.push_str(&put);
                }
                None => text.push_str(&c),
            }
        }
        text
    }

    #[test]
    fn quotes_open_and_close_by_their_place() {
        for (keys, text) in [
            (r#""Hello," he said. "Bye.""#, "“Hello,” he said. “Bye.”"),
            ("'Hello,' he said.", "‘Hello,’ he said."),
            (
                r#""'Go,' she said," he said."#,
                "“‘Go,’ she said,” he said.",
            ),
            (r#"'"Go"'"#, "‘“Go”’"),
            ("don't, the boys' 1990's", "don’t, the boys’ 1990’s"),
            (r#"("a") ["b"]"#, "(“a”) [“b”]"),
            ("a\n\"b\"\u{a0}\"c", "a\n“b”\u{a0}“c"),
            (r#""Wait--" "#, "“Wait—” "),
            (r#""Well...""#, "“Well…”"),
            (r#""""#, "“”"),
        ] {
            assert_eq!(typed(keys), text);
            // All at once, as an input method can commit it.
            assert_eq!(improve("", keys), Some((0, text.to_owned())));
        }
    }

    #[test]
    fn dashes_and_dots_join() {
        assert_eq!(typed("a--b - c-d"), "a—b - c-d");
        assert_eq!(typed("wait... a.b.. c"), "wait… a.b.. c");
        assert_eq!(typed("end...."), "end….");
        assert_eq!(improve("a-", "-"), Some((1, "—".into())));
        assert_eq!(improve("a.", ".."), Some((1, "…".into())));
        // After undo gave back what was typed.
        assert_eq!(improve("a--", "-"), None);
        assert_eq!(improve("a...", "."), None);
    }

    #[test]
    fn other_text_stays() {
        assert_eq!(improve("a", "b é🙂"), None);
        assert_eq!(improve("", ""), None);
        assert_eq!(improve("a", "—…“"), None);
    }
}
