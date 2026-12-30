//! Writing Markdown (ADR-0010, "Writing").

use std::collections::HashSet;

use super::header::with_style;
use super::{Group, Source, read, saved_form, with_title};
use crate::block::{Block, BlockContent, BlockKind};
use crate::document::{Document, empty_paragraph};
use crate::format::Format;
use crate::marks::{Marks, Run, Web};

/// What was written last, to know whether the blank text read before the next
/// group still applies.
#[derive(Clone, Copy)]
enum Last {
    /// The source group `index`, or a block written in place of it. `exact`: as
    /// read, so the text after it reads as it did.
    Group { index: usize, exact: bool },
    /// Anything else.
    Fresh,
}

pub(super) fn write(doc: &Document, source: &Source) -> String {
    // What cannot be written leaves the header as it is; `Source::check_style` and
    // `Source::check_metadata` tell beforehand.
    let header = with_style(source.header(), &source.header_style, doc.style())
        .unwrap_or_else(|_| source.header.clone());
    let header = source
        .with_metadata(header.as_deref(), doc.metadata())
        .unwrap_or(header);
    let mut w = Writer {
        source,
        out: header.clone().unwrap_or_default(),
        header: header.clone(),
        last: None,
        open_raw: None,
    };
    let blocks = doc.blocks();
    let mut i = 0;
    while i < blocks.len() {
        let starts = source.starts.get(&blocks[i].id()).copied();
        if let Some(g) = starts
            && unchanged(&source.groups[g], &blocks[i..])
        {
            let group = &source.groups[g];
            w.begin(Some(g), true);
            w.out.push_str(&group.text);
            let raw = group.blocks.len() == 1 && group.blocks[0].1.kind() == BlockKind::Raw;
            w.end(
                Last::Group {
                    index: g,
                    exact: true,
                },
                raw.then(|| group.text.clone()),
            );
            i += group.blocks.len();
            continue;
        }
        if blocks[i].kind() == BlockKind::BlockQuote {
            i = w.quote_run(blocks, i);
            continue;
        }
        let content = saved_form(blocks[i].content());
        if blocks.len() == 1 && content == empty_paragraph() {
            // An empty file reads as one empty paragraph.
            break;
        }
        // Written in place of a group of one block, the blank text around it can stay.
        let in_place = starts.filter(|&g| source.groups[g].blocks.len() == 1);
        w.begin(in_place, false);
        w.out.push_str(&write_block(&content));
        let last = match in_place {
            Some(index) => Last::Group {
                index,
                exact: false,
            },
            None => Last::Fresh,
        };
        let raw = content.kind() == BlockKind::Raw;
        w.end(last, raw.then(|| content.text().to_owned()));
        i += 1;
    }
    let mut out = w.finish();
    if let (None, Some(header)) = (source.header(), header)
        && out.len() > header.len()
    {
        // A new header is followed by a blank line.
        out.insert(header.len(), '\n');
    }
    if source.crlf {
        out = out.replace('\n', "\r\n");
    }
    // Without one before it, a mark that is part of the text would be taken for the file's.
    if source.bom || out.starts_with('\u{feff}') {
        out.insert(0, '\u{feff}');
    }
    // As the file was changed on disk: after everything else, so that both are the same.
    if let Some(title) = &source.title
        && let Ok(titled) = with_title(&out, title.as_deref())
    {
        return titled;
    }
    out
}

/// Writes the units of a file (groups as read, or blocks in Lexi's form) and
/// the blank text between them.
struct Writer<'a> {
    source: &'a Source,
    out: String,
    /// The header written, if any.
    header: Option<String>,
    last: Option<Last>,
    /// The text of the last unit if it was a raw block: it may need closing
    /// before anything comes after it.
    open_raw: Option<String>,
}

