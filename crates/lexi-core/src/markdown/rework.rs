//! Changing the words that links in a file's text show, or removing the links (M4_PLAN 3.4).
//! Only what stands in their place changes; the rest of the text keeps its bytes.

use std::collections::HashMap;
use std::ops::Range;

use pulldown_cmark::{Event, Parser, Tag, TagEnd};

use super::links::{TextLink, links, wiki};
use super::read::{options, read, with_line_breaks};
use super::title::{body_start, metadata_of, with_metadata};
use super::write::{link_to, plain, write};
use crate::block::BlockKind;
use crate::metadata::{Link, Origin};
use crate::rework::{Rework, follow_header, plain_words};

/// Something else in the place of a link.
struct Edit {
    at: Range<usize>,
    written: String,
    /// What the link shows now; `None` if it goes.
    says: Option<String>,
}

fn edit_of(text: &str, link: &TextLink, rework: &Rework) -> Option<Edit> {
    if link.embed {
        return None;
    }
    let bar = if link.in_table { "\\|" } else { "|" };
    let words = text[link.range.end..link.end].strip_prefix(bar);
    let words = words.filter(|_| link.named);
    let at = link.range.start - 2..link.end + 2;
    if rework.removes(&link.target) {
        let written = words.map(str::to_owned);
        let written = written.or_else(|| plain(&plain_words(&link.words)))?;
        return Some(Edit {
            at,
            written,
            says: None,
        });
    }
    let new = rework.says(&link.target, &link.words)?;
    let whole = link_to(&link.target, new)?;
    let inner = whole.strip_prefix("[[")?.strip_suffix("]]")?;
    let written = match inner.split_once('|') {
        // The words can have formatting, which stays if it is that of all of them.
        Some((target, new)) => match words {
            Some(old) if old.matches(&link.words).count() == 1 => {
                format!("[[{target}{bar}{}]]", old.replace(&link.words, new))
            }
            _ => format!("[[{target}{bar}{new}]]"),
        },
        None => whole,
    };
    Some(Edit {
        at,
        written,
        says: Some(new.to_owned()),
    })
}

fn edits(text: &str, rework: &Rework) -> Vec<Edit> {
    let links = links(text);
    let links = links.iter().filter(|l| rework.of(&l.target).is_some());
    links.filter_map(|l| edit_of(text, l, rework)).collect()
}

fn with_edits<'a>(text: &str, edits: impl IntoIterator<Item = &'a Edit>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    for edit in edits {
        out.push_str(&text[done..edit.at.start]);
        out.push_str(&edit.written);
        done = edit.at.end;
    }
    out.push_str(&text[done..]);
    out
}

/// What a text reads as, with these edits.
fn outline<'a>(text: &str, edits: impl IntoIterator<Item = &'a Edit>) -> Vec<String> {
    let edits: HashMap<usize, &Edit> = edits.into_iter().map(|e| (e.at.start, e)).collect();
    let start = body_start(text);
    let mut out: Vec<String> = Vec::new();
    let mut words: Option<String> = None;
    let mut in_table = false;
    // The edit of the link that is open, and what the link shows.
    let mut open: Option<(&Edit, String)> = None;
    for (event, range) in
        Parser::new_ext(&with_line_breaks(&text[start..]), options()).into_offset_iter()
    {
        match (&event, &mut open) {
            (Event::Text(text), Some((edit, shown))) if edit.says.is_some() => {
                shown.push_str(text);
                continue;
            }
            (Event::SoftBreak, Some((edit, shown))) if edit.says.is_some() => {
                shown.push(' ');
                continue;
            }
            (Event::Text(text), _) => {
                words.get_or_insert_default().push_str(text);
                continue;
            }
            _ => {}
        }
        if let Some((edit, shown)) = &mut open
            && let Some(says) = &edit.says
            && !shown.is_empty()
        {
            // All of its words have the same formatting, or they come here twice.
            shown.clear();
            words.get_or_insert_default().push_str(says);
        }
        if matches!(event, Event::End(TagEnd::Link))
            && let Some((edit, _)) = open.take()
            && edit.says.is_none()
        {
            continue;
        }
        match &event {
            Event::Start(Tag::Table(_)) => in_table = true,
            Event::End(TagEnd::Table) => in_table = false,
            _ => {}
        }
        if let Event::Start(tag) = &event
            && let Some((target, embed, named)) = wiki(tag)
        {
            if !embed && let Some(edit) = edits.get(&(start + range.start)) {
                open = Some((edit, String::new()));
                if edit.says.is_none() {
                    continue;
                }
            }
            let target = match target.strip_suffix('\\') {
                Some(target) if in_table && named => target,
                _ => target,
            };
            out.extend(words.take().map(|w| format!("text {w}")));
            out.push(format!("link {embed} {target}"));
        } else {
            out.extend(words.take().map(|w| format!("text {w}")));
            out.push(format!("{event:?}"));
        }
    }
    out.extend(words.take().map(|w| format!("text {w}")));
    out
}

