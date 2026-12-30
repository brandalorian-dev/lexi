//! What a file says about itself besides its text and style (ADR-0018, ADR-0019): its
//! abstract, tags and links, and for an entry of the Compendium its names, keywords and fields.

/// Where in the file an item was read, so that what Lexi does not know about it stays with
/// it. It does not count when two items are compared.
#[derive(Clone, Copy, Debug, Default)]
pub struct Origin(pub(crate) Option<usize>);

impl PartialEq for Origin {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Origin {}

/// A name of an entry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Name {
    /// `None` for the entry's first name, which is that of its file.
    pub name: Option<String>,
    /// What kind of name it is, such as "nickname".
    pub kind: Option<String>,
    /// Whether it is underlined in texts, if that is said.
    pub underline: Option<bool>,
    pub origin: Origin,
}

/// A link in the header: a relationship, or without a kind what is assigned to the file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Link {
    /// As written, usually with brackets.
    to: String,
    /// The kind of relationship, as seen from this file.
    pub kind: Option<String>,
    /// What the user has noted about it.
    pub note: Option<String>,
    pub origin: Origin,
}

impl Link {
    pub fn new(target: &str, kind: Option<&str>) -> Self {
        Self {
            to: format!("[[{target}]]"),
            kind: kind.map(str::to_owned),
            note: None,
            origin: Origin::default(),
        }
    }

    pub(crate) fn read(
        to: String,
        kind: Option<String>,
        note: Option<String>,
        origin: Origin,
    ) -> Self {
        Self {
            to,
            kind,
            note,
            origin,
        }
    }

    pub(crate) fn to(&self) -> &str {
        &self.to
    }

    /// The part of `to` between the brackets and before a `|`.
    fn inner(&self) -> std::ops::Range<usize> {
        let start = self.to.len() - self.to.trim_start().len();
        let end = self.to.trim_end().len();
        let to = self.to.get(start..end).unwrap_or("");
        let Some(inner) = to.strip_prefix("[[").and_then(|t| t.strip_suffix("]]")) else {
            return start..start + to.len();
        };
        let target = inner.split('|').next().unwrap_or(inner);
        start + 2..start + 2 + target.len()
    }

    /// What it leads to, as in `[[…]]`.
    pub fn target(&self) -> &str {
        self.to[self.inner()].trim()
    }

    /// Lets it lead to something else, in the form it is written in.
    pub fn set_target(&mut self, target: &str) {
        self.to.replace_range(self.inner(), target);
    }
}

/// A field of an entry's form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    /// `None` for a value that is no text, such as a list. Lexi keeps it.
    pub value: Option<String>,
    /// For a list of groups, such as the outfits of a character. Those in a group have none.
    pub groups: Vec<Group>,
    pub origin: Origin,
}

/// One of the groups in a field, with fields of its own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Group {
    pub fields: Vec<Field>,
    pub origin: Origin,
}

impl Field {
    pub fn new(name: &str, value: &str) -> Self {
        Self {
            name: name.to_owned(),
            value: Some(value.to_owned()),
            groups: Vec::new(),
            origin: Origin::default(),
        }
    }

    pub fn of_groups(name: &str, groups: Vec<Group>) -> Self {
        Self {
            name: name.to_owned(),
            value: None,
            groups,
            origin: Origin::default(),
        }
    }
}

/// A kind of name that a project has of its own (ADR-0019).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NameKind {
    pub name: String,
    /// How it is used: "in front" or "behind"; otherwise it stands alone.
    pub usage: Option<String>,
    /// What it is built from, such as "{given name} of House {family name}".
    pub pattern: Option<String>,
    /// The type of entry it is for, such as "characters"; `None` for all.
    pub entries: Option<String>,
    pub origin: Origin,
}

/// A kind of relationship of a project, with its name for each side.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Relationship {
    pub name: String,
    /// The name for the other side, if it is another one.
    pub other: Option<String>,
    pub origin: Origin,
}

/// What a file or folder says about itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Metadata {
    /// The abstract.
    pub summary: Option<String>,
    pub tags: Vec<String>,
    pub keywords: Vec<String>,
    pub names: Vec<Name>,
    pub links: Vec<Link>,
    pub fields: Vec<Field>,
}

