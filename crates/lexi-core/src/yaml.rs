//! Reading and changing single entries of a YAML text, such as a file's header, while
//! everything else in it keeps its bytes (ADR-0012, ADR-0014).

use std::ops::Range;

use saphyr_parser::{Event, Parser, ScalarStyle};

/// Why a YAML text, or an entry in it, cannot be read or changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum YamlProblem {
    /// It is not valid YAML.
    Invalid,
    /// The text, or the entry in question, is not a list of named entries, or names
    /// one twice.
    NotEntries,
    /// The change could not be made without changing something else.
    NotWritable,
}

/// A value as YAML: plain when that is safe, else in double quotes.
pub(crate) fn scalar(value: &str) -> String {
    let number = value.starts_with(|c: char| c.is_ascii_digit());
    let plain = value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || " -_.".contains(c))
        && (value.starts_with(|c: char| c.is_ascii_alphabetic())
            || (number && !value.contains([' ', '-', '_'])));
    let word = value.to_ascii_lowercase();
    let reserved = ["true", "false", "null", "yes", "no", "on", "off", "y", "n"];
    if plain && !value.ends_with(' ') && !reserved.contains(&word.as_str()) {
        value.to_owned()
    } else {
        quoted(value)
    }
}

/// A value in double quotes. Characters that would break the line are escaped.
fn quoted(value: &str) -> String {
    let mut out = String::from('"');
    for c in value.chars() {
        match c {
            '\\' | '"' => out.extend(['\\', c]),
            c if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}' | '\u{feff}') => {
                out.push_str(&format!("\\u{:04x}", u32::from(c)));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The length of the quoted value that `text` starts with, quotes included.
fn quoted_end(text: &str) -> Option<usize> {
    let quote = text.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let mut chars = text.char_indices().skip(1).peekable();
    while let Some((i, c)) = chars.next() {
        if c == '\\' && quote == '"' {
            chars.next();
        } else if c == quote {
            // Two single quotes stand for one.
            if quote == '\'' && chars.next_if(|(_, next)| *next == quote).is_some() {
                continue;
            }
            return Some(i + 1);
        }
    }
    None
}

/// The events of a YAML text, each with its byte range.
pub(crate) struct Yaml<'a> {
    pub(crate) text: &'a str,
    pub(crate) events: Vec<(Event<'a>, Range<usize>)>,
}

/// One `key: value` of a mapping, as indices of its events.
#[derive(Clone, Copy)]
pub(crate) struct Entry {
    pub(crate) key: usize,
    pub(crate) value: usize,
    /// The index after the value's last event.
    pub(crate) end: usize,
}

impl<'a> Yaml<'a> {
    pub(crate) fn parse(text: &'a str) -> Result<Self, YamlProblem> {
        // The parser counts characters.
        let bytes: Vec<usize> = text
            .char_indices()
            .map(|(i, _)| i)
            .chain([text.len()])
            .collect();
        let byte = |index: usize| bytes.get(index).copied().unwrap_or(text.len());
        let mut events = Vec::new();
        for item in Parser::new_from_str(text) {
            let (event, span) = item.map_err(|_| YamlProblem::Invalid)?;
            if matches!(
                event,
                Event::Scalar(..)
                    | Event::Alias(_)
                    | Event::MappingStart(..)
                    | Event::MappingEnd
                    | Event::SequenceStart(..)
                    | Event::SequenceEnd
            ) {
                events.push((event, byte(span.start.index())..byte(span.end.index())));
            }
        }
        // The parser reports a document without contents, such as a lone `---`, as one
        // empty value.
        if matches!(events.as_slice(), [(Event::Scalar(..), at)] if at.is_empty()) {
            events.clear();
        }
        let yaml = Self { text, events };
        // One mapping, written as lines, and nothing after it.
        let is_lines =
            matches!(yaml.events.first(), Some((Event::MappingStart(..), at)) if at.is_empty());
        if !yaml.events.is_empty() && !(is_lines && yaml.end_of(0) == yaml.events.len()) {
            return Err(YamlProblem::NotEntries);
        }
        Ok(yaml)
    }

    /// The index after the last event of the node that starts at `i`.
    fn end_of(&self, i: usize) -> usize {
        let mut depth = 0usize;
        for (k, (event, _)) in self.events.iter().enumerate().skip(i) {
            match event {
                Event::MappingStart(..) | Event::SequenceStart(..) => depth += 1,
                Event::MappingEnd | Event::SequenceEnd => depth = depth.saturating_sub(1),
                _ => {}
            }
            if depth == 0 {
                return k + 1;
            }
        }
        self.events.len()
    }

    /// The entries of the mapping that starts at `i`.
    pub(crate) fn entries(&self, i: usize) -> Vec<Entry> {
        let mut entries = Vec::new();
        let mut key = i + 1;
        let end = self.end_of(i);
        while key + 1 < end {
            let value = self.end_of(key);
            let next = self.end_of(value);
            entries.push(Entry {
                key,
                value,
                end: next,
            });
            key = next;
        }
        entries
    }

    pub(crate) fn root(&self) -> Vec<Entry> {
        if self.events.is_empty() {
            Vec::new()
        } else {
            self.entries(0)
        }
    }

    pub(crate) fn name(&self, entry: Entry) -> Option<&str> {
        match &self.events[entry.key].0 {
            Event::Scalar(name, ..) => Some(name),
            _ => None,
        }
    }

    /// The byte range of an entry's value.
    pub(crate) fn value_range(&self, entry: Entry) -> Range<usize> {
        let (last, at) = &self.events[entry.end - 1];
        let start = self.events[entry.value].1.start;
        let closes = matches!(last, Event::MappingEnd | Event::SequenceEnd)
            && self.text[at.start..].starts_with(['}', ']']);
        // The parser counts a comment after a closing bracket or quote as part of it.
        let end = if closes {
            at.start + 1
        } else {
            let value = &self.text[at.clone()];
            // The range of a block value (`|`, `>`) goes on to the next entry.
            let block = matches!(
                last,
                Event::Scalar(_, ScalarStyle::Literal | ScalarStyle::Folded, ..)
            );
            let len = if block {
                Some(value.trim_end().len())
            } else {
                quoted_end(value)
            };
            len.map_or(at.end, |len| at.start + len)
        };
        start..end
    }

    /// Whether nothing is written after the colon.
    pub(crate) fn has_no_value(&self, entry: Entry) -> bool {
        matches!(&self.events[entry.value], (Event::Scalar(..), at) if at.is_empty())
    }

    /// The entry named `name`, or an error if there are two.
    pub(crate) fn find(&self, entries: &[Entry], name: &str) -> Result<Option<Entry>, YamlProblem> {
        let mut found = entries.iter().filter(|e| self.name(**e) == Some(name));
        let first = found.next().copied();
        match found.next() {
            Some(_) => Err(YamlProblem::NotEntries),
            None => Ok(first),
        }
    }

    /// The value of an entry as records, if it is a list of nothing else.
    fn records(&self, entry: Entry) -> Option<Vec<Record>> {
        let text = |i: usize| match &self.events[i].0 {
            Event::Scalar(text, _, _, None) => Some(text.to_string()),
            _ => None,
        };
        let mut records = Vec::new();
        let mut at = entry.value + 1;
        while at + 1 < entry.end {
            if !matches!(self.events[at].0, Event::MappingStart(..)) {
                return None;
            }
            let entries = self.entries(at);
            let record = entries.iter().map(|e| Some((text(e.key)?, text(e.value)?)));
            records.push(record.collect::<Option<Record>>()?);
            at = self.end_of(at);
        }
        Some(records)
    }

    /// Everything but the entry named `except`, for comparing two texts.
    fn others(&self, except: &str) -> Vec<String> {
        self.root()
            .into_iter()
            .filter(|e| self.name(*e) != Some(except))
            .flat_map(|e| &self.events[e.key..e.end])
            .map(|(event, _)| format!("{event:?}"))
            .collect()
    }

    fn line_start(&self, at: usize) -> usize {
        self.text[..at].rfind('\n').map_or(0, |i| i + 1)
    }

    /// The indent of the line an entry starts on, if nothing else is before its key.
    pub(crate) fn indent(&self, entry: Entry) -> Result<&'a str, YamlProblem> {
        let key = self.events[entry.key].1.start;
        let indent = &self.text[self.line_start(key)..key];
        if indent.trim().is_empty() {
            Ok(indent)
        } else {
            Err(YamlProblem::NotWritable)
        }
    }

    /// The lines of entry `k` of `entries`, which end at `limit` at the latest. Blank
    /// and comment lines after it are left out.
    pub(crate) fn lines(&self, entries: &[Entry], k: usize, limit: usize) -> Range<usize> {
        let start_of = |e: &Entry| self.line_start(self.events[e.key].1.start);
        let start = start_of(&entries[k]);
        let limit = entries.get(k + 1).map_or(limit, start_of).max(start);
        let mut end = start;
        let mut at = start;
        for line in self.text[start..limit].split_inclusive('\n') {
            at += line.len();
            let line = line.trim();
            if !line.is_empty() && !line.starts_with('#') {
                end = at;
            }
        }
        start..end
    }

    /// The comment on the line of an entry's key, or behind a value that starts on that
    /// line, with the spaces before it. `colon` is the offset after the colon.
    fn comment_after(&self, entry: Entry, colon: usize) -> &'a str {
        let line_end = |at: usize| {
            self.text[at..]
                .find('\n')
                .map_or(self.text.len(), |i| at + i)
        };
        let value = self.events[entry.value].1.start;
        let from = if self.has_no_value(entry) || value > line_end(colon) {
            colon
        } else {
            self.value_range(entry).end
        };
        let rest = self.text[from..line_end(from)].trim_end();
        if rest.trim_start().starts_with('#') {
            rest
        } else {
            ""
        }
    }

    /// The byte offset after the colon of an entry.
    pub(crate) fn after_colon(&self, entry: Entry) -> Result<usize, YamlProblem> {
        let key_end = self.events[entry.key].1.end;
        let rest = &self.text[key_end..];
        let space = rest.len() - rest.trim_start_matches([' ', '\t']).len();
        if rest[space..].starts_with(':') {
            Ok(key_end + space + 1)
        } else {
            Err(YamlProblem::NotWritable)
        }
    }
}

