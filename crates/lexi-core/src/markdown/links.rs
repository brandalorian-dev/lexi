//! Finding the `[[links]]` in a file's text and letting them lead elsewhere, wherever they
//! stand, also in blocks that Lexi cannot edit (ADR-0018). Links in the header are part of
//! its [`Metadata`](crate::Metadata).

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::ops::Range;

use pulldown_cmark::{CowStr, Event, LinkType, Parser, Tag, TagEnd};

use super::link_target_is_writable;
use super::read::{options, read, with_line_breaks};
use super::title::{body_start, metadata_of, title_of, with_metadata, with_title};
use super::write::link_to;
use crate::relink::Relink;

/// A link in a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextLink {
    /// What it leads to, as written.
    pub target: String,
    /// Where that stands in the text.
    pub range: Range<usize>,
    /// Whether it shows what it leads to in its place (`![[…]]`).
    pub embed: bool,
    /// The words it shows, without their formatting.
    pub words: String,
    /// Whether it says which words it shows (after a `|`).
    pub(super) named: bool,
    pub(super) in_table: bool,
    /// Where the closing brackets stand.
    pub(super) end: usize,
}

/// How much text is read at the most to find the links in a block that cannot be changed.
/// Each try reads the whole block; only a very long one with many such links gets near this.
const TRIED: usize = 100_000_000;

/// Whether a tag is a link of this form, and what it leads to.
pub(super) fn wiki<'a, 'b>(tag: &'b Tag<'a>) -> Option<(&'b CowStr<'a>, bool, bool)> {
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
    let body = &*with_line_breaks(&text[start..]);
    let mut in_table = false;
    let mut links: Vec<TextLink> = Vec::new();
    let mut is_open = false;
    for (event, range) in Parser::new_ext(body, options()).into_offset_iter() {
        match event {
            Event::Start(Tag::Table(_)) => in_table = true,
            Event::End(TagEnd::Table) => in_table = false,
            Event::End(TagEnd::Link | TagEnd::Image) => is_open = false,
            Event::Text(text) | Event::Code(text) if is_open => {
                if let Some(link) = links.last_mut() {
                    link.words.push_str(&text);
                }
            }
            Event::SoftBreak | Event::HardBreak if is_open => {
                if let Some(link) = links.last_mut() {
                    link.words.push(' ');
                }
            }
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
                    target: text[at..at + len].to_owned(),
                    range: at..at + len,
                    embed,
                    words: String::new(),
                    named,
                    in_table,
                    end: start + range.end - 2,
                });
                is_open = true;
            }
            _ => {}
        }
    }
    links
}

/// The text with other targets for its links, and how many of them had to stay as they
/// were. `change` gives the new target for one, or `None` if it stays. The words a link
/// shows stay, and so does everything else in the text. It is asked once for each link, in
/// their order.
pub fn with_targets(text: &str, change: impl Fn(&str) -> Option<String>) -> (String, usize) {
    let mut changes: Vec<Change> = Vec::new();
    let mut failed = 0;
    for link in links(text) {
        let Some(new) = change(&link.target).filter(|new| *new != link.target) else {
            continue;
        };
        match replacement(text, &link, &new) {
            Some((at, written)) => changes.push(Change { at, new, written }),
            None => failed += 1,
        }
    }
    let start = body_start(text);
    let whole = Piece {
        text: &text[start..],
        start,
        changes: &changes,
    };
    let is_right = |chosen: &[bool]| {
        let written = format!("{}{}", &text[..start], whole.with(chosen));
        (body_start(&written) == start && whole.is_right(&written[start..], chosen))
            .then_some(written)
    };
    if let Some(written) = is_right(&vec![true; changes.len()]) {
        return (written, failed);
    }
    // What a link does to the text around it ends with its paragraph, list or table.
    let mut chosen = Vec::with_capacity(changes.len());
    for block in blocks(whole.text) {
        let left = &changes[chosen.len()..];
        let len = left.partition_point(|c| c.at.start < start + block.end);
        let piece = Piece {
            text: &whole.text[block.clone()],
            start: start + block.start,
            changes: &left[..len],
        };
        chosen.extend(piece.possible());
    }
    chosen.resize(changes.len(), false);
    let written = is_right(&chosen).or_else(|| {
        chosen = whole.possible();
        is_right(&chosen)
    });
    let Some(written) = written else {
        return (text.to_owned(), failed + changes.len());
    };
    failed += chosen.iter().filter(|c| !**c).count();
    (written, failed)
}

/// A file's text with its links following, those in the header too, and how many of them had
/// to stay as they were.
pub fn with_links(text: &str, to: &Relink) -> (String, usize) {
    let mut metadata = metadata_of(text).metadata;
    let count = to.metadata(&mut metadata);
    let (text, failed) = match with_metadata(text, &metadata) {
        Ok(text) => (Cow::Owned(text), 0),
        Err(_) => (Cow::Borrowed(text), count),
    };
    let (text, more) = with_targets(&text, |target| to.target(target));
    (text, failed + more)
}

/// A file's text in which a moment has another name (ADR-0019), unless its header cannot be
/// changed.
pub fn with_moment(text: &str, from: &str, to: &str) -> Option<String> {
    let mut metadata = metadata_of(text).metadata;
    metadata.rename_moment(from, to);
    with_metadata(text, &metadata).ok()
}

/// Whether all that is different between two texts of a file is its title and where its links
/// lead. How it is written does not matter outside the header.
pub fn differs_in_links(before: &str, after: &str) -> bool {
    with_links_of(before, after).is_some_and(|text| same_but_title(&text, after))
}

