//! A small JSON writer for what the editor view reads: blocks, changes and marks.
//! Written by hand to keep the WebAssembly package free of serialization crates.
//! Offsets in the output are UTF-16 code units, as the webview counts them.

use std::fmt::Write;

use lexi_core::markdown::{HeaderMetadata, HeaderProblem, HeaderStyle, RawKind};
use lexi_core::metadata::{Field, Times};
use lexi_core::{
    Block, BlockContent, BlockKind, Coverage, Format, LinkAt, Marks, Metadata, ParagraphSetting,
    SelectionState, Style,
};

use crate::convert::to_utf16;

/// Appends `s` as a JSON string.
pub fn string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn kind_name(kind: BlockKind) -> (&'static str, u8) {
    match kind {
        BlockKind::Paragraph => ("paragraph", 0),
        BlockKind::Heading(level) => ("heading", level),
        BlockKind::BlockQuote => ("quote", 0),
        BlockKind::SceneBreak => ("sceneBreak", 0),
        BlockKind::Raw => ("raw", 0),
    }
}

/// Appends the settings of a paragraph as a JSON object: their names and values as in the
/// file, such as `{"indent":"0.5in","line-spacing":"1"}`.
fn settings(out: &mut String, format: &Format) {
    out.push('{');
    let mut comma = "";
    for setting in ParagraphSetting::ALL {
        if let Some(value) = format.text(setting) {
            let _ = write!(out, "{comma}\"{}\":", setting.key());
            string(out, &value);
            comma = ",";
        }
    }
    out.push('}');
}

/// Appends the fields of `marks` (without braces).
fn mark_fields(out: &mut String, marks: &Marks) {
    let _ = write!(
        out,
        "\"bold\":{},\"italic\":{},\"underline\":{},\"strikethrough\":{},\"link\":",
        marks.bold, marks.italic, marks.underline, marks.strikethrough
    );
    match &marks.link {
        Some(target) => string(out, target),
        None => out.push_str("null"),
    }
    out.push_str(",\"web\":");
    match &marks.web {
        Some(web) => {
            out.push_str("{\"address\":");
            string(out, &web.address);
            out.push_str(",\"title\":");
            string(out, &web.title);
            out.push('}');
        }
        None => out.push_str("null"),
    }
}

/// Appends a link in the text as a JSON object: `{"block","start","end",marks...}`, or null.
/// `start` and `end` are UTF-16 offsets in `text`, that of its block.
pub fn link(out: &mut String, link: Option<&LinkAt>, text: &str) {
    let Some(link) = link else {
        out.push_str("null");
        return;
    };
    let (start, end) = (to_utf16(text, link.start), to_utf16(text, link.end));
    let _ = write!(
        out,
        "{{\"block\":{},\"start\":{start},\"end\":{end},",
        link.block.0
    );
    mark_fields(out, &link.to);
    out.push('}');
}

/// Appends `marks` as a JSON object.
pub fn marks(out: &mut String, marks: &Marks) {
    out.push('{');
    mark_fields(out, marks);
    out.push('}');
}

/// Appends the state of the selection as a JSON object:
/// `{"bold","italic","underline","strikethrough":"all"|"some"|"none",
/// "kinds":[{"kind","level"}],"aligns":[names],"paragraphs":[{"settings","startsFlush"}],"canUndo","canRedo"}`.
pub fn selection_state(out: &mut String, state: &SelectionState, can_undo: bool, can_redo: bool) {
    let name = |coverage| match coverage {
        Coverage::All => "all",
        Coverage::Some => "some",
        Coverage::None => "none",
    };
    let _ = write!(
        out,
        "{{\"bold\":\"{}\",\"italic\":\"{}\",\"underline\":\"{}\",\"strikethrough\":\"{}\",\"kinds\":[",
        name(state.bold),
        name(state.italic),
        name(state.underline),
        name(state.strikethrough)
    );
    for (i, kind) in state.kinds.iter().enumerate() {
        let (kind, level) = kind_name(*kind);
        let comma = if i > 0 { "," } else { "" };
        let _ = write!(out, "{comma}{{\"kind\":\"{kind}\",\"level\":{level}}}");
    }
    out.push_str("],\"aligns\":[");
    for (i, align) in state.aligns.iter().enumerate() {
        let comma = if i > 0 { "," } else { "" };
        let _ = write!(out, "{comma}\"{}\"", align.name());
    }
    out.push_str("],\"paragraphs\":[");
    for (i, paragraph) in state.settings.iter().enumerate() {
        out.push_str(if i > 0 {
            ",{\"settings\":"
        } else {
            "{\"settings\":"
        });
        settings(out, &paragraph.format);
        let _ = write!(out, ",\"startsFlush\":{}}}", paragraph.starts_flush);
    }
    let _ = write!(out, "],\"canUndo\":{can_undo},\"canRedo\":{can_redo}}}");
}

fn strings(out: &mut String, all: &[String]) {
    out.push('[');
    for (i, text) in all.iter().enumerate() {
        out.push_str(if i > 0 { "," } else { "" });
        string(out, text);
    }
    out.push(']');
}