impl Writer<'_> {
    /// Starts a unit standing for source group `group` (if any; `exact` when as
    /// read). The blank text before it is the group's own when the unit follows
    /// the previous group of the source and that blank text is safe: both
    /// sides as read, or it holds a blank line. Otherwise it is one blank line.
    /// The first unit keeps the blank lines that open the file or follow its
    /// header, whichever block it is.
    fn begin(&mut self, group: Option<usize>, exact: bool) {
        if let Some(raw) = self.open_raw.take()
            && let Some(closing) = closing_line(&raw)
        {
            // Without it, what follows would become part of the raw block.
            self.out.push('\n');
            self.out.push_str(&closing);
        }
        let gap = group.and_then(|g| {
            let (adjacent, previous_exact) = match self.last {
                None => (g == 0, true),
                Some(Last::Group { index, exact }) => (index + 1 == g, exact),
                Some(Last::Fresh) => (false, false),
            };
            let gap = &self.source.groups[g].gap;
            (adjacent && ((exact && previous_exact) || gap.matches('\n').count() >= 2))
                .then_some(gap)
        });
        let gap = gap.or_else(|| {
            let opening = &self.source.groups.first()?.gap;
            (self.last.is_none() && opening.ends_with('\n')).then_some(opening)
        });
        match (gap, self.last) {
            (Some(gap), _) => self.out.push_str(gap),
            (None, Some(_)) => self.out.push_str("\n\n"),
            // The first unit after a header that does not end its line.
            (None, None) if !self.out.is_empty() && !self.out.ends_with('\n') => {
                self.out.push('\n')
            }
            (None, None) => {}
        }
    }

    fn end(&mut self, last: Last, raw: Option<String>) {
        self.last = Some(last);
        self.open_raw = raw;
    }

    /// Writes the block quote paragraphs starting at `blocks[i]` as one quote:
    /// a paragraph that was not edited keeps its source, the others are written
    /// in Lexi's form. Returns the index after the last one.
    fn quote_run(&mut self, blocks: &[Block], i: usize) -> usize {
        let source = self.source;
        let mut j = i + 1;
        while j < blocks.len()
            && blocks[j].kind() == BlockKind::BlockQuote
            && !source
                .starts
                .get(&blocks[j].id())
                .is_some_and(|&g| unchanged(&source.groups[g], &blocks[j..]))
        {
            j += 1;
        }

        let mut previous: Option<(usize, usize)> = None;
        let mut written = false;
        for block in &blocks[i..j] {
            let part = source.parts.get(&block.id()).copied().filter(|&(g, k)| {
                let (id, content) = &source.groups[g].blocks[k];
                // At the start of a quote "[!" would make it a callout.
                let callout = !written && k > 0 && content.text().starts_with("[!");
                *id == block.id() && content == block.content() && !callout
            });
            if let Some((g, k)) = part {
                let (before, text) = &source.groups[g].parts[k];
                if !written {
                    self.begin((k == 0).then_some(g), true);
                    if k == 0 {
                        self.out.push_str(before);
                    }
                } else if k > 0 && previous == Some((g, k - 1)) {
                    self.out.push_str(before);
                } else {
                    self.out.push_str("\n>\n");
                }
                self.out.push_str(text);
                previous = Some((g, k));
            } else {
                if written {
                    self.out.push_str("\n>\n");
                } else {
                    let starts = source.starts.get(&block.id()).copied();
                    self.begin(starts, false);
                }
                self.out
                    .push_str(&write_block(&saved_form(block.content())));
                previous = None;
            }
            written = true;
        }
        let last = match previous {
            Some((g, k)) if k + 1 == source.groups[g].parts.len() => {
                // An empty `>` line at the end can be all that keeps what follows out
                // of the quote.
                let group = &source.groups[g];
                let parts: usize = group.parts.iter().map(|(b, t)| b.len() + t.len()).sum();
                self.out.push_str(group.text.get(parts..).unwrap_or(""));
                Last::Group {
                    index: g,
                    exact: true,
                }
            }
            _ => Last::Fresh,
        };
        self.end(last, None);
        j
    }

    fn finish(mut self) -> String {
        let source = self.source;
        match self.last {
            Some(Last::Group { index, .. }) if index + 1 == source.groups.len() => {
                self.out.push_str(&source.trailing);
            }
            Some(_) => self.out.push('\n'),
            None if source.groups.is_empty() => self.out.push_str(&source.trailing),
            None => {}
        }
        let mut out = self.out;
        if source.header.is_some() && self.header.is_none() {
            // The blank line after a header goes with it.
            out = out.trim_start_matches('\n').to_owned();
        }
        if self.header.is_none() && read::split_header(&out).0.is_some() {
            // The file now starts with a `---` scene break (the blocks before it
            // were deleted), and a later `---` or `...` line would make it read
            // as a header. `***` is the same scene break.
            let end = out.find('\n').unwrap_or(out.len());
            out.replace_range(..end, "***");
        }
        out
    }
}