/// The source of a block that Lexi does not edit, with its links reworked, and how many of them
/// had to stay as they were.
pub(crate) fn raw_with_rework(text: &str, rework: &Rework) -> (String, usize) {
    let all = edits(text, rework);
    if all.is_empty() {
        return (text.to_owned(), 0);
    }
    let is_right = |chosen: &[&Edit]| {
        let written = with_edits(text, chosen.iter().copied());
        (outline(&written, []) == outline(text, chosen.iter().copied())).then_some(written)
    };
    if let Some(written) = is_right(&all.iter().collect::<Vec<_>>()) {
        return (written, 0);
    }
    // One of them would mean something else: the others need not wait for it.
    let mut chosen: Vec<&Edit> = Vec::new();
    for edit in &all {
        chosen.push(edit);
        if is_right(&chosen).is_none() {
            chosen.pop();
        }
    }
    let written = is_right(&chosen).unwrap_or_else(|| text.to_owned());
    (written, all.len() - chosen.len())
}

/// A file's text with its links reworked, those in the header too, and how many of them had to
/// stay as they were.
pub fn with_rework(text: &str, rework: &Rework) -> (String, usize) {
    let mut failed = 0;
    let mut text = text.to_owned();
    if let Some(metadata) = rework.metadata(&metadata_of(&text).metadata) {
        match with_metadata(&text, &metadata) {
            Ok(new) => text = new,
            Err(_) => failed += 1,
        }
    }
    let file = read(&text);
    let mut wanted = file.document.clone();
    let mut changed = false;
    for block in &mut wanted.blocks {
        if block.content.kind == BlockKind::Raw {
            failed += raw_with_rework(&block.content.text, rework).1;
        }
        if let Some(content) = rework.content(&block.content) {
            block.content = content;
            changed = true;
        }
    }
    if !changed {
        return (text, failed);
    }
    let is_right = |new: &str| read(new).document.same_content(&wanted);
    let new = with_edits(&text, &edits(&text, rework));
    if is_right(&new) {
        return (new, failed);
    }
    // Some paragraph has to be written afresh, such as one with a half bold name.
    let new = write(&wanted, &file.source);
    if is_right(&new) {
        return (new, failed);
    }
    (text, failed + 1)
}

/// The header of a text with the blank lines after it, and the rest.
fn parts(text: &str) -> (&str, &str) {
    let start = body_start(text);
    let blank = text[start..].len() - text[start..].trim_start_matches(['\n', '\r']).len();
    text.split_at(start + blank)
}

/// The text of a file that was changed from `before` to `after`, and then by somebody else to
/// `now`, with the first change taken back as far as it still shows. Says too whether that was
/// everywhere.
pub fn taken_back(now: &str, before: &str, after: &str) -> (String, bool) {
    if now == after {
        return (before.to_owned(), true);
    }
    let ((old_head, old), (new_head, new)) = (parts(before), parts(after));
    let (head, body) = parts(now);
    let (head, is_header_back) = if head == new_head {
        (old_head.to_owned(), true)
    } else {
        header_back(head, old_head, new_head)
    };
    let (body, is_body_back) = lines_back(body, old, new);
    (head + &body, is_header_back && is_body_back)
}

