//! Offsets: the engine counts UTF-8 bytes, the webview counts UTF-16 code units.
//! A block is one paragraph, so converting by walking its text is cheap.

/// The UTF-16 offset of a UTF-8 offset (which must be on a character boundary).
pub fn to_utf16(text: &str, offset: usize) -> usize {
    text[..offset].encode_utf16().count()
}

/// The UTF-8 offset of a UTF-16 offset. Fails inside a surrogate pair and past the
/// end of the text.
pub fn from_utf16(text: &str, offset16: usize) -> Result<usize, String> {
    let mut units = 0;
    for (i, c) in text.char_indices() {
        if units == offset16 {
            return Ok(i);
        }
        units += c.len_utf16();
        if units > offset16 {
            return Err(format!("offset {offset16} is inside a character"));
        }
    }
    if units == offset16 {
        Ok(text.len())
    } else {
        Err(format!(
            "offset {offset16} is past the end of the text ({units})"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_both_ways() {
        // "a" 1 byte / 1 unit, "é" 2 bytes / 1 unit, "🙂" 4 bytes / 2 units.
        let text = "aé🙂b";
        let pairs = [(0, 0), (1, 1), (3, 2), (7, 4), (8, 5)];
        for (utf8, utf16) in pairs {
            assert_eq!(to_utf16(text, utf8), utf16);
            assert_eq!(from_utf16(text, utf16), Ok(utf8));
        }
    }

    #[test]
    fn refuses_the_middle_of_a_surrogate_pair_and_the_far_end() {
        assert!(from_utf16("🙂", 1).is_err());
        assert!(from_utf16("ab", 3).is_err());
        assert_eq!(from_utf16("", 0), Ok(0));
    }
}