/// The line that closes a raw block that would otherwise run on to the end of
/// the file (an unclosed code fence, or an HTML block such as an unclosed
/// comment), or `None` if it closes itself.
fn closing_line(raw: &str) -> Option<String> {
    // Each one is tried only once: a long block can have thousands of lines like it.
    let mut seen = HashSet::new();
    let candidates: Vec<String> = raw
        .lines()
        .rev()
        .filter_map(closing_for)
        .filter(|closing| seen.insert(closing.clone()))
        .collect();
    if candidates.is_empty() || !runs_on(raw) {
        return None;
    }
    candidates
        .into_iter()
        .find(|closing| !runs_on(&format!("{raw}\n{closing}")))
}

/// True when a paragraph written after `raw` would be read as part of it.
fn runs_on(raw: &str) -> bool {
    let doc = read::read(&format!("{raw}\n\nx")).document;
    !doc.blocks()
        .last()
        .is_some_and(|b| b.kind() == BlockKind::Paragraph && b.text() == "x")
}

/// The closing line for a block that `line` may open. It is indented like that line: below
/// a list, the block may be part of an item, and the closing line has to be so too.
fn closing_for(line: &str) -> Option<String> {
    let text = line.trim_start_matches(' ');
    let indent = &line[..line.len() - text.len()];
    if indent.len() > 3 {
        return None;
    }
    for fence in ['`', '~'] {
        let n = text.chars().take_while(|&c| c == fence).count();
        if n >= 3 {
            return Some(format!("{indent}{}", fence.to_string().repeat(n)));
        }
    }
    let lower = text.to_ascii_lowercase();
    let closing = if lower.starts_with("<!--") {
        "-->".to_owned()
    } else if lower.starts_with("<?") {
        "?>".to_owned()
    } else if lower.starts_with("<![cdata[") {
        "]]>".to_owned()
    } else if lower.starts_with("<!") && lower[2..].starts_with(|c: char| c.is_ascii_alphabetic()) {
        ">".to_owned()
    } else {
        let name = ["script", "pre", "style", "textarea"]
            .into_iter()
            .find(|name| {
                lower
                    .strip_prefix('<')
                    .and_then(|rest| rest.strip_prefix(name))
                    .is_some_and(|rest| {
                        // The parser takes these for spaces.
                        let ends = [' ', '\t', '\u{b}', '\u{c}', '>'];
                        rest.is_empty() || rest.starts_with(ends)
                    })
            })?;
        format!("</{name}>")
    };
    Some(format!("{indent}{closing}"))
}

/// True when the blocks starting at `blocks[0]` are still the group's blocks, in
/// order and with the content they were read with.
fn unchanged(group: &Group, blocks: &[Block]) -> bool {
    group.blocks.len() <= blocks.len()
        && group
            .blocks
            .iter()
            .zip(blocks)
            .all(|((id, content), block)| *id == block.id() && content == block.content())
}

/// How marks and links are written; each is tried in turn until the block reads
/// back as itself.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    /// `**`, `*`, `<u>`, `~~` and links.
    Markdown,
    /// `<b>`, `<i>`, `<u>`, `<s>` and links.
    Html,
    /// HTML marks, without wikilinks. Whatever is in a web address can be escaped.
    HtmlNoLinks,
    /// The text alone.
    Plain,
}

/// Writes one block (already in its saved form) in Lexi's form, checking that it
/// reads back as the same block.
fn write_block(content: &BlockContent) -> String {
    write_in(content, &[Style::Markdown, Style::Html])
        .or_else(|| write_without_some_links(content))
        .or_else(|| write_in(content, &[Style::HtmlNoLinks]))
        .unwrap_or_else(|| render(content, Style::Plain))
}

/// The block in the first of `styles` that reads back as it.
fn write_in(content: &BlockContent, styles: &[Style]) -> Option<String> {
    styles.iter().find_map(|style| {
        let written = render(content, *style);
        reads_back(&written, &expected(content, *style)).then_some(written)
    })
}

/// How many links are tried one by one.
const LINKS_TRIED: usize = 50;