/// The value of an entry, as far as Lexi's own files use it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Text(String),
    /// A list of texts.
    List(Vec<String>),
    /// A list of records, each with names and texts.
    Records(Vec<Record>),
    /// Something else.
    Other,
}

/// The names and texts of one record, in their order.
pub type Record = Vec<(String, String)>;

/// Reads one entry of a YAML text that is a list of named entries. `None` if it is not
/// there or has no value.
///
/// # Errors
/// [`YamlProblem::Invalid`] or [`YamlProblem::NotEntries`].
pub fn get(text: &str, key: &str) -> Result<Option<Value>, YamlProblem> {
    let yaml = Yaml::parse(text)?;
    let Some(entry) = yaml.find(&yaml.root(), key)? else {
        return Ok(None);
    };
    if yaml.has_no_value(entry) {
        return Ok(None);
    }
    Ok(Some(match &yaml.events[entry.value].0 {
        Event::Scalar(value, ScalarStyle::Plain, _, None)
            if matches!(&**value, "null" | "Null" | "NULL" | "~") =>
        {
            return Ok(None);
        }
        Event::Scalar(value, _, _, None) => Value::Text(value.to_string()),
        Event::SequenceStart(..) => yaml.events[entry.value + 1..entry.end - 1]
            .iter()
            .map(|(event, _)| match event {
                Event::Scalar(value, _, _, None) => Some(value.to_string()),
                _ => None,
            })
            .collect::<Option<_>>()
            .map(Value::List)
            .or_else(|| yaml.records(entry).map(Value::Records))
            .unwrap_or(Value::Other),
        _ => Value::Other,
    }))
}