impl Metadata {
    /// Gives the links of one kind that are `meant`, by their target, the kind `into`. They go
    /// without it, and only one of those stays that say the same afterwards.
    pub fn change_links(
        &mut self,
        kind: Option<&str>,
        into: Option<&str>,
        meant: impl Fn(&str) -> bool,
    ) {
        if into.is_some() && into == kind {
            return;
        }
        let is_meant = |l: &Link, kind| l.kind.as_deref() == kind && meant(l.target());
        let mut has = into.is_none() || self.links.iter().any(|l| is_meant(l, into));
        let mut notes = Vec::new();
        self.links.retain_mut(|link| {
            if !is_meant(link, kind) {
                return true;
            }
            link.kind = into.map(str::to_owned);
            let stays = !std::mem::replace(&mut has, true);
            if !stays {
                notes.extend(link.note.take());
            }
            stays
        });
        // What was noted about those that went is not lost.
        let kept = self.links.iter_mut().find(|l| is_meant(l, into));
        if let Some(kept) = kept.filter(|_| into.is_some()) {
            let mut all: Vec<String> = kept.note.take().into_iter().collect();
            for note in notes {
                if !all.contains(&note) {
                    all.push(note);
                }
            }
            kept.note = (!all.is_empty()).then(|| all.join("; "));
        }
    }

    /// Sets the note of the links of one kind that are `meant`, by their target.
    pub fn set_note(&mut self, kind: Option<&str>, note: &str, meant: impl Fn(&str) -> bool) {
        let note = note.trim();
        for link in &mut self.links {
            if link.kind.as_deref() == kind && meant(link.target()) {
                link.note = (!note.is_empty()).then(|| note.to_owned());
            }
        }
    }

    /// Fills in a field of the group `at` in a field of groups; one without text goes, and
    /// with its last one the group. A group after the last one is a new one. Says whether that
    /// is possible: the field can hold something else.
    pub fn set_in_group(&mut self, field: &str, at: usize, name: &str, text: &str) -> bool {
        let count = self.fields.iter().find(|f| f.name == field);
        let count = count.map_or(0, |f| f.groups.len());
        if at >= count {
            return self.insert_group(field, at, name, text);
        }
        let Some(groups) = self.groups_in(field) else {
            return false;
        };
        let fields = &mut groups[at].fields;
        match fields.iter().position(|f| f.name == name) {
            Some(i) if fields[i].value.is_none() => return false,
            Some(i) if text.is_empty() => drop(fields.remove(i)),
            Some(i) => fields[i].value = Some(text.to_owned()),
            None if text.is_empty() => {}
            None => fields.push(Field::new(name, text)),
        }
        if groups[at].fields.is_empty() {
            groups.remove(at);
        }
        self.fields
            .retain(|f| f.name != field || !f.groups.is_empty());
        true
    }

    /// Puts a new group in front of the group `at` in a field of groups, or behind the last
    /// one, with this field in it; none without text. Says whether that is possible.
    pub fn insert_group(&mut self, field: &str, at: usize, name: &str, text: &str) -> bool {
        let is_known = self.fields.iter().any(|f| f.name == field);
        if !is_known {
            if at > 0 || text.is_empty() {
                return at == 0;
            }
            self.fields.push(Field::of_groups(field, Vec::new()));
        }
        let Some(groups) = self.groups_in(field).filter(|g| at <= g.len()) else {
            return false;
        };
        if !text.is_empty() {
            let fields = vec![Field::new(name, text)];
            let origin = Origin::default();
            groups.insert(at, Group { fields, origin });
            let all = self.fields.iter_mut().filter(|f| f.name == field);
            all.for_each(|f| f.value = None);
        }
        true
    }

    /// The groups of a field, which can be empty; `None` if it holds something else.
    fn groups_in(&mut self, field: &str) -> Option<&mut Vec<Group>> {
        let field = self.fields.iter_mut().find(|f| f.name == field)?;
        let is_new = field.origin.0.is_none() && field.value.is_none();
        let is_empty = field.value.as_deref() == Some("");
        (is_new || is_empty || !field.groups.is_empty()).then_some(&mut field.groups)
    }