/// Whether a link's target can start a code span or HTML, which would go on until
/// something after it ends it. Nothing in a target can be escaped.
fn is_risky(run: &Run) -> bool {
    let target = run.marks.link.as_deref();
    target.is_some_and(|t| t.contains(['`', '<']))
}

/// The block without those of its risky links that keep it from reading back. Their text
/// stays.
fn write_without_some_links(content: &BlockContent) -> Option<String> {
    let runs = content.runs();
    let mut kept: Vec<bool> = runs.iter().map(|r| !is_risky(r)).collect();
    if kept.iter().all(|k| *k) {
        return None;
    }
    let write = |kept: &[bool]| {
        let runs = runs.iter().zip(kept).map(|(run, kept)| {
            let mut run = run.clone();
            run.marks.link.take_if(|_| !kept);
            run
        });
        let content = content.clone().with_runs(runs.collect()).ok()?;
        write_in(&content, &[Style::Markdown, Style::Html])
    };
    let mut written = write(&kept);
    // Runs next to each other with the same target are one link.
    let links = (0..runs.len())
        .collect::<Vec<_>>()
        .chunk_by(|a, b| {
            runs[*a].end == runs[*b].start && runs[*a].marks.link == runs[*b].marks.link
        })
        .map(|link| link[0]..link[link.len() - 1] + 1)
        .collect::<Vec<_>>();
    let risky = links.into_iter().filter(|link| is_risky(&runs[link.start]));
    for link in risky.take(LINKS_TRIED) {
        kept[link.clone()].fill(true);
        match write(&kept) {
            Some(with_it) => written = Some(with_it),
            None => kept[link].fill(false),
        }
    }
    written
}

/// What a block written in `style` reads back as.
fn expected(content: &BlockContent, style: Style) -> BlockContent {
    let keep = |marks: &Marks| match style {
        Style::Markdown | Style::Html => marks.clone(),
        Style::HtmlNoLinks => Marks {
            link: None,
            ..marks.clone()
        },
        Style::Plain => Marks::none(),
    };
    let runs = content
        .runs()
        .iter()
        .map(|r| Run::new(r.start, r.end, keep(&r.marks)))
        .collect();
    content
        .clone()
        .with_runs(runs)
        .unwrap_or_else(|_| content.clone())
}

fn reads_back(written: &str, expected: &BlockContent) -> bool {
    // A block can start with a byte order mark of its own, which is only text there.
    let doc = read::read(&format!("\u{feff}{written}")).document;
    doc.len() == 1 && doc.blocks()[0].content() == expected
}

/// The comment before a block with its format, if it has one (ADR-0016).
fn format_comment(content: &BlockContent) -> Option<String> {
    let format = content.format();
    (*format != Format::default()).then(|| format!("<!-- {format} -->"))
}

fn render(content: &BlockContent, style: Style) -> String {
    let comment = format_comment(content);
    let comment = comment.as_deref();
    let mut out = String::new();
    match content.kind() {
        BlockKind::SceneBreak => out.push_str("***"),
        BlockKind::Raw => out.push_str(content.text()),
        BlockKind::Heading(level) => {
            if let Some(c) = comment {
                out.push_str(c);
                out.push('\n');
            }
            for _ in 0..level {
                out.push('#');
            }
            let text = inline(content, style, true);
            if !text.is_empty() {
                out.push(' ');
                out.push_str(&text);
            }
        }
        BlockKind::Paragraph => {
            if let Some(c) = comment {
                out.push_str(c);
                out.push('\n');
            }
            out.push_str(&inline(content, style, false));
        }
        BlockKind::BlockQuote => {
            let text = inline(content, style, false);
            let lines = comment.into_iter().chain(text.split('\n'));
            for (i, line) in lines.enumerate() {
                if i > 0 {
                    out.push('\n');
                }
                out.push_str("> ");
                out.push_str(line);
            }
        }
    }
    out
}