/// Sets one entry of a YAML text that is a list of named entries, or removes it. All
/// other entries stay as they are written, with the comments around them.
///
/// # Errors
/// The text cannot be read, or the entry not written without changing another.
pub fn set(text: &str, key: &str, value: Option<&Value>) -> Result<String, YamlProblem> {
    let yaml = Yaml::parse(text)?;
    let root = yaml.root();
    let entry = yaml.find(&root, key)?;
    let indent = root.first().map_or(Ok(""), |e| yaml.indent(*e))?;
    // What goes on the line of the key, and the lines below it.
    let (inline, below) = match value {
        None => (String::new(), String::new()),
        Some(Value::Text(value)) => (format!(" {}", scalar(value)), String::new()),
        Some(Value::List(items)) if items.is_empty() => (" []".to_owned(), String::new()),
        Some(Value::Records(records)) => {
            // An empty list, or an empty record, would read back as something else.
            if records.is_empty() || records.iter().any(Vec::is_empty) {
                return Err(YamlProblem::NotWritable);
            }
            let mut lines = String::new();
            for record in records {
                for (i, (name, value)) in record.iter().enumerate() {
                    let mark = if i == 0 { "-" } else { " " };
                    let (name, value) = (scalar(name), scalar(value));
                    lines.push_str(&format!("{indent}  {mark} {name}: {value}\n"));
                }
            }
            (String::new(), lines)
        }
        Some(Value::List(items)) => {
            let line = |item: &String| format!("{indent}  - {}\n", scalar(item));
            (String::new(), items.iter().map(line).collect())
        }
        Some(Value::Other) => return Err(YamlProblem::NotWritable),
    };

    let mut out = text.to_owned();
    match (entry, value) {
        (Some(entry), _) => {
            yaml.indent(entry)?;
            let k = root.iter().position(|e| e.key == entry.key).unwrap_or(0);
            let lines = yaml.lines(&root, k, text.len());
            if value.is_none() {
                out.replace_range(lines, "");
            } else {
                let colon = yaml.after_colon(entry)?;
                let comment = yaml.comment_after(entry, colon);
                // The last lines of a block value can look like comments.
                let mut end = lines.end.max(colon);
                if matches!(yaml.events[entry.value].0, Event::Scalar(..)) {
                    let value_end = yaml.value_range(entry).end;
                    let line_end = text[value_end..].find('\n').map(|i| value_end + i + 1);
                    end = end.max(line_end.unwrap_or(text.len()));
                }
                out.replace_range(colon..end, &format!("{inline}{comment}\n{below}"));
            }
        }
        (None, None) => {}
        (None, Some(_)) => {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(&format!("{indent}{key}:{inline}\n{below}"));
        }
    }

    let refused = |_| YamlProblem::NotWritable;
    let new = Yaml::parse(&out).map_err(refused)?;
    if get(&out, key).map_err(refused)?.as_ref() == value && new.others(key) == yaml.others(key) {
        Ok(out)
    } else {
        Err(YamlProblem::NotWritable)
    }
}