fn string_or_null(out: &mut String, text: Option<&str>) {
    match text {
        Some(text) => string(out, text),
        None => out.push_str("null"),
    }
}

fn problem_name(problem: Option<&HeaderProblem>) -> &'static str {
    match problem {
        None => "null",
        Some(HeaderProblem::Invalid) => "\"invalid\"",
        Some(HeaderProblem::NotEntries | HeaderProblem::NotWritable) => "\"notEntries\"",
    }
}

/// Appends what a file says about itself as a JSON object:
/// `{"summary","tags":[texts],"keywords":[texts],"names":[{"name","kind","after","until"}],
/// "links":[{"target","kind","note","after","until"}],"fields":[{"name","value","groups"}],
/// "history":[{"until","note","fields"}],
/// "unusable":[entries],"problem":"invalid"|"notEntries"|null}`. The entries have their names
/// in the header.
pub fn metadata(out: &mut String, metadata: &Metadata, header: &HeaderMetadata) {
    out.push_str("{\"summary\":");
    string_or_null(out, metadata.summary.as_deref());
    out.push_str(",\"tags\":");
    strings(out, &metadata.tags);
    out.push_str(",\"keywords\":");
    strings(out, &metadata.keywords);
    out.push_str(",\"names\":");
    let names = metadata.names.iter();
    pairs(
        out,
        ["name", "kind", "after", "until", "underline"],
        names.map(|n| {
            let Times { after, until } = &n.times;
            let times = [after.as_deref(), until.as_deref()];
            let underline = n.underline.map(|on| if on { "yes" } else { "no" });
            let [after, until] = times;
            [
                n.name.as_deref(),
                n.kind.as_deref(),
                after,
                until,
                underline,
            ]
        }),
    );
    out.push_str(",\"links\":");
    let links = metadata.links.iter();
    pairs(
        out,
        ["target", "kind", "note", "after", "until"],
        links.map(|l| {
            let (kind, note) = (l.kind.as_deref(), l.note.as_deref());
            let Times { after, until } = &l.times;
            [
                Some(l.target()),
                kind,
                note,
                after.as_deref(),
                until.as_deref(),
            ]
        }),
    );
    out.push_str(",\"fields\":");
    fields(out, &metadata.fields);
    out.push_str(",\"history\":[");
    for (i, past) in metadata.history.iter().enumerate() {
        out.push_str(if i > 0 { ",{\"until\":" } else { "{\"until\":" });
        string(out, &past.until);
        out.push_str(",\"note\":");
        string_or_null(out, past.note.as_deref());
        out.push_str(",\"fields\":");
        fields(out, &past.fields);
        out.push('}');
    }
    out.push(']');
    out.push_str(",\"unusable\":");
    let unusable = header.unusable.iter().map(|e| e.key().to_owned());
    strings(out, &unusable.collect::<Vec<_>>());
    let _ = write!(
        out,
        ",\"problem\":{}}}",
        problem_name(header.problem.as_ref())
    );
}

/// Appends a list of objects that have two texts, or null for one.
/// Each with its groups, which have fields too.
fn fields(out: &mut String, all: &[Field]) {
    out.push('[');
    for (i, field) in all.iter().enumerate() {
        out.push_str(if i > 0 { "," } else { "" });
        out.push_str("{\"name\":");
        string(out, &field.name);
        out.push_str(",\"value\":");
        string_or_null(out, field.value.as_deref());
        out.push_str(",\"groups\":[");
        for (i, group) in field.groups.iter().enumerate() {
            out.push_str(if i > 0 { "," } else { "" });
            fields(out, &group.fields);
        }
        out.push_str("]}");
    }
    out.push(']');
}

fn pairs<'a, const N: usize>(
    out: &mut String,
    keys: [&str; N],
    items: impl Iterator<Item = [Option<&'a str>; N]>,
) {
    out.push('[');
    for (i, values) in items.enumerate() {
        out.push_str(if i > 0 { ",{" } else { "{" });
        for (k, value) in values.into_iter().enumerate() {
            let comma = if k > 0 { "," } else { "" };
            let _ = write!(out, "{comma}\"{}\":", keys[k]);
            string_or_null(out, value);
        }
        out.push('}');
    }
    out.push(']');
}

