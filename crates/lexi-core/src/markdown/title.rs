//! Changing a file's YAML header, such as its title (ADR-0014), and nothing else in it.

use super::metadata::{self, HeaderMetadata, yaml_metadata};
use crate::metadata::{Metadata, MetadataEntry};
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
    let value = title.map(|t| Value::Text(t.to_owned()));
    with_header(text, |inner| yaml::set(inner, "title", value.as_ref()))
}

/// What the header of a file's text says about the file (ADR-0018).
pub fn metadata_of(text: &str) -> HeaderMetadata {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    split(body).map_or_else(HeaderMetadata::default, |(_, inner, _)| {
        yaml_metadata(&inner.replace("\r\n", "\n"))
    })
}

/// What the links in a header name that Lexi cannot read, or whose `links` have another form,
/// as far as that shows: `header` is what was read there. They cannot follow a file.
pub fn unread_links(text: &str, header: &HeaderMetadata) -> Vec<String> {
    if header.problem.is_none() && !header.unusable.contains(&MetadataEntry::Links) {
        return Vec::new();
    }
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some((_, inner, _)) = split(body) else {
        return Vec::new();
    };
    let links = inner.split("[[").skip(1);
    links
        .filter_map(|l| l.split_once("]]"))
        .map(|(link, _)| link.split('|').next().unwrap_or(link).to_owned())
        .collect()
}

/// Whether a header names a moment where Lexi cannot read it, as far as that shows: `header` is
/// what was read there. It cannot get another name.
pub fn unread_moment(text: &str, header: &HeaderMetadata, name: &str) -> bool {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    split(body).is_some_and(|(_, inner, _)| yaml_unread_moment(inner, header, name))
}

/// The same for a YAML file.
pub fn yaml_unread_moment(text: &str, header: &HeaderMetadata, name: &str) -> bool {
    use MetadataEntry::{History, Links, Names, Tags};
    let is_read = |e| !header.unusable.contains(&e);
    if header.problem.is_none() && [Tags, Names, Links, History].into_iter().all(is_read) {
        return false;
    }
    let (text, name) = (text.to_lowercase(), name.trim().to_lowercase());
    if name.is_empty() {
        return false;
    }
    let mut found = text.match_indices(&name);
    found.any(|(at, _)| {
        // Not as a part of a longer word.
        let before = text[..at].chars().next_back();
        let after = text[at + name.len()..].chars().next();
        !before.into_iter().chain(after).any(char::is_alphanumeric)
    })
}

/// A file's text with `to` in its header, which comes from what was read there. Everything
/// else stays as it is written.
///
/// # Errors
/// The header cannot be read, or not changed without changing something else.
pub fn with_metadata(text: &str, to: &Metadata) -> Result<String, YamlProblem> {
    with_header(text, |inner| metadata::changed(inner, to))
}

/// A file's text with `change` made to the lines of its header.
fn with_header(
    text: &str,
    change: impl FnOnce(&str) -> Result<String, YamlProblem>,
) -> Result<String, YamlProblem> {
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

    let Some((open, inner, rest)) = split(body) else {
        // As a document it has a header: a `\r` alone ends a line there.
        if body.contains('\r') && split(&body.replace("\r\n", "\n").replace('\r', "\n")).is_some() {
            return Err(YamlProblem::NotWritable);
        }
        let entry = change("")?;
        if entry.is_empty() {
            return Ok(text.to_owned());
        }
        let gap = if body.is_empty() { "" } else { "\n" };
        return Ok(format!(
            "{bom}{}{body}",
            native(&format!("---\n{entry}---\n{gap}"))
        ));
    };
    let old = inner.replace("\r\n", "\n");
    let new = change(&old)?;
    if new == old {
        return Ok(text.to_owned());
    }
    // A line that looks like the end of the header would cut it short, also one that ends in
    // a `\r` alone.
    if new
        .split(['\n', '\r'])
        .any(|l| matches!(bare(l), "---" | "..."))
    {
        return Err(YamlProblem::NotWritable);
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
pub fn title_of(text: &str) -> Option<String> {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let (_, inner, _) = split(body)?;
    match yaml::get(&inner.replace("\r\n", "\n"), "title") {
        Ok(Some(Value::Text(title))) => Some(title),
        _ => None,
    }
}

/// Where a file's text starts after its header.
pub(super) fn body_start(text: &str) -> usize {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    split(body).map_or(text.len() - body.len(), |(_, _, rest)| {
        text.len() - rest.len() + rest.find('\n').map_or(rest.len(), |i| i + 1)
    })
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
