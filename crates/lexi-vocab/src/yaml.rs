//! YAML as a tree in which every text knows its line, and words for the author when it
//! cannot be read. `lexi_core::yaml` changes single entries and has no use for lines.

use saphyr_parser::{Event, Parser, ScalarStyle};

/// How deep lists and entries can be in each other. The format needs six levels.
const MAX_DEPTH: usize = 16;

#[derive(Debug)]
pub struct Node {
    /// Counted from 1. For an empty value it can be a later line than the entry's.
    pub line: usize,
    /// The last line of a text.
    pub last_line: usize,
    /// The first character as written; `None` for an empty value.
    pub first: Option<char>,
    pub kind: Kind,
}

#[derive(Debug)]
pub enum Kind {
    Text(String),
    List(Vec<Node>),
    Entries(Vec<(Node, Node)>),
}

impl Node {
    /// Whether nothing is written here at all.
    pub fn is_blank(&self) -> bool {
        self.first.is_none()
    }
}

/// A line and what is wrong there.
pub type Trouble = (usize, String);

enum Open {
    List(Node, Vec<Node>),
    Entries(Node, Vec<(Node, Node)>, Option<Node>),
}

/// Reads one YAML document. `None` if there is nothing in it.
pub fn parse(text: &str) -> Result<Option<Node>, Trouble> {
    let mut open: Vec<Open> = Vec::new();
    let mut root = None;
    let mut documents = 0;
    // Where the last thing that could be read is, and whether that is a longer text.
    let mut last = Last::default();
    let chars: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    for event in Parser::new_from_str(text) {
        let (event, span) = event.map_err(|e| {
            unclosed(text, &open)
                .unwrap_or_else(|| explain(text, e.marker().line(), e.info(), last))
        })?;
        let line = span.start.line();
        let at = chars.get(span.start.index()).copied();
        let node = |last_line, first, kind| Node {
            line,
            last_line,
            first,
            kind,
        };
        let first = at.and_then(|at| text[at..].chars().next());
        let mark = match &event {
            Event::Scalar(_, _, anchor, tag) => *anchor != 0 || tag.is_some(),
            Event::SequenceStart(anchor, tag) | Event::MappingStart(anchor, tag) => {
                *anchor != 0 || tag.is_some()
            }
            Event::Alias(_) => true,
            _ => false,
        };
        if mark {
            let sign = line_of(text, line)
                .split_whitespace()
                .find(|part| part.starts_with(['&', '!', '*']))
                .and_then(|part| part.chars().next())
                .unwrap_or('&');
            return Err((line, reserved(sign)));
        }
        let done = match event {
            Event::Scalar(value, style, ..) => {
                let blank = span.is_empty() && style == ScalarStyle::Plain;
                let end = span.end.line();
                last = Last {
                    line: if end > line { end + 1 } else { line },
                    quoted: style != ScalarStyle::Plain,
                };
                let first = first.filter(|_| !blank);
                Some(node(end, first, Kind::Text(value.into_owned())))
            }
            Event::SequenceStart(..) => {
                last = Last::at(line);
                open.push(Open::List(
                    node(line, first, Kind::List(vec![])),
                    Vec::new(),
                ));
                None
            }
            Event::MappingStart(..) => {
                last = Last::at(line);
                let start = node(line, first, Kind::Entries(vec![]));
                open.push(Open::Entries(start, Vec::new(), None));
                None
            }
            Event::SequenceEnd | Event::MappingEnd => open.pop().map(|item| match item {
                Open::List(node, items) => Node {
                    kind: Kind::List(items),
                    ..node
                },
                Open::Entries(node, entries, _) => Node {
                    kind: Kind::Entries(entries),
                    ..node
                },
            }),
            Event::DocumentStart(..) => {
                documents += 1;
                if documents > 1 {
                    let message = "\"---\" starts a second document here. Take the line out, or put the rest in a file of its own.";
                    return Err((line, message.into()));
                }
                None
            }
            _ => None,
        };
        if open.len() > MAX_DEPTH {
            return Err((
                line,
                "Too many lists or entries inside each other here.".into(),
            ));
        }
        if let Some(node) = done {
            match open.last_mut() {
                None => root = Some(node),
                Some(Open::List(_, items)) => items.push(node),
                Some(Open::Entries(_, entries, key)) => match key.take() {
                    None => *key = Some(node),
                    Some(name) => entries.push((name, node)),
                },
            }
        }
    }
    Ok(root.filter(|node| !node.is_blank()))
}

