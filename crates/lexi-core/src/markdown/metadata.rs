//! Reading and changing what the YAML header says about the file (ADR-0018).
//!
//! As with the style, a change touches only the entry it is about. Every result is read
//! again, and refused if it does not hold what was wanted.

use super::header::{HeaderProblem, split_end};
use crate::metadata::{
    Field, Group, Link, Metadata, MetadataEntry, Name, NameKind, Origin, Past, Relationship, Times,
};
use crate::yaml::{self, Entry, Nested, Part, Value, Yaml, scalar};

/// What a header says about its file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeaderMetadata {
    pub metadata: Metadata,
    /// Entries Lexi cannot use, because they have another form. They are empty in
    /// `metadata`, stay in the file and cannot be changed.
    pub unusable: Vec<MetadataEntry>,
    /// Set when nothing can be read or changed.
    pub problem: Option<HeaderProblem>,
}

/// The entry of `lexi.yaml` with a project's own kinds of relationships.
const RELATIONSHIPS: &str = "relationships";
/// The one with its own kinds of names.
const NAME_KINDS: &str = "name_kinds";

/// What a YAML text says: the lines of a header, or `folder.yaml` with what is said about a
/// folder.
pub fn yaml_metadata(text: &str) -> HeaderMetadata {
    let yaml = match Yaml::parse(text) {
        Ok(yaml) => yaml,
        Err(problem) => {
            return HeaderMetadata {
                problem: Some(problem),
                ..HeaderMetadata::default()
            };
        }
    };
    let mut read = HeaderMetadata::default();
    for entry in MetadataEntry::ALL {
        if yaml.read_into(&mut read.metadata, entry).is_none() {
            read.unusable.push(entry);
        }
    }
    read
}

/// The YAML text with `to` in it. `to` comes from what was read there.
///
/// # Errors
/// The text cannot be read, or not changed without changing something else in it.
pub fn with_yaml_metadata(text: &str, to: &Metadata) -> Result<String, HeaderProblem> {
    let (body, tail) = split_end(text);
    let new = changed(&body, to)?;
    if new == body {
        return Ok(text.to_owned());
    }
    let written = format!("{new}{tail}");
    // What was in front of the end is still all there is.
    if yaml_metadata(&written) == yaml_metadata(&new) {
        Ok(written)
    } else {
        Err(HeaderProblem::NotWritable)
    }
}

