//! Changing the title in a file's YAML header (ADR-0014).

use crate::yaml::{self, Value, YamlProblem};

/// A line without the line break and spaces at its end.
fn bare(line: &str) -> &str {
    line.trim_end_matches([' ', '\t', '\r', '\n'])
}

/// A file's text with `title` in its header, or without a title. Everything else stays
/// as it is written. A header comes and goes with the title if nothing else is in it.
///
/// # Errors
/// The header cannot be read, or not changed without changing something else.
pub fn with_title(text: &str, title: Option<&str>) -> Result<String, YamlProblem> {
    let (bom, body) = match text.strip_prefix('\u{feff}') {
        Some(rest) => ("\u{feff}", rest),
        None => ("", text),
    };
    let crlf = body
        .split_inclusive('\n')
        .next()
        .is_some_and(|l| l.ends_with("\r\n"));
    let native = |text: &str| {
        if crlf {
            text.replace('\n', "\r\n")
        } else {
            text.to_owned()
        }
    };
    let value = title.map(|t| Value::Text(t.to_owned()));

    let Some((open, inner, rest)) = split(body) else {
        let Some(value) = value else {
            return Ok(text.to_owned());
        };
        let entry = yaml::set("", "title", Some(&value))?;
        let gap = if body.is_empty() { "" } else { "\n" };
        return Ok(format!(
            "{bom}{}{body}",
            native(&format!("---\n{entry}---\n{gap}"))
        ));
    };
    let old = inner.replace("\r\n", "\n");
    let new = yaml::set(&old, "title", value.as_ref())?;
    if new == old {
        return Ok(text.to_owned());
    }
    if new.trim().is_empty() {
        let (_, after) = rest.split_once('\n').unwrap_or((rest, ""));
        let mut lines = after.split_inclusive('\n');
        let first = lines.next().unwrap_or("");
        let after = if bare(first).is_empty() {
            &after[first.len()..]
        } else {
            after
        };
        // Without its header, the file must not start with what looks like one.
        if split(after).is_none() {
            return Ok(format!("{bom}{after}"));
        }
    }
    Ok(format!("{bom}{open}{}{rest}", native(&new)))
}

/// The title in a file's header, if it is a text.
pub(super) fn title_of(text: &str) -> Option<String> {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let (_, inner, _) = split(body)?;
    match yaml::get(&inner.replace("\r\n", "\n"), "title") {
        Ok(Some(Value::Text(title))) => Some(title),
        _ => None,
    }
}

/// The first line of the header, the lines between, and everything from its last line on.
fn split(body: &str) -> Option<(&str, &str, &str)> {
    let mut lines = body.split_inclusive('\n');
    let open = lines.next().filter(|l| bare(l) == "---")?;
    let mut end = open.len();
    for line in lines {
        if matches!(bare(line), "---" | "...") {
            return Some((open, &body[open.len()..end], &body[end..]));
        }
        end += line.len();
    }
    None
}