/// The block's text with escapes, marks and links. Line breaks are written as a
/// backslash at the end of the line.
fn inline(content: &BlockContent, style: Style, heading: bool) -> String {
    let text = content.text();
    if text.is_empty() && !heading {
        return "&nbsp;".to_owned();
    }
    let escape = escapes(text, heading);
    // They would end a code span or HTML that a link's target starts, where a backslash
    // does not help.
    let risky = content.runs().iter().any(is_risky);
    let ends_risky = |at: usize| risky && matches!(text.as_bytes()[at], b'`' | b'>');
    let mut pieces = pieces(text, content.runs());
    if matches!(style, Style::HtmlNoLinks | Style::Plain) {
        for (_, marks) in &mut pieces {
            marks.link = None;
        }
    }
    if style == Style::Plain {
        for (_, marks) in &mut pieces {
            *marks = Marks::none();
        }
    }

    let mut out = String::new();
    let mut i = 0;
    while i < pieces.len() {
        let of = pieces[i].1.clone();
        let mut j = i + 1;
        while j < pieces.len() && pieces[j].1.same_link(&of) {
            j += 1;
        }
        let group = &pieces[i..j];
        let start = group[0].0.start;
        if of.is_link() && out.ends_with('!') {
            // "![" would be an image, and "![[" an embed.
            out.pop();
            out.push_str("\\!");
        }
        match (of.link, of.web) {
            (None, None) => write_marked(&mut out, text, group, &escape, style, ends_risky),
            (None, Some(web)) => {
                out.push('[');
                // "[^" would be a footnote.
                write_marked(&mut out, text, group, &escape, style, |at| {
                    (at == start && text[at..].starts_with('^')) || ends_risky(at)
                });
                out.push(']');
                write_destination(&mut out, &web);
            }
            (Some(target), _) => {
                let end = group[group.len() - 1].0.end;
                let is_plain = |(_, m): &(_, Marks)| m.clone().without_link().is_empty();
                let plain = group.iter().all(is_plain);
                out.push_str("[[");
                out.push_str(&target);
                if !(plain && text[start..end] == target) {
                    out.push('|');
                    // The parser ignores a backslash escape right after the `|`,
                    // so an escaped first character is written as an entity.
                    write_marked(&mut out, text, group, &escape, style, |at| {
                        (escape[at] && at == start) || ends_risky(at)
                    });
                }
                out.push_str("]]");
            }
        }
        i = j;
    }
    out
}

/// Writes where a link to the web leads: `(address "title")`.
fn write_destination(out: &mut String, web: &Web) {
    let is_space = |c: char| c.is_whitespace() || c.is_control();
    let mut depth = 0i32;
    let balanced = web.address.chars().all(|c| {
        depth += i32::from(c == '(') - i32::from(c == ')');
        depth >= 0
    }) && depth == 0;
    let bare = balanced && !web.address.contains(is_space);
    out.push_str(if bare { "(" } else { "(<" });
    write_escaped(out, &web.address);
    out.push_str(if bare { "" } else { ">" });
    if !web.title.is_empty() {
        out.push_str(" \"");
        write_escaped(out, &web.title);
        out.push('"');
    }
    out.push(')');
}

/// Text in the destination of a link, whose own characters end nothing there.
fn write_escaped(out: &mut String, text: &str) {
    for (i, c) in text.char_indices() {
        match c {
            '\\' | '<' | '>' | '"' | '`' => out.extend(['\\', c]),
            '&' if looks_like_entity(&text[i + 1..]) => out.push_str("&amp;"),
            c if c.is_control() => out.push_str(&format!("&#{};", u32::from(c))),
            c => out.push(c),
        }
    }
}

/// A link to `target` that shows `words`, which are plain text.
pub(super) fn link_to(target: &str, words: &str) -> Option<String> {
    let marks = Marks {
        link: Some(target.to_owned()),
        ..Marks::none()
    };
    let content = BlockContent::new(BlockKind::Paragraph, words)
        .and_then(|c| c.with_runs(vec![Run::new(0, words.len(), marks)]))
        .ok()?;
    Some(inline(&content, Style::Markdown, false))
}

/// Plain text as it is written in a paragraph.
pub(super) fn plain(words: &str) -> Option<String> {
    let content = BlockContent::paragraph(words).ok()?;
    Some(inline(&content, Style::Markdown, false))
}