/// The lines of a header with `to` in them.
pub(super) fn changed(original: &str, to: &Metadata) -> Result<String, HeaderProblem> {
    let read = yaml_metadata(original);
    let to = without_empty(to, &read.metadata, original);
    let differs = |e: &MetadataEntry| !e.is_same(&read.metadata, &to);
    let changed: Vec<MetadataEntry> = MetadataEntry::ALL.into_iter().filter(differs).collect();
    if changed.is_empty() {
        return Ok(original.to_owned());
    }
    if let Some(problem) = read.problem {
        return Err(problem);
    }
    if changed.iter().any(|e| read.unusable.contains(e)) {
        return Err(HeaderProblem::NotWritable);
    }
    let mut text = original.to_owned();
    for entry in changed {
        let key = entry.key();
        let list = |texts: &[String]| (!texts.is_empty()).then(|| Value::List(texts.to_vec()));
        text = match entry {
            MetadataEntry::Summary => {
                yaml::set(&text, key, to.summary.clone().map(Value::Text).as_ref())?
            }
            MetadataEntry::Tags => yaml::set(&text, key, list(&to.tags).as_ref())?,
            MetadataEntry::Keywords => yaml::set(&text, key, list(&to.keywords).as_ref())?,
            MetadataEntry::Names => {
                let known = |n: &Name| {
                    let underline = n.underline.map(|u| Part::Switch("underline", u));
                    Ok([
                        Known::text("name", n.name.as_deref()),
                        Known::text("kind", n.kind.as_deref()),
                        Known("underline", underline),
                        Known::text("after", n.times.after.as_deref()),
                        Known::text("until", n.times.until.as_deref()),
                    ])
                };
                set_items(
                    &text,
                    key,
                    &read.metadata.names,
                    &to.names,
                    |n| n.origin,
                    known,
                )?
            }
            MetadataEntry::Links if leads_elsewhere(&read.metadata.links, &to.links) => {
                with_other_targets(&text, &read.metadata.links, &to.links)?
            }
            MetadataEntry::Links => {
                let known = |l: &Link| {
                    Ok([
                        Known::text("to", Some(l.to())),
                        Known::text("kind", l.kind.as_deref()),
                        Known::text("after", l.times.after.as_deref()),
                        Known::text("until", l.times.until.as_deref()),
                        Known::text("note", l.note.as_deref()),
                    ])
                };
                set_items(
                    &text,
                    key,
                    &read.metadata.links,
                    &to.links,
                    |l| l.origin,
                    known,
                )?
            }
            MetadataEntry::Fields => {
                let part = |field: &Field| {
                    let old = field
                        .origin
                        .0
                        .filter(|i| read.metadata.fields.get(*i) == Some(field));
                    match (old, &field.value) {
                        (Some(i), _) => Ok(Part::Kept(i)),
                        (None, Some(value)) => Ok(Part::Named(field.name.clone(), value.clone())),
                        (None, None) if field.groups.is_empty() => Err(HeaderProblem::NotWritable),
                        (None, None) => {
                            let read = &read.metadata.fields;
                            Ok(Part::Whole(with_groups(&text, read, field)?))
                        }
                    }
                };
                let parts = to.fields.iter().map(part).collect::<Result<_, _>>()?;
                yaml::set_nested(&text, key, &Nested::Mapping(parts))?
            }
            MetadataEntry::History => {
                let read = &read.metadata.history;
                let yaml = Yaml::parse(&text)?;
                let old = history_items(&yaml);
                let known = |p: &Past| {
                    Ok([
                        Known::text("until", Some(&p.until)),
                        Known::text("note", p.note.as_deref()),
                        Known("fields", with_past(&yaml, &old, read, p)?.map(Part::Whole)),
                    ])
                };
                set_items(&text, key, read, &to.history, |p| p.origin, known)?
            }
        };
    }
    let again = yaml_metadata(&text);
    if again.metadata == to && again.unusable == read.unusable {
        Ok(text)
    } else {
        Err(HeaderProblem::NotWritable)
    }
}

/// Whether the links are the same ones, only with other targets.
fn leads_elsewhere(read: &[Link], to: &[Link]) -> bool {
    let is_one = |(i, (a, b)): (usize, (&Link, &Link))| {
        b.origin.0 == Some(i) && (&a.kind, &a.note, &a.times) == (&b.kind, &b.note, &b.times)
    };
    read.len() == to.len() && read.iter().zip(to).enumerate().all(is_one)
}

/// The text with other targets for its links. Everything around them stays.
fn with_other_targets(text: &str, read: &[Link], to: &[Link]) -> Result<String, HeaderProblem> {
    let yaml = Yaml::parse(text)?;
    let found = yaml.find(&yaml.root(), MetadataEntry::Links.key())?;
    let items = found.and_then(|e| yaml.items(e.value));
    let mut out = text.to_owned();
    let mut changed = Vec::new();
    // From the end, so that the places of the others stay.
    let links = items
        .unwrap_or_default()
        .into_iter()
        .zip(read.iter().zip(to));
    for (item, (old, new)) in links.rev().filter(|(_, (old, new))| old != new) {
        let entry = yaml.find(&yaml.mapping(item).unwrap_or_default(), "to")?;
        let entry = entry.ok_or(HeaderProblem::NotEntries)?;
        let range = yaml.value_range(entry);
        // Within its quotes if it can be, as another program may have written it.
        let written = &text[range.clone()];
        let within = written.replacen(old.target(), new.target(), 1);
        let says = |value: &str| {
            let read = yaml::get(&format!("to: {value}\n"), "to");
            read == Ok(Some(Value::Text(new.to().to_owned())))
        };
        let value = if says(&within) {
            within
        } else {
            scalar(new.to())
        };
        out.replace_range(range, &value);
        changed.push(entry.value);
    }
    let is_same = Yaml::parse(&out).is_ok_and(|now| {
        now.events.len() == yaml.events.len()
            && (yaml.events.iter().zip(&now.events).enumerate())
                .all(|(i, (a, b))| a.0 == b.0 || changed.contains(&i))
    });
    if is_same {
        Ok(out)
    } else {
        Err(HeaderProblem::NotWritable)
    }
}

