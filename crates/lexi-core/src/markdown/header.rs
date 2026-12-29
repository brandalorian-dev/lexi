//! Reading and changing the style in the YAML header (ADR-0012).
//!
//! Other programs write to the same header, so a change replaces only the text of the
//! setting it changes. Every result is read again, and refused if anything else in
//! the header reads differently.

use std::ops::Range;

use saphyr_parser::Event;

use crate::style::{Setting, Style};
use crate::yaml::{Entry, Yaml, scalar};

pub use crate::yaml::YamlProblem as HeaderProblem;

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
    yaml_style(split(header).1)
}

/// The header with the settings of `to` that differ from what was read. `None` if
/// nothing is left in it.
pub(super) fn with_style(
    header: Option<&str>,
    read: &HeaderStyle,
    to: &Style,
) -> Result<Option<String>, HeaderProblem> {
    with_inner(header, |inner| {
        Ok(changed(inner, read, to)?.unwrap_or_else(|| inner.to_owned()))
    })
}

/// The header with `change` made to the lines in it. `None` if nothing is left in it.
pub(super) fn with_inner(
    header: Option<&str>,
    change: impl FnOnce(&str) -> Result<String, HeaderProblem>,
) -> Result<Option<String>, HeaderProblem> {
    let (open, original, close) = header.map_or(("---\n", "", "---\n"), split);
    let inner = change(original)?;
    if inner == original {
        return Ok(header.map(str::to_owned));
    }
    // Only an emptied header goes: one that was empty to begin with stays.
    if inner.trim().is_empty() && (header.is_none() || !original.trim().is_empty()) {
        return Ok(None);
    }
    // A line that looks like the end of the header would cut it short.
    if inner.lines().any(|l| matches!(l.trim_end(), "---" | "...")) {
        return Err(HeaderProblem::NotWritable);
    }
    Ok(Some(format!("{open}{inner}{close}")))
}

/// The style in a YAML text that is no header: `lexi.yaml`, with the style of a project.
pub fn yaml_style(text: &str) -> HeaderStyle {
    match Yaml::parse(text).and_then(|yaml| yaml.style()) {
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

/// The YAML text with the settings of `to` that differ from `read`, which came from it.
///
/// # Errors
/// The text cannot be read, or not changed without changing something else in it.
pub fn with_yaml_style(
    text: &str,
    read: &HeaderStyle,
    to: &Style,
) -> Result<String, HeaderProblem> {
    let (body, tail) = split_end(text);
    let Some(body) = changed(&body, read, to)? else {
        return Ok(text.to_owned());
    };
    let written = format!("{body}{tail}");
    let again = yaml_style(&written);
    let is_same = |s: Setting| again.style.text(s) == to.text(s);
    if again.problem.is_some() || !Setting::ALL.into_iter().all(is_same) {
        return Err(HeaderProblem::NotWritable);
    }
    Ok(written)
}

/// A YAML text with a line break at its end, and what comes from a line on that ends the
/// YAML.
pub(super) fn split_end(text: &str) -> (String, String) {
    let mut whole = text.to_owned();
    if !whole.is_empty() && !whole.ends_with('\n') {
        whole.push('\n');
    }
    // A line of three dots ends the YAML: what is added goes before it.
    let is_end = |line: &str| {
        line.strip_prefix("...")
            .is_some_and(|rest| rest.trim_start().len() < rest.len() || rest.is_empty())
    };
    let mut end = 0;
    for line in whole.split_inclusive('\n') {
        if is_end(line) {
            break;
        }
        end += line.len();
    }
    let tail = whole.split_off(end);
    (whole, tail)
}

/// The lines of a header with the settings of `to` that differ from `read`; `None` if none do.
fn changed(
    original: &str,
    read: &HeaderStyle,
    to: &Style,
) -> Result<Option<String>, HeaderProblem> {
    let differs = |s: &Setting| {
        read.style.text(*s) != to.text(*s) || (to.is_dropped(*s) && read.unusable.contains(s))
    };
    let changed: Vec<Setting> = Setting::ALL.into_iter().filter(differs).collect();
    if changed.is_empty() {
        return Ok(None);
    }
    if let Some(problem) = read.problem {
        return Err(problem);
    }
    let mut inner = original.to_owned();
    for setting in &changed {
        let value = to.text(*setting).map(|v| scalar(&v));
        inner = set(&inner, setting.key(), value.as_deref())?;
    }
    check(original, &inner, to, &changed)?;
    Ok(Some(inner))
}

/// A header's first line, the lines between, and its last line.
pub(super) fn split(header: &str) -> (&str, &str, &str) {
    let start = header.find('\n').map_or(header.len(), |i| i + 1);
    let end = header.strip_suffix('\n').unwrap_or(header);
    let end = end.rfind('\n').map_or(start, |i| i + 1).max(start);
    (&header[..start], &header[start..end], &header[end..])
}

/// The style in a parsed header.
trait StyleYaml {
    fn style_entry(&self) -> Result<Option<(Entry, Vec<Entry>)>, HeaderProblem>;
    fn style(&self) -> Result<(Style, Vec<Setting>), HeaderProblem>;
    fn others(&self, except: &[Setting]) -> Result<Vec<String>, HeaderProblem>;
}

impl StyleYaml for Yaml<'_> {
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
    let as_wanted = changed
        .iter()
        .all(|s| !unusable.contains(s) && style.text(*s) == to.text(*s));
    if as_wanted && old.others(changed)? == new.others(changed).map_err(refused)? {
        Ok(())
    } else {
        Err(HeaderProblem::NotWritable)
    }
}
