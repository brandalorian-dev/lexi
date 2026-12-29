//! What a file says about itself besides its text and style (ADR-0018): its abstract, tags
//! and links, and for an entry of the Compendium its names, keywords and fields.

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
    pub origin: Origin,
}

impl Link {
    pub fn new(target: &str, kind: Option<&str>) -> Self {
        Self {
            to: format!("[[{target}]]"),
            kind: kind.map(str::to_owned),
            origin: Origin::default(),
        }
    }

    pub(crate) fn read(to: String, kind: Option<String>, origin: Origin) -> Self {
        Self { to, kind, origin }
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
    pub origin: Origin,
}

impl Field {
    pub fn new(name: &str, value: &str) -> Self {
        Self {
            name: name.to_owned(),
            value: Some(value.to_owned()),
            origin: Origin::default(),
        }
    }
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
            let mut link = Link::read(to.to_owned(), None, Origin::default());
            assert_eq!(link.target(), target);
            link.set_target("Nora");
            assert_eq!(link.to(), changed);
        }
        assert_eq!(Link::new("Mara", None).to(), "[[Mara]]");
    }
}
