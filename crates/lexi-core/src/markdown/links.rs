//! Finding the `[[links]]` in a file's text and letting them lead elsewhere, wherever they
//! stand, also in blocks that Lexi cannot edit (ADR-0018). Links in the header are part of
//! its [`Metadata`](crate::Metadata).

use std::ops::Range;

use pulldown_cmark::{CowStr, Event, LinkType, Parser, Tag, TagEnd};

use super::link_target_is_writable;
use super::read::options;
use super::title::body_start;
use super::write::link_to;

/// A link in a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextLink {
    /// What it leads to, as written.
    pub target: String,
    /// Where that stands in the text.
    pub range: Range<usize>,
    /// Whether it shows what it leads to in its place (`![[…]]`).
    pub embed: bool,
    /// Whether it says which words it shows (after a `|`).
    named: bool,
    in_table: bool,
}

/// More links than this are not tried one by one.
const TRIED: usize = 200;

/// Whether a tag is a link of this form, and what it leads to.
fn wiki<'a, 'b>(tag: &'b Tag<'a>) -> Option<(&'b CowStr<'a>, bool, bool)> {
    let (link_type, target, embed) = match tag {
        Tag::Link {
            link_type,
            dest_url,
            ..
        } => (link_type, dest_url, false),
        Tag::Image {
            link_type,
            dest_url,
            ..
        } => (link_type, dest_url, true),
        _ => return None,
    };
    match link_type {
        LinkType::WikiLink { has_pothole } => Some((target, embed, *has_pothole)),
        _ => None,
    }
}

/// The links in a file's text, in their order. Those in code, comments and the header do
/// not count.
pub fn links(text: &str) -> Vec<TextLink> {
    if !text.contains("[[") {
        return Vec::new();
    }
    let start = body_start(text);
    let body = &text[start..];
    let mut in_table = false;
    let mut links = Vec::new();
    for (event, range) in Parser::new_ext(body, options()).into_offset_iter() {
        match event {
            Event::Start(Tag::Table(_)) => in_table = true,
            Event::End(TagEnd::Table) => in_table = false,
            Event::Start(tag) => {
                let Some((target, embed, named)) = wiki(&tag) else {
                    continue;
                };
                // A target that is not in one piece, as over two lines of a quote, is
                // left alone.
                let inner = body[range.clone()].trim_start_matches('!');
                let Some(at) = inner.strip_prefix("[[").and_then(|i| {
                    let is_all = i.get(..target.len()) == Some(&**target);
                    is_all.then(|| start + range.end - i.len())
                }) else {
                    continue;
                };
                // In a table the `|` has a backslash before it.
                let len = if in_table && named {
                    target.strip_suffix('\\').unwrap_or(target).len()
                } else {
                    target.len()
                };
                links.push(TextLink {
                    target: target[..len].to_owned(),
                    range: at..at + len,
                    embed,
                    named,
                    in_table,
                });
            }
            _ => {}
        }
    }
    links
}

/// The text with other targets for its links, and how many of them had to stay as they
/// were. `change` gives the new target for one, or `None` if it stays. The words a link
/// shows stay, and so does everything else in the text.
pub fn with_targets(text: &str, change: impl Fn(&str) -> Option<String>) -> (String, usize) {
    let changes: Vec<(TextLink, String)> = links(text)
        .into_iter()
        .filter_map(|link| {
            let new = change(&link.target).filter(|new| *new != link.target)?;
            Some((link, new))
        })
        .collect();
    if changes.is_empty() {
        return (text.to_owned(), 0);
    }
    let start = body_start(text);
    let all: Vec<bool> = vec![true; changes.len()];
    let is_right = |written: &str, chosen: &[bool]| {
        // The links are met in the same order.
        let mut next = changes.iter().zip(chosen).peekable();
        let wanted = shape(&text[start..], |at| {
            let ((_, new), chosen) =
                next.next_if(|((link, _), _)| link.range.start == start + at)?;
            chosen.then_some(&**new)
        });
        body_start(written) == start && shape(&written[start..], |_| None) == wanted
    };
    if let Some(written) = replaced(text, &changes, &all).filter(|w| is_right(w, &all)) {
        return (written, 0);
    }
    let mut chosen = vec![false; changes.len()];
    let mut written = text.to_owned();
    for i in 0..changes.len().min(TRIED) {
        chosen[i] = true;
        match replaced(text, &changes, &chosen).filter(|w| is_right(w, &chosen)) {
            Some(with_it) => written = with_it,
            None => chosen[i] = false,
        }
    }
    let failed = chosen.iter().filter(|c| !**c).count();
    (written, failed)
}

/// The text with the chosen changes; `None` if one cannot be written.
fn replaced(text: &str, changes: &[(TextLink, String)], chosen: &[bool]) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for ((link, new), _) in changes.iter().zip(chosen).filter(|(_, chosen)| **chosen) {
        if !link_target_is_writable(new) {
            return None;
        }
        out.push_str(&text[at..link.range.start]);
        if link.named || link.embed {
            out.push_str(new);
        } else {
            // The brackets around it are there already.
            let written = link_to(new, &link.target)?;
            let inner = written.strip_prefix("[[")?.strip_suffix("]]")?;
            if link.in_table {
                let (target, words) = inner.split_once('|')?;
                out.push_str(&format!("{target}\\|{words}"));
            } else {
                out.push_str(inner);
            }
        }
        at = link.range.end;
    }
    out.push_str(&text[at..]);
    Some(out)
}

/// What a text reads as, for comparing: `change` gives another target for the link whose
/// target stands at an offset.
fn shape<'c>(body: &str, mut change: impl FnMut(usize) -> Option<&'c str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    // Text can come in several pieces.
    let mut words: Option<String> = None;
    let mut in_table = false;
    // Within an embed that shows its target as its words, which change with it.
    let mut skipped = false;
    for (event, range) in Parser::new_ext(body, options()).into_offset_iter() {
        if let Event::Text(text) = &event {
            if !skipped {
                words.get_or_insert_default().push_str(text);
            }
            continue;
        }
        out.extend(words.take().map(|w| format!("text {w}")));
        match &event {
            Event::Start(Tag::Table(_)) => in_table = true,
            Event::End(TagEnd::Table) => in_table = false,
            Event::End(TagEnd::Image) => skipped = false,
            _ => {}
        }
        if let Event::Start(tag) = &event
            && let Some((target, embed, named)) = wiki(tag)
        {
            let at = range.start + if embed { 3 } else { 2 };
            let target = if in_table && named {
                target.strip_suffix('\\').unwrap_or(target)
            } else {
                target
            };
            out.push(format!("{embed} {}", change(at).unwrap_or(target)));
            skipped = embed && !named;
        } else {
            out.push(format!("{event:?}"));
        }
    }
    out.extend(words.take().map(|w| format!("text {w}")));
    out
}
