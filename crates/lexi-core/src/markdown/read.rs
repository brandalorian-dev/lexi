//! Reading Markdown (ADR-0010, "Reading").

use std::borrow::Cow;
use std::ops::Range;

use pulldown_cmark::{Event, HeadingLevel, LinkType, Options, Parser, Tag, TagEnd};

use super::header::{read_style, split};
use super::metadata::yaml_metadata;
use super::saved::{is_blank, is_wordless};
use super::{Group, MarkdownFile, Source};
use crate::block::{BlockContent, BlockKind};
use crate::document::Document;
use crate::format::Format;
use crate::marks::{Marks, Run, Web};

/// The parser's extensions: those whose constructs must be recognised (and kept
/// as raw blocks) rather than read as text, plus strikethrough and wikilinks.
pub(super) fn options() -> Options {
    Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_WIKILINKS
        | Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_TASKLISTS
}

pub(super) fn read(text: &str) -> MarkdownFile {
    let (bom, text) = match text.strip_prefix('\u{feff}') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let crlf = text.find('\n').is_some_and(|i| text[..i].ends_with('\r'));
    let text = normalize_line_endings(text);
    let (header, body) = split_header(&text);

    let items = merge_formats(body, top_level_items(body));
    let mut builder = Builder {
        body,
        pos: 0,
        groups: Vec::new(),
        contents: Vec::new(),
    };
    for item in items {
        if let Some(start) = builder.attached_before(item.range.start) {
            // Text the parser gives no block for (a link reference definition)
            // right before this item can change how the item reads, so both are
            // kept together as one raw block.
            builder.add_raw(start..item.range.end);
            continue;
        }
        if item.footnote && builder.extend_last(&item.range) {
            continue;
        }
        builder.add_between(item.range.start);
        match item.blocks {
            Some(blocks) if !blocks.is_empty() => builder.add(item.range, blocks, &item.parts),
            _ => builder.add_raw(item.range),
        }
    }
    builder.add_between(body.len());
    builder.finish(bom, crlf, header.map(str::to_owned))
}

/// Lone `\r` become `\n`, as when a file is read, and everything stands where it did. The parser
/// does not take two of them for an empty line everywhere.
pub(super) fn with_line_breaks(text: &str) -> Cow<'_, str> {
    let bytes = text.as_bytes();
    let is_lone = |(i, b): (usize, &u8)| *b == b'\r' && bytes.get(i + 1) != Some(&b'\n');
    if !bytes.iter().enumerate().any(is_lone) {
        return Cow::Borrowed(text);
    }
    let mut chars = text.chars().peekable();
    let mut out = String::with_capacity(text.len());
    while let Some(c) = chars.next() {
        let is_lone = c == '\r' && chars.peek() != Some(&'\n');
        out.push(if is_lone { '\n' } else { c });
    }
    Cow::Owned(out)
}

/// `\r\n` and lone `\r` become `\n`.
fn normalize_line_endings(text: &str) -> Cow<'_, str> {
    if text.contains('\r') {
        Cow::Owned(text.replace("\r\n", "\n").replace('\r', "\n"))
    } else {
        Cow::Borrowed(text)
    }
}

/// Splits off a YAML header: a first line `---` and everything up to and
/// including a later line `---` or `...`.
pub(super) fn split_header(text: &str) -> (Option<&str>, &str) {
    let mut lines = text.split_inclusive('\n');
    let Some(first) = lines.next() else {
        return (None, text);
    };
    if first.trim_end_matches([' ', '\t', '\n']) != "---" {
        return (None, text);
    }
    let mut end = first.len();
    for line in lines {
        end += line.len();
        if matches!(line.trim_end_matches([' ', '\t', '\n']), "---" | "...") {
            return (Some(&text[..end]), &text[end..]);
        }
    }
    (None, text)
}

/// One top-level construct of the body.
struct Item {
    range: Range<usize>,
    /// The blocks it reads as, or `None` for a raw block.
    blocks: Option<Vec<BlockContent>>,
    /// For an HTML block that is a format comment: the format.
    format_comment: Option<Format>,
    /// The kind of a paragraph or heading, which a format comment can apply to.
    kind: Option<BlockKind>,
    /// A footnote definition.
    footnote: bool,
    /// For a block quote: the source of each of its paragraphs, from the start
    /// of its first line (its format comment, if any) to its end.
    parts: Vec<Range<usize>>,
}