/// Appends the style of a file, with `defaults` for what it does not set, as a JSON object:
/// `{"font","size","indent":{"value","unit","points"},"lineSpacing","paragraphSpacing",
/// "isDefault","unusable":[names],"problem":"invalid"|"notEntries"|null}`. Size and paragraph spacing are in points.
/// `unusable` names settings whose value in the header Lexi cannot use; `problem` is
/// set when the header's style can be neither read nor changed. `isDefault`: the file sets
/// nothing.
pub fn style(out: &mut String, style: &Style, defaults: &Style, header: &HeaderStyle) {
    // A setting that was changed since no longer has the value in the header.
    let unusable: Vec<String> = header
        .unusable
        .iter()
        .filter(|s| style.text(**s).is_none() && !style.is_dropped(**s))
        .map(|s| format!("\"{}\"", s.key()))
        .collect();
    let is_default = unusable.is_empty() && style.is_empty();
    let style = style.over(defaults);
    let indent = style.indent();
    let problem = problem_name(header.problem.as_ref());
    out.push_str("{\"font\":");
    string(out, style.font());
    let _ = write!(
        out,
        concat!(
            ",\"size\":{},\"indent\":{{\"value\":{},\"unit\":\"{}\",\"points\":{}}},",
            "\"lineSpacing\":{},\"paragraphSpacing\":{},\"isDefault\":{},",
            "\"unusable\":[{}],\"problem\":{}}}"
        ),
        style.size().points(),
        indent.value,
        indent.unit.name(),
        indent.points(),
        style.line_spacing(),
        style.paragraph_spacing().points(),
        is_default,
        unusable.join(","),
        problem
    );
}

/// Appends a block as a JSON object:
/// `{"id","kind","level","align","text","runs":[{"start","end",marks...}]}`. A raw
/// block also has `"raw":"list"|"table"|"code"|"image"|"other"`, what it holds, and a
/// paragraph or quote with settings of its own `"settings"`.
pub fn block(out: &mut String, block: &Block) {
    let _ = write!(out, "{{\"id\":{},", block.id().0);
    block_fields(out, block.content());
}

/// Appends a block that is in no document, as for [`block`] but without an id.
pub fn content(out: &mut String, content: &BlockContent) {
    out.push('{');
    block_fields(out, content);
}

/// Appends the fields of a block after its id, and the closing brace.
fn block_fields(out: &mut String, block: &BlockContent) {
    let (kind, level) = kind_name(block.kind());
    let _ = write!(
        out,
        "\"kind\":\"{kind}\",\"level\":{level},\"align\":\"{}\",",
        block.align().name()
    );
    if block.format().has_settings() {
        out.push_str("\"settings\":");
        settings(out, block.format());
        out.push(',');
    }
    out.push_str("\"text\":");
    string(out, block.text());
    out.push_str(",\"runs\":[");
    for (i, run) in block.runs().iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "{{\"start\":{},\"end\":{},",
            to_utf16(block.text(), run.start),
            to_utf16(block.text(), run.end)
        );
        mark_fields(out, &run.marks);
        out.push('}');
    }
    out.push(']');
    if block.kind() == BlockKind::Raw {
        let holds = match RawKind::of(block.text()) {
            RawKind::List => "list",
            RawKind::Table => "table",
            RawKind::Code => "code",
            RawKind::Image => "image",
            RawKind::Other => "other",
        };
        let _ = write!(out, ",\"raw\":\"{holds}\"");
    }
    out.push('}');
}

#[cfg(test)]
mod tests {
    use super::*;
    use lexi_core::{BlockContent, Document, Run};

    #[test]
    fn escapes_strings() {
        let mut out = String::new();
        string(&mut out, "a\"b\\c\nd\u{1}é🙂");
        assert_eq!(out, r#""a\"b\\c\nd\u0001é🙂""#);
    }

    #[test]
    fn says_what_a_raw_block_holds() {
        let doc = Document::from_contents(vec![BlockContent::raw("- a").unwrap()]).unwrap();
        let mut out = String::new();
        block(&mut out, &doc.blocks()[0]);
        assert_eq!(
            out,
            concat!(
                r#"{"id":1,"kind":"raw","level":0,"align":"left","text":"- a","#,
                r#""runs":[],"raw":"list"}"#
            )
        );
    }

    #[test]
    fn writes_the_settings_of_a_paragraph() {
        let format =
            Format::parse("right; paragraph-spacing: 6; font: A \"b\"; indent: -.5in").unwrap();
        let quote = BlockContent::quote("a").unwrap();
        let mut out = String::new();
        content(&mut out, &quote.with_format(format).unwrap());
        assert_eq!(
            out,
            concat!(
                r#"{"kind":"quote","level":0,"align":"right","#,
                r#""settings":{"font":"A \"b\"","indent":"-0.5in","paragraph-spacing":"6pt"},"#,
                r#""text":"a","runs":[]}"#
            )
        );
    }

    #[test]
    fn writes_a_block_with_utf16_offsets() {
        let content = BlockContent::heading(2, "é🙂x")
            .unwrap()
            .with_runs(vec![Run::new(2, 7, Marks::bold())])
            .unwrap();
        let doc = Document::from_contents(vec![content]).unwrap();
        let mut out = String::new();
        block(&mut out, &doc.blocks()[0]);
        assert_eq!(
            out,
            concat!(
                r#"{"id":1,"kind":"heading","level":2,"align":"left","text":"é🙂x","runs":["#,
                r#"{"start":1,"end":4,"bold":true,"italic":false,"underline":false,"#,
                r#""strikethrough":false,"link":null,"web":null}]}"#
            )
        );
    }
}
