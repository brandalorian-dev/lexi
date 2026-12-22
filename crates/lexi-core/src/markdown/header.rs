//! Reading and changing the style in the YAML header (ADR-0012).
//!
//! Other programs write to the same header, so a change replaces only the text of the
//! setting it changes. Every result is read again, and refused if anything else in
//! the header reads differently.

use std::ops::Range;

use saphyr_parser::{Event, Parser};

use crate::style::{Setting, Style};

/// Why the style in a header cannot be read or changed. The file itself can.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderProblem {
    /// The header is not valid YAML.
    Invalid,
    /// The header, or `style` in it, is not a list of named entries, or names one
    /// twice.
    NotEntries,
    /// The change could not be made without changing something else.
    NotWritable,
}

/// What a header says about the style.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeaderStyle {
    pub style: Style,
    /// Settings with a value Lexi cannot use. They have their default in `style`.
    pub unusable: Vec<Setting>,
    /// Set when the style can be neither read nor changed.
    pub problem: Option<HeaderProblem>,
}

const STYLE: &str = "style";

/// The style in a header as read, including its `---` lines.
pub(super) fn read_style(header: &str) -> HeaderStyle {
    let (_, inner, _) = split(header);
    match Yaml::parse(inner).and_then(|yaml| yaml.style()) {
        Ok((style, unusable)) => HeaderStyle {
            style,
            unusable,
            problem: None,
        },
        Err(problem) => HeaderStyle {
            problem: Some(problem),
            ..HeaderStyle::default()
        },
    }
}

/// The header with the settings of `to` that differ from what was read. `None` if
/// nothing is left in it.
pub(super) fn with_style(
    header: Option<&str>,
    read: &HeaderStyle,
    to: &Style,
) -> Result<Option<String>, HeaderProblem> {
    let changed: Vec<Setting> = Setting::ALL
        .into_iter()
        .filter(|s| read.style.text(*s) != to.text(*s))
        .collect();
    if changed.is_empty() {
        return Ok(header.map(str::to_owned));
    }
    if let Some(problem) = read.problem {
        return Err(problem);
    }

    let (open, original, close) = header.map_or(("---\n", "", "---\n"), split);
    let mut inner = original.to_owned();
    for setting in &changed {
        let value = to
            .text(*setting)
            .filter(|_| !to.is_default(*setting))
            .map(|v| scalar(&v));
        inner = set(&inner, setting.key(), value.as_deref())?;
    }
    check(original, &inner, to, &changed)?;
    // Only an emptied header goes: one that was empty to begin with stays.
    if inner.trim().is_empty() && (header.is_none() || !original.trim().is_empty()) {
        return Ok(None);
    }
    Ok(Some(format!("{open}{inner}{close}")))
}

/// A header's first line, the lines between, and its last line.
fn split(header: &str) -> (&str, &str, &str) {
    let start = header.find('\n').map_or(header.len(), |i| i + 1);
    let end = header.strip_suffix('\n').unwrap_or(header);
    let end = end.rfind('\n').map_or(start, |i| i + 1).max(start);
    (&header[..start], &header[start..end], &header[end..])
}