#[derive(Clone, Copy, Default)]
struct Last {
    line: usize,
    /// In quotation marks, or a block after `|` or `>`.
    quoted: bool,
}

impl Last {
    fn at(line: usize) -> Self {
        Self {
            line,
            quoted: false,
        }
    }
}

/// A bracket that opens a list or entries and is not closed on its line.
fn unclosed(text: &str, open: &[Open]) -> Option<Trouble> {
    open.iter().find_map(|item| {
        let (Open::List(node, _) | Open::Entries(node, ..)) = item;
        let (sign, end) = match node.first? {
            '[' => ('[', ']'),
            '{' => ('{', '}'),
            _ => return None,
        };
        let line = line_of(text, node.line);
        (!line.contains(end)).then(|| (node.line, not_closed(sign, end)))
    })
}

fn not_closed(sign: char, end: char) -> String {
    format!(
        "There is no \"{end}\" to the \"{sign}\" on this line. If the \"{sign}\" belongs to the text, put quotation marks around it."
    )
}

/// The line with this number, without the spaces around it.
pub fn line_of(text: &str, line: usize) -> &str {
    text.lines()
        .nth(line.saturating_sub(1))
        .unwrap_or("")
        .trim()
}

/// Finds the slip behind an error of the parser, which often names a later line: the
/// slip is after the last thing that could be read.
fn explain(text: &str, error: usize, info: &str, last: Last) -> Trouble {
    let lines: Vec<&str> = text.lines().collect();
    let is_empty = |line: &str| line.trim().is_empty() || line.trim().starts_with('#');
    // An error at the end of the file is about the last line with something on it.
    let mut end = error.clamp(1, lines.len().max(1));
    while end > 1 && lines.get(end - 1).is_none_or(|l| is_empty(l)) {
        end -= 1;
    }
    let first = last.line.clamp(1, end);
    for number in first..=end {
        let line = lines.get(number - 1).copied().unwrap_or("");
        if is_empty(line) {
            continue;
        }
        let read = number == last.line;
        if let Some(message) = slip(line, read, read && last.quoted) {
            return (number, message);
        }
    }
    let line = lines.get(end - 1).copied().unwrap_or("");
    let fits = lines[..end - 1]
        .iter()
        .filter(|l| !is_empty(l))
        .any(|l| starts(l).contains(&indent(line)));
    if !fits && indent(line) > 0 {
        let message =
            "This line does not line up with the lines above it. Check the spaces in front of it.";
        return (end, message.into());
    }
    (end, format!("This line cannot be read as YAML ({info})."))
}

fn indent(line: &str) -> usize {
    line.chars().take_while(|c| *c == ' ').count()
}

/// The columns at which something starts in this line: after the spaces, and after each
/// hyphen.
fn starts(line: &str) -> Vec<usize> {
    let mut at = indent(line);
    let mut found = vec![at];
    let mut rest = line.trim_start_matches(' ');
    while let Some(after) = rest.strip_prefix("- ") {
        let inner = after.trim_start_matches(' ');
        at += rest.len() - inner.len();
        found.push(at);
        rest = inner;
    }
    found
}