/// A field of groups as a YAML text of its own. `text` is the header it comes from, with the
/// fields `read`. What has not changed in it stays as it is written there.
fn with_groups(text: &str, read: &[Field], field: &Field) -> Result<String, HeaderProblem> {
    let old = field.origin.0.and_then(|i| read.get(i));
    let old = old.filter(|f| f.name == field.name && !f.groups.is_empty());
    let alone = match old {
        Some(_) => Yaml::parse(text)?.alone(MetadataEntry::Fields.key(), &field.name)?,
        None => None,
    };
    let old = old.filter(|_| alone.is_some());
    let alone = alone.unwrap_or_else(|| format!("{}:\n", scalar(&field.name)));
    let group = |group: &Group| {
        let from = group.origin.0.filter(|_| old.is_some());
        let before = from.and_then(|i| old?.groups.get(i));
        let part = |f: &Field| {
            let kept = f.origin.0;
            let kept = kept.filter(|i| before.and_then(|b| b.fields.get(*i)) == Some(f));
            match (kept, &f.value) {
                (Some(i), _) => Ok(Part::Kept(i)),
                (None, Some(value)) => Ok(Part::Named(f.name.clone(), value.clone())),
                (None, None) => Err(HeaderProblem::NotWritable),
            }
        };
        let parts = group.fields.iter().map(part).collect::<Result<_, _>>()?;
        Ok::<_, HeaderProblem>((before.and(from), parts))
    };
    let groups = field.groups.iter().map(group).collect::<Result<_, _>>()?;
    yaml::set_nested(&alone, &field.name, &Nested::Items(groups))
}

/// The places of the items of the history, with where each ends at the latest.
fn history_items(yaml: &Yaml) -> Vec<(usize, usize)> {
    let key = MetadataEntry::History.key();
    yaml.items_with_ends(key).unwrap_or_default()
}

/// The fields of an item of the history as a YAML text of its own; `None` without any. `yaml`
/// is the header that it comes from, with the history `read`, whose items are at `old`. What
/// has not changed stays as it is written there.
fn with_past(
    yaml: &Yaml,
    old: &[(usize, usize)],
    read: &[Past],
    past: &Past,
) -> Result<Option<String>, HeaderProblem> {
    const KEY: &str = "fields";
    let from = past.origin.0;
    let before = from.and_then(|i| read.get(i));
    let alone = match from.and_then(|i| old.get(i)) {
        Some((item, end)) => yaml.alone_in(*item, *end, KEY)?,
        None => None,
    };
    if past.fields.is_empty() && before.is_none_or(|b| !b.fields.is_empty()) {
        return Ok(None);
    }
    let Some(alone) = alone.or_else(|| (!past.fields.is_empty()).then(|| format!("{KEY}:\n")))
    else {
        return Ok(None);
    };
    if before.is_some_and(|b| b.fields == past.fields) {
        return Ok(Some(alone));
    }
    let part = |f: &Field| {
        let kept = f.origin.0;
        let kept = kept.filter(|i| before.and_then(|b| b.fields.get(*i)) == Some(f));
        match (kept, &f.value) {
            (Some(i), _) => Ok(Part::Kept(i)),
            (None, Some(value)) => Ok(Part::Named(f.name.clone(), value.clone())),
            (None, None) => Err(HeaderProblem::NotWritable),
        }
    };
    let parts = past.fields.iter().map(part).collect::<Result<_, _>>()?;
    yaml::set_nested(&alone, KEY, &Nested::Mapping(parts)).map(Some)
}

