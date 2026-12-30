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

/// A value as YAML, for an entry whose own lines start with `indent`: text of several
/// lines as a block (`|-`) where that keeps it exactly.
fn written(value: &str, indent: &str) -> String {
    let is_plain = |c: char| {
        c == '\n' || !(c.is_control() || matches!(c, '\u{2028}' | '\u{2029}' | '\u{feff}'))
    };
    let is_block = value.contains('\n')
        && !value.starts_with([' ', '\t', '\n'])
        && !value.ends_with([' ', '\t', '\n'])
        && value.chars().all(is_plain);
    if !is_block {
        return scalar(value);
    }
    let mut out = String::from("|-");
    for line in value.split('\n') {
        out.push('\n');
        if !line.is_empty() {
            out.extend([indent, "  ", line]);
        }
    }
    out
}

/// The text without the white space at its end that YAML does not count as text. A no-break
/// space, for one, is text.
fn bare(text: &str) -> &str {
    text.trim_end_matches([' ', '\t', '\r', '\n'])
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
            let end = || quoted_end(value).map(|len| at.start + len);
            self.block_end(entry.end - 1).or_else(end).unwrap_or(at.end)
        };
        start..end
    }

    /// Where the last line of the block value (`|`, `>`) at `i` ends; `None` if it is none.
    /// The parser's range goes on to the next entry. Blank lines after the text count only
    /// where they are part of it (`|+`).
    fn block_end(&self, i: usize) -> Option<usize> {
        let (event, at) = &self.events[i];
        let is_block = matches!(
            event,
            Event::Scalar(_, ScalarStyle::Literal | ScalarStyle::Folded, ..)
        );
        if !is_block {
            return None;
        }
        let mut block = &self.text[at.clone()];
        // The indent of the next entry.
        let last = block.rfind('\n').map_or(block.len(), |i| i + 1);
        if at.end < self.text.len() && block[last..].trim_matches(' ').is_empty() {
            block = &block[..last];
        }
        let first = block.lines().next().unwrap_or("");
        let keeps_blank = first.split('#').next().unwrap_or(first).contains('+');
        let line_end = |text: &str| text.strip_suffix('\n').map(str::len);
        let mut len = line_end(block).unwrap_or(block.len());
        loop {
            len -= usize::from(block[..len].ends_with('\r'));
            match line_end(&block[..len]) {
                Some(shorter) if !keeps_blank => len = shorter,
                _ => return Some(at.start + len),
            }
        }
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

    /// The text of the node at `i`, if it is one.
    pub(crate) fn text_at(&self, i: usize) -> Option<&str> {
        match &self.events[i].0 {
            Event::Scalar(text, _, _, None) => Some(text),
            _ => None,
        }
    }

    /// Whether an entry has no value, or says so.
    pub(crate) fn is_null(&self, entry: Entry) -> bool {
        self.has_no_value(entry)
            || matches!(&self.events[entry.value].0, Event::Scalar(value, ScalarStyle::Plain, _, None)
                if matches!(&**value, "null" | "Null" | "NULL" | "~"))
    }

    /// Where each item of the list at `i` starts; `None` if it is no list.
    pub(crate) fn items(&self, i: usize) -> Option<Vec<usize>> {
        if !matches!(self.events[i].0, Event::SequenceStart(..)) {
            return None;
        }
        let end = self.end_of(i) - 1;
        let mut at = i + 1;
        let mut items = Vec::new();
        while at < end {
            items.push(at);
            at = self.end_of(at);
        }
        Some(items)
    }

    /// The entries of the node at `i`; `None` if it is no mapping.
    pub(crate) fn mapping(&self, i: usize) -> Option<Vec<Entry>> {
        matches!(self.events[i].0, Event::MappingStart(..)).then(|| self.entries(i))
    }

    /// What an entry holds, for comparing.
    fn contents(&self, entry: Entry) -> Vec<String> {
        self.events[entry.key..entry.end]
            .iter()
            .map(|(event, _)| format!("{event:?}"))
            .collect()
    }

    /// Entry `k` of a mapping as it is written, for a place where its key stands at `column`.
    /// `limit` is where the mapping ends at the latest.
    fn source(
        &self,
        entries: &[Entry],
        k: usize,
        limit: usize,
        column: usize,
    ) -> Result<String, YamlProblem> {
        let entry = entries[k];
        let start = self.events[entry.key].1.start;
        let colon = self.after_colon(entry)?;
        let value = &self.events[entry.value];
        let is_flow = self.text[value.1.start..].starts_with(['{', '[']);
        let block = self.block_end(entry.value);
        let is_scalar = matches!(value.0, Event::Scalar(..) | Event::Alias(_));
        // Whether its lines are nested by their indent.
        let is_nested = block.is_some() || !(is_scalar || is_flow);
        let source = if self.has_no_value(entry) {
            &self.text[start..colon]
        } else if let Some(end) = block {
            &self.text[start..end]
        } else if is_nested {
            let lines = &self.text[start..self.lines(entries, k, limit).end];
            lines.strip_suffix('\n').unwrap_or(lines)
        } else {
            let end = self.value_range(entry).end + self.comment_after(entry, colon).len();
            bare(&self.text[start..end])
        };

        let old = start - self.line_start(start);
        let mut out = String::with_capacity(source.len());
        for (i, line) in source.split('\n').enumerate() {
            let text = line.trim_start_matches(' ');
            if i > 0 {
                out.push('\n');
            }
            if i == 0 || matches!(text, "" | "\r") && line.len() == text.len() {
                out.push_str(line);
                continue;
            }
            let indent = line.len() - text.len();
            let indent = if is_nested {
                (indent + column).saturating_sub(old)
            } else {
                indent.max(column + 1)
            };
            out.extend(std::iter::repeat_n(' ', indent));
            out.push_str(text);
        }
        Ok(out)
    }

    /// The start of the line with the dash of the list item whose contents start at `at`.
    fn item_line(&self, at: usize) -> usize {
        let mut line = self.line_start(at);
        while line > 0 && !self.text[line..].trim_start_matches(' ').starts_with('-') {
            line = self.line_start(line - 1);
        }
        line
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

    /// The indent of the entries of the text. One with a `?` before its key does not show it.
    fn root_indent(&self) -> &'a str {
        let mut root = self.root().into_iter();
        root.find_map(|e| self.indent(e).ok()).unwrap_or("")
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
            let line = bare(line).trim_start_matches([' ', '\t']);
            if !line.is_empty() && !line.starts_with('#') {
                end = at;
            }
        }
        // The last lines of a block value can look like comments.
        let entry = entries[k];
        let block = (entry.key..entry.end).rev().find_map(|i| self.block_end(i));
        if let Some(last) = block.filter(|last| *last > end) {
            let rest = &self.text[last..limit.max(last)];
            end = last + rest.find('\n').map_or(rest.len(), |i| i + 1);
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
        let rest = bare(&self.text[from..line_end(from)]);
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
    if yaml.is_null(entry) {
        return Ok(None);
    }
    Ok(Some(match &yaml.events[entry.value].0 {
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
    let indent = yaml.root_indent();
    // What goes on the line of the key, and the lines below it.
    let new = match value {
        None => None,
        Some(Value::Text(value)) => Some((format!(" {}", written(value, indent)), String::new())),
        Some(Value::List(items)) if items.is_empty() => Some((" []".to_owned(), String::new())),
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
            Some((String::new(), lines))
        }
        Some(Value::List(items)) => {
            let line = |item: &String| format!("{indent}  - {}\n", scalar(item));
            Some((String::new(), items.iter().map(line).collect()))
        }
        Some(Value::Other) => return Err(YamlProblem::NotWritable),
    };
    let new = new.as_ref().map(|(inline, below)| (&**inline, &**below));
    let out = yaml.replaced(key, new)?;
    if get(&out, key)
        .map_err(|_| YamlProblem::NotWritable)?
        .as_ref()
        == value
    {
        Ok(out)
    } else {
        Err(YamlProblem::NotWritable)
    }
}

impl Yaml<'_> {
    /// The entry `key` of the mapping in the entry `within`, as a YAML text of its own. `None`
    /// if it is not there.
    pub(crate) fn alone(&self, within: &str, key: &str) -> Result<Option<String>, YamlProblem> {
        let root = self.root();
        let Some(outer) = self.find(&root, within)? else {
            return Ok(None);
        };
        let entries = self.mapping(outer.value).unwrap_or_default();
        let Some(k) = entries.iter().position(|e| self.name(*e) == Some(key)) else {
            return Ok(None);
        };
        let at = root.iter().position(|e| e.key == outer.key).unwrap_or(0);
        let limit = self.lines(&root, at, self.text.len()).end;
        Ok(Some(format!("{}\n", self.source(&entries, k, limit, 0)?)))
    }

    /// Where each item of the list in the entry `key` starts, with where it ends at the latest.
    /// `None` if it is no list.
    pub(crate) fn items_with_ends(&self, key: &str) -> Option<Vec<(usize, usize)>> {
        let root = self.root();
        let entry = self.find(&root, key).ok()??;
        let at = root.iter().position(|e| e.key == entry.key)?;
        let items = self.items(entry.value)?;
        let next = items.iter().skip(1);
        let ends = next.map(|i| self.item_line(self.events[*i].1.start));
        let ends: Vec<usize> = ends
            .chain([self.lines(&root, at, self.text.len()).end])
            .collect();
        Some(items.into_iter().zip(ends).collect())
    }

    /// The entry `key` of the mapping at `item`, which ends at `limit` at the latest, as a YAML
    /// text of its own. `None` if it is not there.
    pub(crate) fn alone_in(
        &self,
        item: usize,
        limit: usize,
        key: &str,
    ) -> Result<Option<String>, YamlProblem> {
        let entries = self.mapping(item).unwrap_or_default();
        let Some(k) = entries.iter().position(|e| self.name(*e) == Some(key)) else {
            return Ok(None);
        };
        Ok(Some(format!("{}\n", self.source(&entries, k, limit, 0)?)))
    }

    /// The text with entry `key` holding what is given: what goes on its line, and the
    /// lines below that. Without it, the entry goes.
    fn replaced(&self, key: &str, new: Option<(&str, &str)>) -> Result<String, YamlProblem> {
        let text = self.text;
        let root = self.root();
        let mut out = text.to_owned();
        match (self.find(&root, key)?, new) {
            (Some(entry), new) => {
                self.indent(entry)?;
                let k = root.iter().position(|e| e.key == entry.key).unwrap_or(0);
                let lines = self.lines(&root, k, text.len());
                let mut end = lines.end;
                if matches!(self.events[entry.value].0, Event::Scalar(..)) {
                    let value_end = self.value_range(entry).end;
                    let line_end = text[value_end..].find('\n').map(|i| value_end + i + 1);
                    end = end.max(line_end.unwrap_or(text.len()));
                }
                if let Some((inline, below)) = new {
                    let colon = self.after_colon(entry)?;
                    let comment = self.comment_after(entry, colon);
                    // Behind the first line of a block, as the others are its text.
                    let (first, rest) = inline.split_once('\n').unwrap_or((inline, ""));
                    let rest = if rest.is_empty() {
                        String::new()
                    } else {
                        format!("{rest}\n")
                    };
                    let new = format!("{first}{comment}\n{rest}{below}");
                    out.replace_range(colon..end.max(colon), &new);
                } else {
                    out.replace_range(lines.start..end, "");
                }
            }
            (None, None) => {}
            (None, Some((inline, below))) => {
                let indent = self.root_indent();
                if !out.is_empty() && !out.ends_with('\n') {
                    out.push('\n');
                }
                out.push_str(&format!("{indent}{key}:{inline}\n{below}"));
            }
        }
        let new = Yaml::parse(&out).map_err(|_| YamlProblem::NotWritable)?;
        if new.others(key) == self.others(key) {
            Ok(out)
        } else {
            Err(YamlProblem::NotWritable)
        }
    }
}

/// One entry of a mapping as it is to be.
#[derive(Clone, Debug)]
pub(crate) enum Part {
    /// The entry with this place in the mapping that is there: exactly as it is written.
    Kept(usize),
    Text(&'static str, String),
    Switch(&'static str, bool),
    /// An entry with a name of the user's.
    Named(String, String),
    /// One with entries in it: a YAML text that holds nothing else.
    Whole(String),
}

impl Part {
    /// As written in lines that start with `indent`.
    fn written(&self, indent: &str) -> Option<String> {
        match self {
            Self::Kept(_) | Self::Whole(_) => None,
            Self::Text(name, value) => Some(format!("{name}: {}", written(value, indent))),
            Self::Switch(name, value) => Some(format!("{name}: {value}")),
            Self::Named(name, value) => {
                Some(format!("{}: {}", scalar(name), written(value, indent)))
            }
        }
    }
}

/// What an entry with entries in it is to hold.
#[derive(Clone, Debug)]
pub(crate) enum Nested {
    Mapping(Vec<Part>),
    /// A list of mappings, each with the place of the item its kept parts come from.
    Items(Vec<(Option<usize>, Vec<Part>)>),
}

/// Sets an entry that has entries in it. Those that are kept stay as they are written,
/// whatever they hold. A mapping without parts goes, but an item that was empty before stays.
/// The caller checks that the new parts read back.
pub(crate) fn set_nested(text: &str, key: &str, new: &Nested) -> Result<String, YamlProblem> {
    let yaml = Yaml::parse(text)?;
    let root = yaml.root();
    let entry = yaml.find(&root, key)?;
    let indent = yaml.root_indent();
    let line_of = |i: usize| yaml.line_start(yaml.events[i].1.start);
    let end = entry.map_or(0, |entry| {
        let k = root.iter().position(|e| e.key == entry.key).unwrap_or(0);
        yaml.lines(&root, k, text.len()).end
    });

    // The mappings that are there, each with where it ends at the latest.
    let old: Vec<(Vec<Entry>, usize)> = match (entry, new) {
        (None, _) => Vec::new(),
        (Some(entry), Nested::Mapping(_)) => yaml
            .mapping(entry.value)
            .map(|entries| (entries, end))
            .into_iter()
            .collect(),
        (Some(entry), Nested::Items(_)) => {
            let items = yaml.items(entry.value).unwrap_or_default();
            let ends = items
                .iter()
                .skip(1)
                .map(|i| yaml.item_line(yaml.events[*i].1.start));
            let ends = ends.chain([end]);
            items
                .iter()
                .zip(ends)
                .map(|(i, end)| (yaml.mapping(*i).unwrap_or_default(), end))
                .collect()
        }
    };
    let as_wanted: Vec<(Option<usize>, &[Part])> = match new {
        Nested::Mapping(parts) => vec![(Some(0), parts)],
        Nested::Items(items) => items
            .iter()
            .map(|(from, parts)| (*from, &**parts))
            .collect(),
    };
    let as_wanted: Vec<_> = as_wanted
        .into_iter()
        .filter(|(from, p)| !p.is_empty() || (from.is_some() && matches!(new, Nested::Items(_))))
        .collect();
    if as_wanted.is_empty() {
        return yaml.replaced(key, None);
    }

    // What stands before the first and the other entries of a mapping: as it is now, so
    // that values of several lines can stay.
    let before = old
        .first()
        .and_then(|(entries, _)| entries.first())
        .map(|e| &text[line_of(e.key)..yaml.events[e.key].1.start])
        .filter(|before| {
            let rest = before.trim_start_matches(' ');
            match new {
                Nested::Mapping(_) => rest.is_empty() && !before.is_empty(),
                Nested::Items(_) => {
                    rest.starts_with("- ") && rest[1..].trim_start_matches(' ').is_empty()
                }
            }
        });
    let first = match (before, new) {
        (Some(before), _) => before.to_owned(),
        (None, Nested::Mapping(_)) => format!("{indent}  "),
        (None, Nested::Items(_)) => format!("{indent}  - "),
    };
    let others = first.replace('-', " ");

    let mut below = String::new();
    let mut kept = Vec::new();
    for (from, parts) in &as_wanted {
        let old = from.and_then(|i| old.get(i));
        if parts.is_empty() {
            below.push_str(&format!("{first}{{}}\n"));
        }
        for (i, part) in parts.iter().enumerate() {
            below.push_str(if i == 0 { &first } else { &others });
            if let Part::Kept(k) = part {
                let (entries, end) = old.ok_or(YamlProblem::NotWritable)?;
                let entry = *entries.get(*k).ok_or(YamlProblem::NotWritable)?;
                below.push_str(&yaml.source(entries, *k, *end, others.len())?);
                kept.push(Some(yaml.contents(entry)));
            } else if let Part::Whole(text) = part {
                let whole = Yaml::parse(text)?;
                let root = whole.root();
                let entry = *root.first().ok_or(YamlProblem::NotWritable)?;
                below.push_str(&whole.source(&root, 0, text.len(), others.len())?);
                kept.push(Some(whole.contents(entry)));
            } else {
                below.push_str(&part.written(&others).unwrap_or_default());
                kept.push(None);
            }
            below.push('\n');
        }
    }
    let out = yaml.replaced(key, Some(("", &below)))?;

    let is_as_wanted = || {
        let yaml = Yaml::parse(&out).ok()?;
        let entry = yaml.find(&yaml.root(), key).ok()??;
        let mappings: Vec<Vec<Entry>> = match new {
            Nested::Mapping(_) => vec![yaml.mapping(entry.value)?],
            Nested::Items(_) => {
                let items = yaml.items(entry.value)?;
                items
                    .iter()
                    .map(|i| yaml.mapping(*i))
                    .collect::<Option<_>>()?
            }
        };
        let is_long = |(m, (_, parts)): (&Vec<Entry>, &(_, &[Part]))| m.len() == parts.len();
        let same_form =
            mappings.len() == as_wanted.len() && mappings.iter().zip(&as_wanted).all(is_long);
        let entries: Vec<Entry> = mappings.into_iter().flatten().collect();
        let same = |(entry, kept): (&Entry, &Option<Vec<String>>)| {
            kept.as_ref().is_none_or(|k| *k == yaml.contents(*entry))
        };
        Some(same_form && entries.iter().zip(&kept).all(same))
    };
    if is_as_wanted() == Some(true) {
        Ok(out)
    } else {
        Err(YamlProblem::NotWritable)
    }
}