    /// Takes a group out of a field, and the field with its last one.
    pub fn drop_group(&mut self, field: &str, at: usize) {
        let Some(i) = self.fields.iter().position(|f| f.name == field) else {
            return;
        };
        let groups = &mut self.fields[i].groups;
        if at < groups.len() {
            groups.remove(at);
            if groups.is_empty() {
                self.fields.remove(i);
            }
        }
    }
}

/// One entry of the header that [`Metadata`] holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MetadataEntry {
    Summary,
    Tags,
    Keywords,
    Names,
    Links,
    Fields,
}

impl MetadataEntry {
    pub const ALL: [Self; 6] = [
        Self::Names,
        Self::Keywords,
        Self::Tags,
        Self::Summary,
        Self::Links,
        Self::Fields,
    ];

    /// Its name in the header.
    pub fn key(self) -> &'static str {
        match self {
            Self::Summary => "abstract",
            Self::Tags => "tags",
            Self::Keywords => "keywords",
            Self::Names => "names",
            Self::Links => "links",
            Self::Fields => "fields",
        }
    }

    /// Whether `a` and `b` have the same there.
    pub(crate) fn is_same(self, a: &Metadata, b: &Metadata) -> bool {
        match self {
            Self::Summary => a.summary == b.summary,
            Self::Tags => a.tags == b.tags,
            Self::Keywords => a.keywords == b.keywords,
            Self::Names => a.names == b.names,
            Self::Links => a.links == b.links,
            Self::Fields => a.fields == b.fields,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_keeps_its_form() {
        for (to, target, changed) in [
            ("[[Mara]]", "Mara", "[[Nora]]"),
            ("Mara", "Mara", "Nora"),
            (" [[Mara|the keeper]] ", "Mara", " [[Nora|the keeper]] "),
            ("[[]]", "", "[[Nora]]"),
            ("  ", "", "  Nora"),
            ("[[Mara", "[[Mara", "Nora"),
        ] {
            let mut link = Link::read(to.to_owned(), None, None, Origin::default());
            assert_eq!(link.target(), target);
            link.set_target("Nora");
            assert_eq!(link.to(), changed);
        }
        assert_eq!(Link::new("Mara", None).to(), "[[Mara]]");
    }

    #[test]
    fn links_change_their_kind() {
        let links = [
            ("A", None),
            ("A", Some("x")),
            ("B", Some("x")),
            ("a", Some("x")),
        ];
        let changed = |kind, into| {
            let links = links
                .iter()
                .map(|(to, kind)| Link::new(to, *kind))
                .collect();
            let mut metadata = Metadata {
                links,
                ..Metadata::default()
            };
            metadata.change_links(kind, into, |to| to.eq_ignore_ascii_case("a"));
            let shown = metadata.links.iter().map(|l| {
                let kind = l.kind.as_deref().unwrap_or("-");
                format!("{} {kind}", l.target())
            });
            shown.collect::<Vec<_>>().join(", ")
        };
        assert_eq!(changed(Some("x"), None), "A -, B x");
        assert_eq!(changed(Some("x"), Some("y")), "A -, A y, B x");
        assert_eq!(changed(Some("x"), Some("x")), "A -, A x, B x, a x");
        assert_eq!(changed(None, Some("x")), "A x, B x, a x");
        assert_eq!(changed(Some("y"), Some("z")), "A -, A x, B x, a x");
    }

    #[test]
    fn links_that_become_one_keep_their_notes() {
        let merged = |notes: [&str; 3]| {
            let mut metadata = Metadata::default();
            for (kind, note) in ["friend of", "rival of", "rival of"].iter().zip(notes) {
                let mut link = Link::new("Tom", Some(kind));
                link.note = (!note.is_empty()).then(|| note.to_owned());
                metadata.links.push(link);
            }
            metadata.change_links(Some("rival of"), Some("friend of"), |to| to == "Tom");
            assert_eq!(metadata.links.len(), 1);
            metadata.links.remove(0).note
        };
        assert_eq!(merged(["a", "b", "c"]).as_deref(), Some("a; b; c"));
        assert_eq!(merged(["a", "a", ""]).as_deref(), Some("a"));
        assert_eq!(merged(["", "", "c"]).as_deref(), Some("c"));
        assert_eq!(merged(["", "", ""]), None);
    }
}