/// `to` without what is empty: that is not written. What is empty in the file already stays,
/// and so does an item in which `text`, where it comes from, has more than Lexi reads.
fn without_empty(to: &Metadata, read: &Metadata, text: &str) -> Metadata {
    fn is_there<T: PartialEq>(read: &[T], item: &T, origin: Origin) -> bool {
        origin.0.and_then(|i| read.get(i)) == Some(item)
    }
    fn filled(text: Option<&String>) -> Option<String> {
        text.filter(|t| !t.is_empty()).cloned()
    }
    let timed = |times: &Times| Times {
        after: filled(times.after.as_ref()),
        until: filled(times.until.as_ref()),
    };
    let mut to = to.clone();
    to.summary = filled(to.summary.as_ref());
    to.tags.retain(|t| !t.is_empty());
    to.keywords.retain(|k| !k.is_empty());
    for name in &mut to.names {
        name.name = filled(name.name.as_ref());
        name.kind = filled(name.kind.as_ref());
        name.times = timed(&name.times);
    }
    for link in &mut to.links {
        link.kind = filled(link.kind.as_ref());
        link.note = filled(link.note.as_ref());
        link.times = timed(&link.times);
    }
    for past in &mut to.history {
        past.note = filled(past.note.as_ref());
    }
    let has_more = |items: &[bool], origin: Origin| {
        let more = origin.0.and_then(|i| items.get(i));
        more.copied().unwrap_or(false)
    };
    let known = ["name", "kind", "underline", "after", "until"];
    let more = items_with_more(text, MetadataEntry::Names, &known);
    to.names.retain(|n| {
        let says = n.underline.is_some() || n.times != Times::default();
        let is_empty = n.name.is_none() && n.kind.is_none() && !says;
        !is_empty || is_there(&read.names, n, n.origin) || has_more(&more, n.origin)
    });
    let known = ["to", "kind", "note", "after", "until"];
    let more = items_with_more(text, MetadataEntry::Links, &known);
    to.links.retain(|l| {
        let is_empty = l.target().is_empty();
        !is_empty || is_there(&read.links, l, l.origin) || has_more(&more, l.origin)
    });
    let more = items_with_more(text, MetadataEntry::History, &["until", "note", "fields"]);
    to.history.retain(|p| {
        let is_empty = p.note.is_none() && p.fields.is_empty();
        !is_empty || is_there(&read.history, p, p.origin) || has_more(&more, p.origin)
    });
    for field in &mut to.fields {
        if is_there(&read.fields, field, field.origin) {
            continue;
        }
        let old = field.origin.0.and_then(|i| read.fields.get(i));
        for group in &mut field.groups {
            let old = group.origin.0.and_then(|i| old?.groups.get(i));
            let old = old.map_or(&[][..], |g| &g.fields);
            group
                .fields
                .retain(|f| f.value.as_deref() != Some("") || is_there(old, f, f.origin));
        }
        let old = old.map_or(&[][..], |f| &f.groups);
        field
            .groups
            .retain(|g| !g.fields.is_empty() || is_there(old, g, g.origin));
    }
    // What Lexi cannot read has no text and no groups either, and is not empty.
    let is_other = |f: &Field| {
        let old = f.origin.0.and_then(|i| read.fields.get(i));
        old.is_some_and(|f| f.value.is_none() && f.groups.is_empty())
    };
    to.fields.retain(|f| {
        let is_empty = f
            .value
            .as_deref()
            .map_or(f.groups.is_empty(), str::is_empty);
        !is_empty || (f.value.is_none() && is_other(f)) || is_there(&read.fields, f, f.origin)
    });
    to
}

