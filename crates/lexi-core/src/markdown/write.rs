//! Writing Markdown (ADR-0010, "Writing").

use super::{Group, Source, read, saved_form};
use crate::block::{Align, Block, BlockContent, BlockKind};
use crate::document::Document;
use crate::marks::{Marks, Run};

/// What was written last, to know whether the blank lines read before a group
/// still apply.
#[derive(Clone, Copy)]
enum Last {
    Group(usize),
    Fresh,
}

pub(super) fn write(doc: &Document, source: &Source) -> String {
    let mut out = String::new();
    if let Some(header) = &source.header {
        out.push_str(header);
    }
    let separator = |out: &mut String, last: Option<Last>| match last {
        Some(_) => out.push_str("\n\n"),
        None if !out.is_empty() && !out.ends_with('\n') => out.push('\n'),
        None => {}
    };

    let blocks = doc.blocks();
    let mut last: Option<Last> = None;
    let mut i = 0;
    while i < blocks.len() {
        if let Some(&g) = source.starts.get(&blocks[i].id())
            && unchanged(&source.groups[g], &blocks[i..])
        {
            let group = &source.groups[g];
            let adjacent = match last {
                None => g == 0,
                Some(Last::Group(p)) => p + 1 == g,
                Some(Last::Fresh) => false,
            };
            if adjacent {
                out.push_str(&group.gap);
            } else {
                separator(&mut out, last);
            }
            out.push_str(&group.text);
            last = Some(Last::Group(g));
            i += group.blocks.len();
            continue;
        }
        if let Some(content) = saved_form(blocks[i].content()) {
            separator(&mut out, last);
            out.push_str(&write_block(&content));
            last = Some(Last::Fresh);
        }
        i += 1;
    }
    match last {
        Some(Last::Group(g)) if g + 1 == source.groups.len() => out.push_str(&source.trailing),
        Some(_) => out.push('\n'),
        None if source.groups.is_empty() => out.push_str(&source.trailing),
        None => {}
    }

    if source.crlf {
        out = out.replace('\n', "\r\n");
    }
    if source.bom {
        out.insert(0, '\u{feff}');
    }
    out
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
    /// `**`, `*`, `<u>`, `~~` and wikilinks.
    Markdown,
    /// `<b>`, `<i>`, `<u>`, `<s>` and wikilinks.
    Html,
    /// HTML marks, without links.
    HtmlNoLinks,
    /// The text alone.
    Plain,
}

/// Writes one block (already in its saved form) in Lexi's form, checking that it
/// reads back as the same block.
fn write_block(content: &BlockContent) -> String {
    for style in [Style::Markdown, Style::Html, Style::HtmlNoLinks] {
        let written = render(content, style);
        if reads_back(&written, &expected(content, style)) {
            return written;
        }
    }
    render(content, Style::Plain)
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
    let doc = read::read(written).document;
    doc.len() == 1 && doc.blocks()[0].content() == expected
}

fn align_comment(align: Align) -> Option<&'static str> {
    match align {
        Align::Left => None,
        Align::Center => Some("<!-- center -->"),
        Align::Right => Some("<!-- right -->"),
        Align::Justify => Some("<!-- justify -->"),
    }
}

fn render(content: &BlockContent, style: Style) -> String {
    let comment = align_comment(content.align());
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
    let escape = escapes(text, heading);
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
        let target = pieces[i].1.link.clone();
        let mut j = i + 1;
        while j < pieces.len() && pieces[j].1.link == target {
            j += 1;
        }
        let group = &pieces[i..j];
        match target {
            None => write_marked(&mut out, text, group, &escape, style, None),
            Some(target) => {
                let start = group[0].0.start;
                let end = group[group.len() - 1].0.end;
                let plain = group.iter().all(|(_, m)| {
                    Marks {
                        link: None,
                        ..m.clone()
                    }
                    .is_empty()
                });
                // "![[" would be an embed.
                if out.ends_with('!') {
                    out.pop();
                    out.push_str("\\!");
                }
                out.push_str("[[");
                out.push_str(&target);
                if !(plain && text[start..end] == target) {
                    out.push('|');
                    // The parser ignores a backslash escape right after the `|`,
                    // so an escaped first character is written as an entity.
                    write_marked(&mut out, text, group, &escape, style, Some(start));
                }
                out.push_str("]]");
            }
        }
        i = j;
    }
    out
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
    entity_at: Option<usize>,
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
            if escape[at] && entity_at == Some(at) {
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