fn header_back(now: &str, before: &str, after: &str) -> (String, bool) {
    let [mut header, was, had] = [now, before, after].map(|t| metadata_of(t).metadata);
    let old = header.clone();
    follow_header(&mut header, &had, &was);
    if header.links == had.links {
        header.links.clone_from(&was.links);
    } else {
        let gone = was.links.iter().filter(|l| !had.links.contains(l));
        let gone = gone.filter(|l| !header.links.contains(l));
        let gone: Vec<Link> = gone.cloned().collect();
        header.links.extend(gone);
    }
    for link in &mut header.links {
        if !old.links.contains(link) {
            // Its number is that in another header.
            link.origin = Origin::default();
        }
    }
    if header == old {
        return (now.to_owned(), true);
    }
    with_metadata(now, &header).map_or_else(|_| (now.to_owned(), false), |text| (text, true))
}

fn lines_back(now: &str, before: &str, after: &str) -> (String, bool) {
    let (was, had): (Vec<&str>, Vec<&str>) = (before.lines().collect(), after.lines().collect());
    if was.len() != had.len() {
        return (now.to_owned(), false);
    }
    // What each line had been that the change has touched.
    let mut lines: HashMap<&str, Vec<&str>> = HashMap::new();
    for (was, had) in was.iter().zip(&had) {
        lines.entry(had).or_default().push(was);
    }
    lines.retain(|had, was| was.iter().any(|w| w != had));
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for line in now.lines() {
        *counts.entry(line).or_default() += 1;
    }
    // One that is no longer there was written in since.
    let mut is_all = lines.keys().all(|line| counts.contains_key(line));
    let mut seen: HashMap<&str, usize> = HashMap::new();
    let mut out = String::with_capacity(now.len());
    for whole in now.split_inclusive('\n') {
        let line = whole.strip_suffix('\n').unwrap_or(whole);
        let line = line.strip_suffix('\r').unwrap_or(line);
        let at = seen.entry(line).or_default();
        let old = lines.get(line).and_then(|all| {
            let is_one = all.iter().all(|w| *w == all[0]);
            // Which is which shows only if they are as many as they were.
            let is_known = is_one || counts.get(line) == Some(&all.len());
            is_known.then(|| all[(*at).min(all.len() - 1)])
        });
        *at += 1;
        is_all &= old.is_some() || !lines.contains_key(line);
        out.push_str(old.unwrap_or(line));
        out.push_str(&whole[line.len()..]);
    }
    (out, is_all)
}

/// How often one of these names stands in the text of a file, as whole words and not in a link.
/// The longest one counts: "Mara Voss" is not "Mara" too.
pub fn mentions(text: &str, names: &[String]) -> usize {
    let start = body_start(text);
    let body = &*with_line_breaks(&text[start..]);
    let mut names: Vec<&str> = names.iter().map(|n| n.trim()).collect();
    names.retain(|n| !n.is_empty() && body.contains(n));
    if names.is_empty() {
        return 0;
    }
    names.sort_by_key(|n| std::cmp::Reverse(n.len()));
    let (mut count, mut links) = (0, 0usize);
    for event in Parser::new_ext(body, options()) {
        match event {
            Event::Start(Tag::Link { .. } | Tag::Image { .. }) => links += 1,
            Event::End(TagEnd::Link | TagEnd::Image) => links = links.saturating_sub(1),
            Event::Text(text) if links == 0 => count += words_in(&text, &names),
            _ => {}
        }
    }
    count
}

fn words_in(text: &str, names: &[&str]) -> usize {
    let is_word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let (mut at, mut count) = (0, 0);
    while let Some(c) = text[at..].chars().next() {
        let rest = &text[at..];
        let starts = !is_word(text[..at].chars().next_back());
        let mut fits = names.iter().filter(|n| rest.starts_with(**n));
        match fits.find(|n| starts && !is_word(rest[n.len()..].chars().next())) {
            Some(name) => {
                count += 1;
                at += name.len();
            }
            None => at += c.len_utf8(),
        }
    }
    count
}