impl Item {
    fn new(range: Range<usize>, blocks: Option<Vec<BlockContent>>) -> Self {
        Item {
            range,
            blocks,
            format_comment: None,
            kind: None,
            footnote: false,
            parts: Vec::new(),
        }
    }
}

fn top_level_items(body: &str) -> Vec<Item> {
    let mut items = Vec::new();
    let mut depth = 0usize;
    let mut events: Vec<(Event<'_>, Range<usize>)> = Vec::new();
    for (event, range) in Parser::new_ext(body, options()).into_offset_iter() {
        if depth == 0 {
            match event {
                Event::Start(_) => {
                    depth = 1;
                    events.clear();
                    events.push((event, range));
                }
                Event::Rule => {
                    items.push(Item::new(range, Some(vec![BlockContent::scene_break()])))
                }
                _ => items.push(Item::new(range, None)),
            }
            continue;
        }
        match event {
            Event::Start(_) => depth += 1,
            Event::End(_) => depth -= 1,
            _ => {}
        }
        events.push((event, range));
        if depth == 0 {
            items.push(convert(body, &events));
        }
    }
    items
}

/// Reads one top-level construct, from its start event to its end event.
fn convert(body: &str, events: &[(Event<'_>, Range<usize>)]) -> Item {
    let mut range = events[0].1.clone();
    let inner = &events[1..events.len() - 1];
    if let Event::Start(Tag::List(_)) = events[0].0 {
        // A list's range can run on over link reference definitions after its last
        // item, depending on what follows them. End it with its last item, so the
        // definitions are kept as raw blocks of their own whatever follows.
        if let Some(end) = inner.iter().map(|(_, r)| r.end).max() {
            range.end = range.end.min(end.max(range.start));
        }
    }
    let mut item = Item::new(range, None);
    match &events[0].0 {
        Event::Start(Tag::FootnoteDefinition(_)) => item.footnote = true,
        Event::Start(Tag::Paragraph) => {
            item.kind = Some(BlockKind::Paragraph);
            item.blocks = inline(inner, BlockKind::Paragraph).map(|b| vec![b]);
        }
        Event::Start(Tag::Heading { level, .. }) => {
            let kind = BlockKind::Heading(heading_level(*level));
            item.kind = Some(kind);
            item.blocks = inline(inner, kind).map(|b| vec![b]);
        }
        Event::Start(Tag::BlockQuote(None)) => {
            if let Some((blocks, parts)) = quote(body, &item.range, inner) {
                item.blocks = Some(blocks);
                item.parts = parts;
            }
        }
        Event::Start(Tag::HtmlBlock) => {
            let html: String = inner
                .iter()
                .filter_map(|(e, _)| match e {
                    Event::Html(h) => Some(h.as_ref()),
                    _ => None,
                })
                .collect();
            item.format_comment = comment_format(&html);
        }
        _ => {}
    }
    item
}

fn heading_level(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

/// The format in a comment such as `<!-- center; indent: 0in -->`, if `html` is one.
fn comment_format(html: &str) -> Option<Format> {
    Format::parse(html.trim().strip_prefix("<!--")?.strip_suffix("-->")?)
}

/// The paragraphs of a block quote with the source of each (see `Item::parts`),
/// or `None` if it holds anything else.
fn quote(
    body: &str,
    range: &Range<usize>,
    events: &[(Event<'_>, Range<usize>)],
) -> Option<(Vec<BlockContent>, Vec<Range<usize>>)> {
    let line_start = |at: usize| body[..at].rfind('\n').map_or(0, |i| i + 1).max(range.start);
    // Split the quote's events into its direct children.
    let mut children: Vec<&[(Event<'_>, Range<usize>)]> = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    for (i, (event, _)) in events.iter().enumerate() {
        match event {
            Event::Start(_) => {
                if depth == 0 {
                    start = i;
                }
                depth += 1;
            }
            Event::End(_) => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    children.push(&events[start..=i]);
                }
            }
            // Anything outside a child (a rule inside the quote, say).
            _ if depth == 0 => return None,
            _ => {}
        }
    }

    // Text the parser gives no event for, such as a link reference definition,
    // would be lost if the quote were rewritten: only `>` and spaces may lie
    // outside its children.
    let markup_only = |from: usize, to: usize| {
        body.get(from..to)
            .is_some_and(|s| s.chars().all(|c| c == '>' || c.is_ascii_whitespace()))
    };
    let mut covered = range.start;
    for child in &children {
        let r = &child[0].1;
        if r.start < covered || !markup_only(covered, r.start) {
            return None;
        }
        covered = r.end;
    }
    if !markup_only(covered.min(range.end), range.end) {
        return None;
    }

    let mut blocks = Vec::new();
    let mut parts = Vec::new();
    // A pending format comment: the format, where it ends, where its line starts.
    let mut format: Option<(Format, usize, usize)> = None;
    for child in children {
        let range = &child[0].1;
        match &child[0].0 {
            Event::Start(Tag::Paragraph) => {
                if blocks.is_empty() && body[range.clone()].starts_with("[!") {
                    return None; // an Obsidian callout
                }
                let mut block = inline(&child[1..child.len() - 1], BlockKind::BlockQuote)?;
                let mut start = line_start(range.start);
                if let Some((f, end, comment_start)) = format.take() {
                    // The comment must be on the line just before the paragraph.
                    if body[end..range.start].contains('\n') {
                        return None;
                    }
                    block = block.with_format(f).ok()?;
                    start = comment_start;
                }
                let end = range.start + body[range.clone()].trim_end_matches('\n').len();
                blocks.push(block);
                parts.push(start..end);
            }
            Event::Start(Tag::HtmlBlock) if format.is_none() => {
                let html: String = child
                    .iter()
                    .filter_map(|(e, _)| match e {
                        Event::Html(h) => Some(h.as_ref()),
                        _ => None,
                    })
                    .collect();
                if !html.ends_with('\n') {
                    return None;
                }
                format = Some((comment_format(&html)?, range.end, line_start(range.start)));
            }
            _ => return None,
        }
    }
    if format.is_some() || blocks.is_empty() {
        return None;
    }
    Some((blocks, parts))
}

/// The inline content of a paragraph, heading or quote paragraph, or `None` if
/// it holds anything the model cannot (it is then a raw block).
fn inline(events: &[(Event<'_>, Range<usize>)], kind: BlockKind) -> Option<BlockContent> {
    let mut text = String::new();
    let mut runs: Vec<Run> = Vec::new();
    let (mut bold, mut italic, mut underline, mut strike) = (0u32, 0u32, 0u32, 0u32);
    let mut link: Option<String> = None;
    // With where its words start.
    let mut web: Option<(Web, usize)> = None;

    for (event, _) in events {
        let piece: Cow<'_, str> = match event {
            Event::Text(t) => Cow::Borrowed(t.as_ref()),
            Event::SoftBreak => Cow::Borrowed(" "),
            Event::HardBreak if kind.allows_line_breaks() => Cow::Borrowed("\n"),
            Event::Start(Tag::Strong) => {
                bold += 1;
                continue;
            }
            Event::End(TagEnd::Strong) => {
                bold = bold.checked_sub(1)?;
                continue;
            }
            Event::Start(Tag::Emphasis) => {
                italic += 1;
                continue;
            }
            Event::End(TagEnd::Emphasis) => {
                italic = italic.checked_sub(1)?;
                continue;
            }
            Event::Start(Tag::Strikethrough) => {
                strike += 1;
                continue;
            }
            Event::End(TagEnd::Strikethrough) => {
                strike = strike.checked_sub(1)?;
                continue;
            }
            Event::Start(Tag::Link {
                link_type: LinkType::WikiLink { .. },
                dest_url,
                ..
            }) if link.is_none() && web.is_none() => {
                link = Some(dest_url.to_string());
                continue;
            }
            Event::Start(Tag::Link {
                link_type: LinkType::Inline,
                dest_url,
                title,
                ..
            }) if link.is_none() && web.is_none() && Web::is_address(dest_url) => {
                let to = Web {
                    address: dest_url.to_string(),
                    title: title.to_string(),
                };
                web = Some((to, text.len()));
                continue;
            }
            Event::End(TagEnd::Link) if link.is_some() => {
                link = None;
                continue;
            }
            Event::End(TagEnd::Link) if web.is_some() => {
                let (_, start) = web.take()?;
                // Without words the address would be lost.
                if is_wordless(&text[start..]) {
                    return None;
                }
                continue;
            }
            Event::InlineHtml(html) => {
                let counter = match html.trim().to_ascii_lowercase().as_str() {
                    "<b>" | "<strong>" | "</b>" | "</strong>" => &mut bold,
                    "<i>" | "<em>" | "</i>" | "</em>" => &mut italic,
                    "<u>" | "</u>" => &mut underline,
                    "<s>" | "<del>" | "</s>" | "</del>" => &mut strike,
                    _ => return None,
                };
                if html.trim().starts_with("</") {
                    *counter = counter.checked_sub(1)?;
                } else {
                    *counter += 1;
                }
                continue;
            }
            _ => return None,
        };
        let start = text.len();
        text.push_str(&piece);
        let marks = Marks {
            bold: bold > 0,
            italic: italic > 0,
            underline: underline > 0,
            strikethrough: strike > 0,
            link: link.clone(),
            web: web.as_ref().map(|(to, _)| to.clone()),
        };
        runs.push(Run::new(start, text.len(), marks));
    }
    if bold + italic + underline + strike > 0 || link.is_some() || web.is_some() {
        return None;
    }
    // A paragraph with no text (`<b></b>`, say) is kept as written. An empty heading is a
    // heading (`#`).
    if text.is_empty() && !matches!(kind, BlockKind::Heading(_)) {
        return None;
    }
    if is_blank(kind, &text) {
        text.clear();
        runs.clear();
    }
    BlockContent::new(kind, text)
        .and_then(|c| c.with_runs(runs))
        .ok()
}

/// Applies each format comment to the paragraph or heading on the next line. One with
/// settings that a heading cannot have stays a raw block before it.
fn merge_formats(body: &str, items: Vec<Item>) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::with_capacity(items.len());
    let mut iter = items.into_iter().peekable();
    while let Some(item) = iter.next() {
        let format = item.format_comment.clone().filter(|format| {
            body[item.range.clone()].ends_with('\n')
                && iter.peek().is_some_and(|next| {
                    next.kind.is_some_and(|k| format.fits(k))
                        && !body[item.range.end..next.range.start].contains('\n')
                })
        });
        let Some(format) = format else {
            out.push(item);
            continue;
        };
        let next = iter.next().expect("peeked");
        out.push(Item::new(
            item.range.start..next.range.end,
            next.blocks.and_then(|blocks| {
                blocks
                    .into_iter()
                    .map(|b| b.with_format(format.clone()).ok())
                    .collect()
            }),
        ));
    }
    out
}

/// Builds the groups and the document from the items, keeping every byte of the
/// body either in a group's text or in the blank text around groups.
struct Builder<'a> {
    body: &'a str,
    /// Where the last group ended.
    pos: usize,
    groups: Vec<BuiltGroup>,
    contents: Vec<BlockContent>,
}

/// A group before the document exists: its blocks are indexes into `contents`.
struct BuiltGroup {
    gap: String,
    text: String,
    blocks: Range<usize>,
    parts: Vec<(String, String)>,
}

impl Builder<'_> {
    /// Keeps text that is not blank between the last group and `end` (a link
    /// reference definition, say) as a raw block.
    fn add_between(&mut self, end: usize) {
        if end <= self.pos {
            return;
        }
        let between = &self.body[self.pos..end];
        let Some(first) = between.find(|c: char| !c.is_ascii_whitespace()) else {
            return;
        };
        let start = self.pos + between[..first].rfind('\n').map_or(0, |i| i + 1);
        self.add_raw(start..end);
    }

    /// Where text that is not blank starts between the last group and `end`, if
    /// there is some and no blank line separates it from `end`.
    fn attached_before(&self, end: usize) -> Option<usize> {
        if end <= self.pos {
            return None;
        }
        let between = &self.body[self.pos..end];
        let first = between.find(|c: char| !c.is_ascii_whitespace())?;
        let last = between
            .trim_end_matches(|c: char| c.is_ascii_whitespace())
            .len();
        let blank_line = between[last..].matches('\n').count() >= 2;
        (!blank_line).then_some(self.pos + first)
    }

    /// Adds a footnote definition that is indented like code to the raw block before it, and
    /// returns whether it was one. It is a definition only below another one: with other
    /// text between them it would read as code.
    fn extend_last(&mut self, range: &Range<usize>) -> bool {
        let (Some(span), Some(group)) = (self.span(range), self.groups.last_mut()) else {
            return false;
        };
        let line = &self.body[span.clone()];
        let indent = &line[..line.len() - line.trim_start_matches([' ', '\t']).len()];
        let is_code = indent.contains('\t') || indent.len() > 3;
        let is_next = self.body[self.pos..span.start].trim().is_empty();
        let is_raw = |b: &BlockContent| b.kind() == BlockKind::Raw;
        if !is_code || !is_next || !self.contents.last().is_some_and(is_raw) {
            return false;
        }
        let text = &self.body[self.pos - group.text.len()..span.end];
        let Ok(raw) = BlockContent::raw(text) else {
            return false;
        };
        text.clone_into(&mut group.text);
        self.contents.pop();
        self.contents.push(raw);
        self.pos = span.end;
        true
    }

    fn add_raw(&mut self, range: Range<usize>) {
        let Some(span) = self.span(&range) else {
            return;
        };
        if let Ok(raw) = BlockContent::raw(&self.body[span]) {
            self.add(range, vec![raw], &[]);
        }
    }

    /// The group's source for a range: from the start of its line (if only
    /// spaces come before it there) to its end, without the blank lines after it.
    /// Spaces at the end of its last line stay: in a raw block they can matter
    /// (a tab after a table's delimiter row decides whether it is a table).
    fn span(&self, range: &Range<usize>) -> Option<Range<usize>> {
        let start = range.start.clamp(self.pos, self.body.len());
        let line_start = self.body[self.pos..start]
            .rfind('\n')
            .map_or(self.pos, |i| self.pos + i + 1);
        let start = if self.body[line_start..start]
            .bytes()
            .all(|b| b == b' ' || b == b'\t')
        {
            line_start
        } else {
            start
        };
        let end = range.end.clamp(start, self.body.len());
        let mut text = &self.body[start..end];
        loop {
            text = text.trim_end_matches('\n');
            let last_line = text.rfind('\n').map_or(0, |i| i + 1);
            if text[last_line..].bytes().all(|b| b == b' ' || b == b'\t') && !text.is_empty() {
                // A last line of only spaces is blank: drop it too.
                text = &text[..last_line];
            } else {
                break;
            }
        }
        let end = start + text.len();
        (end > start).then_some(start..end)
    }

    /// Adds a group. `parts` is the source of each block of a block quote (see
    /// `Item::parts`); it is kept with the text before each part, so a quote
    /// paragraph that was not edited keeps its source when another one was.
    fn add(&mut self, range: Range<usize>, blocks: Vec<BlockContent>, parts: &[Range<usize>]) {
        let Some(span) = self.span(&range) else {
            return;
        };
        let mut kept_parts = Vec::new();
        if parts.len() == blocks.len() {
            let mut at = span.start;
            for part in parts {
                let start = part.start.clamp(at, span.end);
                let end = part.end.clamp(start, span.end);
                kept_parts.push((
                    self.body[at..start].to_owned(),
                    self.body[start..end].to_owned(),
                ));
                at = end;
            }
        }
        let first = self.contents.len();
        self.groups.push(BuiltGroup {
            gap: self.body[self.pos..span.start].to_owned(),
            text: self.body[span.clone()].to_owned(),
            blocks: first..first + blocks.len(),
            parts: kept_parts,
        });
        self.contents.extend(blocks);
        self.pos = span.end;
    }

    fn finish(self, bom: bool, crlf: bool, header: Option<String>) -> MarkdownFile {
        let trailing = self.body[self.pos..].to_owned();
        let mut document = if self.contents.is_empty() {
            Document::new()
        } else {
            Document::from_contents(self.contents.clone()).unwrap_or_else(|_| Document::new())
        };
        let header_style = header.as_deref().map(read_style).unwrap_or_default();
        document.style = header_style.style.clone();
        let header_metadata = header
            .as_deref()
            .map(|h| yaml_metadata(split(h).1))
            .unwrap_or_default();
        document.metadata = header_metadata.metadata.clone();
        let mut source = Source {
            bom,
            crlf,
            header,
            header_style,
            header_metadata,
            trailing,
            ..Source::default()
        };
        if !self.contents.is_empty() {
            for built in self.groups {
                let blocks = built
                    .blocks
                    .map(|i| {
                        let block = &document.blocks()[i];
                        (block.id(), block.content().clone())
                    })
                    .collect::<Vec<_>>();
                let index = source.groups.len();
                source.starts.insert(blocks[0].0, index);
                if built.parts.len() == blocks.len() {
                    for (k, (id, _)) in blocks.iter().enumerate() {
                        source.parts.insert(*id, (index, k));
                    }
                }
                source.groups.push(Group {
                    gap: built.gap,
                    text: built.text,
                    blocks,
                    parts: built.parts,
                });
            }
        }
        MarkdownFile { document, source }
    }
}