/// The text cut at run boundaries, each piece with its marks.
fn pieces(text: &str, runs: &[Run]) -> Vec<(std::ops::Range<usize>, Marks)> {
    let mut out = Vec::new();
    let mut at = 0;
    for run in runs {
        if run.start > at {
            out.push((at..run.start, Marks::none()));
        }
        out.push((run.start..run.end, run.marks.clone()));
        at = run.end;
    }
    if at < text.len() || out.is_empty() {
        out.push((at..text.len(), Marks::none()));
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    Bold,
    Italic,
    Strike,
    Underline,
}

impl Mark {
    const ALL: [Mark; 4] = [Mark::Bold, Mark::Italic, Mark::Strike, Mark::Underline];

    fn on(self, marks: &Marks) -> bool {
        match self {
            Mark::Bold => marks.bold,
            Mark::Italic => marks.italic,
            Mark::Strike => marks.strikethrough,
            Mark::Underline => marks.underline,
        }
    }

    fn open(self, style: Style) -> &'static str {
        match (self, style) {
            (Mark::Bold, Style::Markdown) => "**",
            (Mark::Italic, Style::Markdown) => "*",
            (Mark::Strike, Style::Markdown) => "~~",
            (Mark::Bold, _) => "<b>",
            (Mark::Italic, _) => "<i>",
            (Mark::Strike, _) => "<s>",
            (Mark::Underline, _) => "<u>",
        }
    }

    fn close(self, style: Style) -> &'static str {
        match (self, style) {
            (Mark::Bold, Style::Markdown) => "**",
            (Mark::Italic, Style::Markdown) => "*",
            (Mark::Strike, Style::Markdown) => "~~",
            (Mark::Bold, _) => "</b>",
            (Mark::Italic, _) => "</i>",
            (Mark::Strike, _) => "</s>",
            (Mark::Underline, _) => "</u>",
        }
    }
}

/// Writes pieces of text with their marks, opening and closing delimiters so
/// that they nest.
fn write_marked(
    out: &mut String,
    text: &str,
    pieces: &[(std::ops::Range<usize>, Marks)],
    escape: &[bool],
    style: Style,
    entity: impl Fn(usize) -> bool,
) {
    let mut open: Vec<Mark> = Vec::new();
    for (range, marks) in pieces {
        // Close every mark from the first one that ends here.
        if let Some(k) = open.iter().position(|m| !m.on(marks)) {
            for m in open.drain(k..).rev() {
                out.push_str(m.close(style));
            }
        }
        for m in Mark::ALL {
            if m.on(marks) && !open.contains(&m) {
                out.push_str(m.open(style));
                open.push(m);
            }
        }
        for (i, c) in text[range.clone()].char_indices() {
            let at = range.start + i;
            if c == '\n' {
                out.push_str("\\\n");
                continue;
            }
            if entity(at) {
                out.push_str(&format!("&#{};", u32::from(c)));
                continue;
            }
            if escape[at] {
                out.push('\\');
            }
            out.push(c);
        }
    }
    for m in open.into_iter().rev() {
        out.push_str(m.close(style));
    }
}

/// For each byte offset of `text`, whether the character starting there needs a
/// backslash before it.
fn escapes(text: &str, heading: bool) -> Vec<bool> {
    let mut escape = vec![false; text.len()];
    let bytes = text.as_bytes();
    let mut line_start = true;
    for (i, c) in text.char_indices() {
        if c == '\n' {
            line_start = true;
            continue;
        }
        // Or-ed in: a digit before may already have marked a "." or ")".
        escape[i] |= match c {
            '\\' | '*' | '_' | '`' | '[' | ']' | '<' | '~' | '|' => true,
            '#' => heading || line_start,
            '>' | '-' | '+' | '=' => line_start,
            '&' => looks_like_entity(&text[i + 1..]),
            _ => false,
        };
        if line_start && c.is_ascii_digit() {
            // "1." or "1)" at the start of a line starts a list.
            let digits = bytes[i..].iter().take_while(|b| b.is_ascii_digit()).count();
            if let Some(&b'.' | &b')') = bytes.get(i + digits) {
                escape[i + digits] = true;
            }
        }
        line_start = false;
    }
    escape
}

/// True when the text after an `&` would make it an entity, such as `amp;`.
fn looks_like_entity(rest: &str) -> bool {
    let body = rest.strip_prefix('#').unwrap_or(rest);
    let name = body.bytes().take_while(u8::is_ascii_alphanumeric).count();
    name > 0 && body.as_bytes().get(name) == Some(&b';')
}