/// Whether two texts of a file say the same but for the title. In the header everything
/// counts, also what Lexi does not know.
pub fn same_but_title(before: &str, after: &str) -> bool {
    let Ok(before) = with_title(before, title_of(after).as_deref()) else {
        return false;
    };
    let (a, b) = (read(&before), read(after));
    a.source.header() == b.source.header() && a.document.same_content(&b.document)
}

/// The text with its links leading where those of `other` lead, one by one. `None` if they
/// are not as many, or cannot.
fn with_links_of(text: &str, other: &str) -> Option<String> {
    let mut metadata = metadata_of(text).metadata;
    let theirs = metadata_of(other).metadata;
    if metadata.links.len() != theirs.links.len() {
        return None;
    }
    for (link, other) in metadata.links.iter_mut().zip(&theirs.links) {
        link.set_target(other.target());
    }
    let text = with_metadata(text, &metadata).ok()?;
    let theirs = links(other);
    if links(&text).len() != theirs.len() {
        return None;
    }
    // It is asked once for each link, in their order.
    let theirs = RefCell::new(theirs.into_iter());
    let (text, failed) = with_targets(&text, |_| Some(theirs.borrow_mut().next()?.target));
    (failed == 0).then_some(text)
}

/// Where the blocks of a text stand that are in no other block.
fn blocks(body: &str) -> Vec<Range<usize>> {
    let mut depth = 0usize;
    let mut blocks = Vec::new();
    for (event, range) in Parser::new_ext(&with_line_breaks(body), options()).into_offset_iter() {
        match event {
            Event::Start(_) => {
                if depth == 0 {
                    blocks.push(range);
                }
                depth += 1;
            }
            Event::End(_) => depth -= 1,
            _ => {}
        }
    }
    blocks
}

/// A part of a text with the changes in it.
struct Piece<'a> {
    text: &'a str,
    /// Where it starts in the whole text.
    start: usize,
    changes: &'a [Change],
}

impl Piece<'_> {
    /// Which of the changes can be made together: all, or else what is found by trying each
    /// half by itself. The longer ones come first, so that most are done if there are too many.
    fn possible(&self) -> Vec<bool> {
        let mut chosen = vec![false; self.changes.len()];
        let mut left = VecDeque::new();
        left.push_back(0..chosen.len());
        let mut tried = 0;
        while let Some(part) = left.pop_front() {
            if part.is_empty() || tried > TRIED {
                continue;
            }
            tried += self.text.len();
            chosen[part.clone()].fill(true);
            if self.is_right(&self.with(&chosen), &chosen) {
                continue;
            }
            chosen[part.clone()].fill(false);
            if part.len() > 1 {
                let middle = part.start + part.len() / 2;
                left.extend([part.start..middle, middle..part.end]);
            }
        }
        chosen
    }

    /// The text with the chosen changes.
    fn with(&self, chosen: &[bool]) -> String {
        let mut out = String::with_capacity(self.text.len());
        let mut at = 0;
        for (change, _) in self.changes.iter().zip(chosen).filter(|(_, c)| **c) {
            out.push_str(&self.text[at..change.at.start - self.start]);
            out.push_str(&change.written);
            at = change.at.end - self.start;
        }
        out.push_str(&self.text[at..]);
        out
    }

    /// Whether `written` reads as this text with the chosen changes, and nothing else.
    fn is_right(&self, written: &str, chosen: &[bool]) -> bool {
        // The links are met in the same order.
        let mut next = self.changes.iter().zip(chosen).peekable();
        let wanted = shape(self.text, |at| {
            let (change, chosen) = next.next_if(|(c, _)| c.at.start == self.start + at)?;
            chosen.then_some(&*change.new)
        });
        shape(written, |_| None) == wanted
    }
}

/// Another target for a link.
struct Change {
    /// Where the old one stands in the text.
    at: Range<usize>,
    new: String,
    /// What is written there instead.
    written: String,
}

/// What to write in the place of a link's target, and where; `None` if a link cannot have the
/// new one.
fn replacement(text: &str, link: &TextLink, new: &str) -> Option<(Range<usize>, String)> {
    if !link_target_is_writable(new) {
        return None;
    }
    let at = link.range.clone();
    if link.embed {
        return Some((at, new.to_owned()));
    }
    let bar = if link.in_table { "\\|" } else { "|" };
    if link.named {
        // Words that say the same need not be there, as in what Lexi writes.
        let words = text[at.end..link.end].strip_prefix(bar);
        let is_same = words == Some(new) && link_to(new, new)? == format!("[[{new}]]");
        let end = if is_same { link.end } else { at.end };
        return Some((at.start..end, new.to_owned()));
    }
    // It showed its target, which can go over several lines.
    let mut words = String::new();
    for line in link.target.split_inclusive('\n') {
        let bare = line.trim();
        let start = line.len() - line.trim_start().len();
        let written = link_to(new, bare)?;
        let inner = written.strip_prefix("[[")?.strip_suffix("]]")?;
        words.push_str(&line[..start]);
        words.push_str(inner.split_once('|').map_or(bare, |(_, words)| words));
        words.push_str(&line[start + bare.len()..]);
    }
    if words == new {
        return Some((at, words));
    }
    Some((at, format!("{new}{bar}{words}")))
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
    for (event, range) in Parser::new_ext(&with_line_breaks(body), options()).into_offset_iter() {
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