/// For each item of a list, whether it has something in it that Lexi does not read: an entry
/// of another name, or a value for `underline` that says neither yes nor no.
fn items_with_more(text: &str, entry: MetadataEntry, known: &[&str]) -> Vec<bool> {
    let Ok(yaml) = Yaml::parse(text) else {
        return Vec::new();
    };
    let found = yaml.find(&yaml.root(), entry.key()).ok().flatten();
    let items = found.and_then(|e| yaml.items(e.value)).unwrap_or_default();
    let is_more = |e: Entry| match yaml.name(e) {
        Some("underline") => !yaml.is_null(e) && yaml.text_at(e.value).and_then(switch).is_none(),
        name => name.is_none_or(|n| !known.contains(&n)),
    };
    let has_more = |i| yaml.mapping(i).is_some_and(|m| m.into_iter().any(is_more));
    items.into_iter().map(has_more).collect()
}

/// An entry of an item that Lexi knows: its name, and how it is written if it has a value.
struct Known(&'static str, Option<Part>);

impl Known {
    fn text(name: &'static str, value: Option<&str>) -> Self {
        Self(name, value.map(|v| Part::Text(name, v.to_owned())))
    }

    fn is_same(&self, other: &Self) -> bool {
        match (&self.1, &other.1) {
            (Some(Part::Text(_, a)), Some(Part::Text(_, b))) => a == b,
            (Some(Part::Switch(_, a)), Some(Part::Switch(_, b))) => a == b,
            (Some(Part::Whole(a)), Some(Part::Whole(b))) => a == b,
            (None, None) => true,
            _ => false,
        }
    }
}

/// Sets a list of items. What has not changed in an item, and what Lexi does not know in it,
/// stays as it is written.
fn set_items<T, const N: usize>(
    text: &str,
    key: &str,
    read: &[T],
    to: &[T],
    origin: impl Fn(&T) -> Origin,
    known: impl Fn(&T) -> Result<[Known; N], HeaderProblem>,
) -> Result<String, HeaderProblem> {
    let yaml = Yaml::parse(text)?;
    let old = match yaml.find(&yaml.root(), key)? {
        Some(entry) => yaml.items(entry.value).unwrap_or_default(),
        None => Vec::new(),
    };
    let items = to.iter().map(|item| {
        let from = origin(item).0.filter(|i| *i < read.len());
        let mut new = known(item)?;
        let Some(i) = from else {
            return Ok((None, new.into_iter().filter_map(|k| k.1).collect()));
        };
        let before = known(&read[i])?;
        let entries = old
            .get(i)
            .and_then(|i| yaml.mapping(*i))
            .unwrap_or_default();
        let mut parts = Vec::new();
        for (k, entry) in entries.iter().enumerate() {
            let name = yaml.name(*entry);
            match new.iter().position(|known| Some(known.0) == name) {
                Some(n) if !new[n].is_same(&before[n]) => parts.extend(new[n].1.take()),
                Some(n) => {
                    new[n].1 = None;
                    parts.push(Part::Kept(k));
                }
                None => parts.push(Part::Kept(k)),
            }
        }
        parts.extend(new.into_iter().filter_map(|k| k.1));
        Ok((from, parts))
    });
    let items = items.collect::<Result<_, HeaderProblem>>()?;
    yaml::set_nested(text, key, &Nested::Items(items))
}

/// The kinds of relationships in the text of a `lexi.yaml`.
///
/// # Errors
/// The text or the entry cannot be read.
pub fn yaml_relationships(text: &str) -> Result<Vec<Relationship>, HeaderProblem> {
    let yaml = Yaml::parse(text)?;
    let Some(entry) = yaml.find(&yaml.root(), RELATIONSHIPS)? else {
        return Ok(Vec::new());
    };
    let kind = |item: &[Entry], origin| {
        let name = yaml.text(item, "name")?.filter(|n| !n.is_empty())?;
        let other = yaml.text(item, "other")?.filter(|n| !n.is_empty());
        Some(Relationship {
            name,
            other,
            origin,
        })
    };
    yaml.records_of(entry, kind)
        .ok_or(HeaderProblem::NotEntries)
}

/// The text of a `lexi.yaml` with these kinds of relationships, which come from what was
/// read there.
///
/// # Errors
/// The text cannot be read, or not changed without changing something else in it.
pub fn with_yaml_relationships(text: &str, to: &[Relationship]) -> Result<String, HeaderProblem> {
    let read = yaml_relationships(text)?;
    if read == to {
        return Ok(text.to_owned());
    }
    let known = |r: &Relationship| {
        Ok([
            Known::text("name", Some(&r.name)),
            Known::text("other", r.other.as_deref()),
        ])
    };
    let (body, tail) = split_end(text);
    let body = set_items(&body, RELATIONSHIPS, &read, to, |r| r.origin, known)?;
    let written = format!("{body}{tail}");
    if yaml_relationships(&written).as_deref() == Ok(to) {
        Ok(written)
    } else {
        Err(HeaderProblem::NotWritable)
    }
}

/// The project's own kinds of names in the text of a `lexi.yaml`.
///
/// # Errors
/// The text or the entry cannot be read.
pub fn yaml_name_kinds(text: &str) -> Result<Vec<NameKind>, HeaderProblem> {
    let yaml = Yaml::parse(text)?;
    let Some(entry) = yaml.find(&yaml.root(), NAME_KINDS)? else {
        return Ok(Vec::new());
    };
    let kind = |item: &[Entry], origin| {
        let filled = |key| Some(yaml.text(item, key)?.filter(|t| !t.is_empty()));
        Some(NameKind {
            name: filled("name")??,
            usage: filled("use")?,
            pattern: filled("pattern")?,
            entries: filled("for")?,
            origin,
        })
    };
    yaml.records_of(entry, kind)
        .ok_or(HeaderProblem::NotEntries)
}

/// The text of a `lexi.yaml` with these kinds of names, which come from what was read there.
///
/// # Errors
/// The text cannot be read, or not changed without changing something else in it.
pub fn with_yaml_name_kinds(text: &str, to: &[NameKind]) -> Result<String, HeaderProblem> {
    let read = yaml_name_kinds(text)?;
    if read == to {
        return Ok(text.to_owned());
    }
    let known = |k: &NameKind| {
        Ok([
            Known::text("name", Some(&k.name)),
            Known::text("use", k.usage.as_deref()),
            Known::text("pattern", k.pattern.as_deref()),
            Known::text("for", k.entries.as_deref()),
        ])
    };
    let (body, tail) = split_end(text);
    let body = set_items(&body, NAME_KINDS, &read, to, |k| k.origin, known)?;
    let written = format!("{body}{tail}");
    if yaml_name_kinds(&written).as_deref() == Ok(to) {
        Ok(written)
    } else {
        Err(HeaderProblem::NotWritable)
    }
}

/// `None` in these functions means that an entry has another form than expected.
impl Yaml<'_> {
    fn read_into(&self, to: &mut Metadata, entry: MetadataEntry) -> Option<()> {
        let Some(found) = self.find(&self.root(), entry.key()).ok()? else {
            return Some(());
        };
        if self.is_null(found) {
            return Some(());
        }
        match entry {
            MetadataEntry::Summary => {
                let text = self.text_at(found.value)?;
                to.summary = (!text.is_empty()).then(|| text.to_owned());
            }
            MetadataEntry::Tags => to.tags = self.texts(found)?,
            MetadataEntry::Keywords => to.keywords = self.texts(found)?,
            MetadataEntry::Names => {
                to.names = self.records_of(found, |item, origin| {
                    let filled = |key| Some(self.text(item, key)?.filter(|t| !t.is_empty()));
                    Some(Name {
                        name: filled("name")?,
                        kind: filled("kind")?,
                        underline: self.text(item, "underline")?.as_deref().and_then(switch),
                        times: self.times(item)?,
                        origin,
                    })
                })?;
            }
            MetadataEntry::Links => {
                to.links = self.records_of(found, |item, origin| {
                    let filled = |key| Some(self.text(item, key)?.filter(|t| !t.is_empty()));
                    let to = self.text(item, "to")??;
                    let (kind, note) = (filled("kind")?, filled("note")?);
                    Some(Link::read(to, kind, note, self.times(item)?, origin))
                })?;
            }
            MetadataEntry::History => {
                to.history = self.records_of(found, |item, origin| {
                    let fields = match self.find(item, "fields").ok()? {
                        Some(entry) if !self.is_null(entry) => self.fields(entry.value)?,
                        _ => Vec::new(),
                    };
                    Some(Past {
                        until: self.text(item, "until")??,
                        note: self.text(item, "note")?.filter(|t| !t.is_empty()),
                        fields,
                        origin,
                    })
                })?;
            }
            MetadataEntry::Fields => {
                let mut fields = self.fields(found.value)?;
                for (field, entry) in fields.iter_mut().zip(self.mapping(found.value)?) {
                    if field.value.is_none() {
                        field.groups = self.groups(entry.value).unwrap_or_default();
                    }
                }
                to.fields = fields;
            }
        }
        Some(())
    }

    /// When a name or a link holds.
    fn times(&self, item: &[Entry]) -> Option<Times> {
        let filled = |key| Some(self.text(item, key)?.filter(|t| !t.is_empty()));
        Some(Times {
            after: filled("after")?,
            until: filled("until")?,
        })
    }

    /// The entries of the mapping at `i`, those that are texts with their value.
    fn fields(&self, i: usize) -> Option<Vec<Field>> {
        let mut fields: Vec<Field> = Vec::new();
        for (i, entry) in self.mapping(i)?.into_iter().enumerate() {
            let name = self.text_at(entry.key)?;
            if fields.iter().any(|f| f.name == name) {
                return None;
            }
            let value = if self.is_null(entry) {
                Some("")
            } else {
                self.text_at(entry.value)
            };
            fields.push(Field {
                name: name.to_owned(),
                value: value.map(str::to_owned),
                groups: Vec::new(),
                origin: Origin(Some(i)),
            });
        }
        Some(fields)
    }

    /// The groups in the list at `i`, if it is one of nothing else.
    fn groups(&self, i: usize) -> Option<Vec<Group>> {
        let items = self.items(i)?.into_iter().enumerate();
        let group = |(i, item)| {
            Some(Group {
                fields: self.fields(item)?,
                origin: Origin(Some(i)),
            })
        };
        items.map(group).collect()
    }

    /// A list of texts, or a single one. Empty ones do not count.
    fn texts(&self, entry: Entry) -> Option<Vec<String>> {
        let texts: Vec<&str> = match self.items(entry.value) {
            Some(items) => items
                .into_iter()
                .map(|i| self.text_at(i))
                .collect::<Option<_>>()?,
            None => vec![self.text_at(entry.value)?],
        };
        let filled = texts.into_iter().filter(|t| !t.is_empty());
        Some(filled.map(str::to_owned).collect())
    }

    /// The text of the entry `key`, if it is there and has a value.
    fn text(&self, item: &[Entry], key: &str) -> Option<Option<String>> {
        match self.find(item, key).ok()? {
            Some(entry) if !self.is_null(entry) => {
                Some(Some(self.text_at(entry.value)?.to_owned()))
            }
            _ => Some(None),
        }
    }

    fn records_of<T>(
        &self,
        entry: Entry,
        read: impl Fn(&[Entry], Origin) -> Option<T>,
    ) -> Option<Vec<T>> {
        if self.is_null(entry) {
            return Some(Vec::new());
        }
        let items = self.items(entry.value)?.into_iter().enumerate();
        items
            .map(|(i, item)| read(&self.mapping(item)?, Origin(Some(i))))
            .collect()
    }
}

fn switch(text: &str) -> Option<bool> {
    match text.to_ascii_lowercase().as_str() {
        "true" | "yes" => Some(true),
        "false" | "no" => Some(false),
        _ => None,
    }
}