/// What is wrong in a line that cannot be read. `read` says that its beginning could be,
/// and `quoted` that this was a text in quotation marks.
fn slip(line: &str, read: bool, quoted: bool) -> Option<String> {
    let spaces = &line[..line.len() - line.trim_start().len()];
    if spaces.contains('\t') {
        return Some("There is a tab in front of this line. Use spaces instead.".into());
    }
    let mut item = line.trim();
    if hyphen_without_space(item) {
        return Some(SPACE_AFTER_HYPHEN.into());
    }
    while let Some(rest) = item.strip_prefix("- ") {
        item = rest.trim_start();
    }
    let value = if item.starts_with(['"', '\'']) {
        None
    } else {
        item.split_once(": ").map(|(_, value)| value.trim())
    };
    if !quoted {
        for part in [Some(item), value].into_iter().flatten() {
            if let Some(message) = bad_start(part) {
                return Some(message);
            }
        }
    }
    if let Some(value) = value
        && !value.starts_with(['"', '\'', '[', '{'])
        && (value.contains(": ") || value.ends_with(':'))
    {
        let value = without_comment(value);
        return Some(format!(
            "A text with a colon in it needs quotation marks: {}",
            quote(value)
        ));
    }
    if read || line.trim_start().starts_with("- ") {
        return None;
    }
    if item.contains(": ") || item.ends_with(':') {
        None
    } else if item.contains(':') {
        Some(SPACE_AFTER_COLON.into())
    } else {
        Some("Start a word with \"- \", or end the name of an entry with a colon.".into())
    }
}

pub const SPACE_AFTER_HYPHEN: &str = "Put a space after the hyphen.";
pub const SPACE_AFTER_COLON: &str = "Put a space after the colon.";

/// Whether a line was meant as an item of a list.
pub fn hyphen_without_space(line: &str) -> bool {
    line.strip_prefix('-')
        .is_some_and(|rest| !rest.is_empty() && !rest.starts_with([' ', '-']))
}

/// What is wrong with a text because of the character it starts with.
fn bad_start(part: &str) -> Option<String> {
    let first = part.chars().next()?;
    let rest = &part[first.len_utf8()..];
    match first {
        '"' | '\'' => {
            let after = closed(part);
            let fine = after.is_some_and(|after| {
                let after = after.trim_start();
                after.is_empty() || after.starts_with(['#', ':', ',', ']', '}'])
            });
            (!fine).then(|| {
                let text = without_comment(part);
                let text = text.strip_suffix(':').unwrap_or(text);
                format!(
                    "YAML takes the quotation mark at the start for the beginning of a quotation. Put quotation marks around all of it: {}",
                    quote(text)
                )
            })
        }
        '[' if !rest.contains(']') => Some(not_closed('[', ']')),
        '{' if !rest.contains('}') => Some(not_closed('{', '}')),
        '*' | '&' | '!' | '%' | '@' | '`' | ']' | '}' | ',' => Some(reserved(first)),
        '|' | '>' if rest.contains(char::is_alphabetic) => Some(reserved(first)),
        _ => None,
    }
}

/// The message for a text that starts with a character that YAML uses itself.
pub fn reserved(first: char) -> String {
    format!(
        "YAML has a use of its own for \"{first}\" at the start. Put quotation marks around the text."
    )
}

fn without_comment(text: &str) -> &str {
    text.find(" #").map_or(text, |at| &text[..at]).trim_end()
}

/// What follows the quotation that `text` starts with; `None` if it does not end.
fn closed(text: &str) -> Option<&str> {
    let mark = text.chars().next()?;
    let mut chars = text.char_indices().skip(1).peekable();
    while let Some((at, c)) = chars.next() {
        if c == '\\' && mark == '"' {
            chars.next();
        } else if c == mark {
            if mark == '\'' && chars.next_if(|(_, next)| *next == mark).is_some() {
                continue;
            }
            return Some(&text[at + 1..]);
        }
    }
    None
}

/// `text` in quotation marks, the simplest way.
fn quote(text: &str) -> String {
    if text.contains(['"', '\\']) {
        format!("'{}'", text.replace('\'', "''"))
    } else {
        format!("\"{text}\"")
    }
}