/// A value as YAML: plain when that is safe, else in double quotes.
fn scalar(value: &str) -> String {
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
        format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

/// The events of a YAML text, each with its byte range.
struct Yaml<'a> {
    text: &'a str,
    events: Vec<(Event<'a>, Range<usize>)>,
}

/// One `key: value` of a mapping, as indices of its events.
#[derive(Clone, Copy)]
struct Entry {
    key: usize,
    value: usize,
    /// The index after the value's last event.
    end: usize,
}

impl<'a> Yaml<'a> {
    fn parse(text: &'a str) -> Result<Self, HeaderProblem> {
        // The parser counts characters.
        let bytes: Vec<usize> = text
            .char_indices()
            .map(|(i, _)| i)
            .chain([text.len()])
            .collect();
        let byte = |index: usize| bytes.get(index).copied().unwrap_or(text.len());
        let mut events = Vec::new();
        for item in Parser::new_from_str(text) {
            let (event, span) = item.map_err(|_| HeaderProblem::Invalid)?;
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
        let yaml = Self { text, events };
        // One mapping, written as lines, and nothing after it.
        let is_lines =
            matches!(yaml.events.first(), Some((Event::MappingStart(..), at)) if at.is_empty());
        if !yaml.events.is_empty() && !(is_lines && yaml.end_of(0) == yaml.events.len()) {
            return Err(HeaderProblem::NotEntries);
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
    fn entries(&self, i: usize) -> Vec<Entry> {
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

    fn root(&self) -> Vec<Entry> {
        if self.events.is_empty() {
            Vec::new()
        } else {
            self.entries(0)
        }
    }

    fn name(&self, entry: Entry) -> Option<&str> {
        match &self.events[entry.key].0 {
            Event::Scalar(name, ..) => Some(name),
            _ => None,
        }
    }

    /// The byte range of an entry's value.
    fn value_range(&self, entry: Entry) -> Range<usize> {
        let (last, at) = &self.events[entry.end - 1];
        let closes = matches!(last, Event::MappingEnd | Event::SequenceEnd)
            && self.text[at.start..].starts_with(['}', ']']);
        // The parser counts a comment after a closing bracket as part of it.
        let end = if closes { at.start + 1 } else { at.end };
        self.events[entry.value].1.start..end
    }

    /// Whether nothing is written after the colon.
    fn has_no_value(&self, entry: Entry) -> bool {
        matches!(&self.events[entry.value], (Event::Scalar(..), at) if at.is_empty())
    }

    /// The entry named `name`, or an error if there are two.
    fn find(&self, entries: &[Entry], name: &str) -> Result<Option<Entry>, HeaderProblem> {
        let mut found = entries.iter().filter(|e| self.name(**e) == Some(name));
        let first = found.next().copied();
        match found.next() {
            Some(_) => Err(HeaderProblem::NotEntries),
            None => Ok(first),
        }
    }

    /// The `style` entry and the entries in it.
    fn style_entry(&self) -> Result<Option<(Entry, Vec<Entry>)>, HeaderProblem> {
        let Some(style) = self.find(&self.root(), STYLE)? else {
            return Ok(None);
        };
        match &self.events[style.value].0 {
            Event::MappingStart(..) => Ok(Some((style, self.entries(style.value)))),
            _ if self.has_no_value(style) => Ok(Some((style, Vec::new()))),
            _ => Err(HeaderProblem::NotEntries),
        }
    }

    fn style(&self) -> Result<(Style, Vec<Setting>), HeaderProblem> {
        let mut style = Style::default();
        let mut unusable = Vec::new();
        let Some((_, entries)) = self.style_entry()? else {
            return Ok((style, unusable));
        };
        for setting in Setting::ALL {
            let Some(entry) = self.find(&entries, setting.key())? else {
                continue;
            };
            if self.has_no_value(entry) {
                continue;
            }
            let usable = match &self.events[entry.value].0 {
                Event::Scalar(value, _, _, None) => style.set(setting, value),
                _ => false,
            };
            if !usable {
                unusable.push(setting);
            }
        }
        Ok((style, unusable))
    }

    /// Everything but the settings named in `except`, for comparing two headers.
    fn others(&self, except: &[Setting]) -> Result<Vec<String>, HeaderProblem> {
        let mut out = Vec::new();
        let mut add = |entry: Entry| {
            for (event, _) in &self.events[entry.key..entry.end] {
                out.push(format!("{event:?}"));
            }
        };
        let style = self.style_entry()?;
        for entry in self.root() {
            if style.as_ref().is_none_or(|(s, _)| s.key != entry.key) {
                add(entry);
            }
        }
        for entry in style.into_iter().flat_map(|(_, entries)| entries) {
            let setting = self.name(entry).and_then(Setting::from_key);
            if setting.is_none_or(|s| !except.contains(&s)) {
                add(entry);
            }
        }
        Ok(out)
    }

    fn line_start(&self, at: usize) -> usize {
        self.text[..at].rfind('\n').map_or(0, |i| i + 1)
    }

    /// The indent of the line an entry starts on, if nothing else is before its key.
    fn indent(&self, entry: Entry) -> Result<&'a str, HeaderProblem> {
        let key = self.events[entry.key].1.start;
        let indent = &self.text[self.line_start(key)..key];
        if indent.trim().is_empty() {
            Ok(indent)
        } else {
            Err(HeaderProblem::NotWritable)
        }
    }

    /// The lines of entry `k` of `entries`, which end at `limit` at the latest. Blank
    /// and comment lines after it are left out.
    fn lines(&self, entries: &[Entry], k: usize, limit: usize) -> Range<usize> {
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

    /// The byte offset after the colon of an entry.
    fn after_colon(&self, entry: Entry) -> Result<usize, HeaderProblem> {
        let key_end = self.events[entry.key].1.end;
        let rest = &self.text[key_end..];
        let space = rest.len() - rest.trim_start_matches([' ', '\t']).len();
        if rest[space..].starts_with(':') {
            Ok(key_end + space + 1)
        } else {
            Err(HeaderProblem::NotWritable)
        }
    }
}

/// Sets one entry of `style` to the YAML `value`, or removes it.
fn set(text: &str, key: &str, value: Option<&str>) -> Result<String, HeaderProblem> {
    let yaml = Yaml::parse(text)?;
    let root = yaml.root();
    let replaced = |range: Range<usize>, with: &str| {
        let mut out = text.to_owned();
        out.replace_range(range, with);
        out
    };

    let Some((style, entries)) = yaml.style_entry()? else {
        let Some(value) = value else {
            return Ok(text.to_owned());
        };
        let indent = root.first().map_or(Ok(""), |e| yaml.indent(*e))?;
        return Ok(format!(
            "{text}{indent}{STYLE}:\n{indent}  {key}: {value}\n"
        ));
    };
    let style_index = root.iter().position(|e| e.key == style.key).unwrap_or(0);
    let style_lines = yaml.lines(&root, style_index, text.len());
    let entry = yaml.find(&entries, key)?;
    let is_lines =
        matches!(&yaml.events[style.value], (Event::MappingStart(..), at) if at.is_empty());

    if !is_lines {
        // `style: {…}` or an empty `style:` becomes one line per setting.
        let mut settings: Vec<String> = entries
            .iter()
            .filter(|e| yaml.name(**e) != Some(key))
            .map(|e| {
                let name = &text[yaml.events[e.key].1.clone()];
                format!("{name}: {}", &text[yaml.value_range(*e)])
            })
            .collect();
        settings.extend(value.map(|v| format!("{key}: {v}")));
        if settings.is_empty() {
            return Ok(replaced(style_lines, ""));
        }
        let line = format!("\n{}  ", yaml.indent(style)?);
        let end = if yaml.has_no_value(style) {
            yaml.after_colon(style)?
        } else {
            yaml.value_range(style).end
        };
        let written = format!("{STYLE}:{line}{}", settings.join(&line));
        return Ok(replaced(yaml.events[style.key].1.start..end, &written));
    }

    match (entry, value) {
        (Some(entry), Some(value)) => match &yaml.events[entry.value].0 {
            _ if yaml.has_no_value(entry) => {
                let at = yaml.after_colon(entry)?;
                Ok(replaced(at..at, &format!(" {value}")))
            }
            Event::Scalar(..) | Event::Alias(_) => Ok(replaced(yaml.value_range(entry), value)),
            _ => {
                let k = entries.iter().position(|e| e.key == entry.key).unwrap_or(0);
                let line = format!("{}{key}: {value}\n", yaml.indent(entry)?);
                Ok(replaced(yaml.lines(&entries, k, style_lines.end), &line))
            }
        },
        (None, Some(value)) => {
            let indent = entries.first().map_or(Ok(""), |e| yaml.indent(*e))?;
            let line = format!("{indent}{key}: {value}\n");
            Ok(replaced(style_lines.end..style_lines.end, &line))
        }
        (Some(_), None) if entries.len() == 1 => Ok(replaced(style_lines, "")),
        (Some(entry), None) => {
            let k = entries.iter().position(|e| e.key == entry.key).unwrap_or(0);
            Ok(replaced(yaml.lines(&entries, k, style_lines.end), ""))
        }
        (None, None) => Ok(text.to_owned()),
    }
}

/// Checks that a changed header has the wanted settings and nothing else changed.
fn check(before: &str, after: &str, to: &Style, changed: &[Setting]) -> Result<(), HeaderProblem> {
    let refused = |_| HeaderProblem::NotWritable;
    let (old, new) = (Yaml::parse(before)?, Yaml::parse(after).map_err(refused)?);
    let (style, unusable) = new.style().map_err(refused)?;
    let as_wanted = changed.iter().all(|s| {
        !unusable.contains(s)
            && if to.is_default(*s) {
                style.is_default(*s)
            } else {
                style.text(*s) == to.text(*s)
            }
    });
    // A line that looks like the end of the header would cut it short.
    let ends_early = after.lines().any(|l| matches!(l.trim_end(), "---" | "..."));
    if as_wanted && !ends_early && old.others(changed)? == new.others(changed).map_err(refused)? {
        Ok(())
    } else {
        Err(HeaderProblem::NotWritable)
    }
}
