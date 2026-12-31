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

/// The moment that lies before all others of a project, which does not list it (ADR-0019).
pub const EARLIER: &str = "Earlier";

/// Whether two names mean the same moment.
pub fn same_moment(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// When a name or a relationship holds: by names of moments of the project.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Times {
    /// It holds after this moment; without one, from the start.
    pub after: Option<String>,
    /// It held until this moment, that one included; without one it still does.
    pub until: Option<String>,
}

impl Times {
    fn all(&mut self) -> impl Iterator<Item = &mut String> {
        self.after.iter_mut().chain(&mut self.until)
    }
}

/// A name of an entry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Name {
    /// `None` for the entry's first name, which is that of its file.
    pub name: Option<String>,
    /// What kind of name it is, such as "nickname".
    pub kind: Option<String>,
    /// Whether it is underlined in texts, if that is said.
    pub underline: Option<bool>,
    pub times: Times,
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
    pub times: Times,
    pub origin: Origin,
}

impl Link {
    pub fn new(target: &str, kind: Option<&str>) -> Self {
        Self {
            to: format!("[[{target}]]"),
            kind: kind.map(str::to_owned),
            note: None,
            times: Times::default(),
            origin: Origin::default(),
        }
    }

    pub(crate) fn read(
        to: String,
        kind: Option<String>,
        note: Option<String>,
        times: Times,
        origin: Origin,
    ) -> Self {
        Self {
            to,
            kind,
            note,
            times,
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

/// What was different about an entry until some moment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Past {
    /// The moment, that one included.
    pub until: String,
    /// What happened then.
    pub note: Option<String>,
    /// The fields that had another value. An empty one had none yet.
    pub fields: Vec<Field>,
    pub origin: Origin,
}

/// Which links of a header are meant, by what they say besides their target.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bond {
    pub kind: Option<String>,
    pub times: Times,
}

impl Bond {
    pub fn of(kind: Option<&str>) -> Self {
        Self {
            kind: kind.map(str::to_owned),
            times: Times::default(),
        }
    }

    fn is_of(&self, link: &Link) -> bool {
        (&self.kind, &self.times) == (&link.kind, &link.times)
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
    pub history: Vec<Past>,
}

/// The words as they are written, without blank ones and those that are there already.
fn distinct(words: &[String]) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for word in words.iter().map(|w| w.trim()).filter(|w| !w.is_empty()) {
        if !all.iter().any(|w| w.to_lowercase() == word.to_lowercase()) {
            all.push(word.to_owned());
        }
    }
    all
}

impl Metadata {
    /// Lets the links of one bond that are `meant`, by their target, have the bond `into`. They
    /// go without it, and only one of those stays that say the same afterwards.
    pub fn change_links(&mut self, bond: &Bond, into: Option<&Bond>, meant: impl Fn(&str) -> bool) {
        if into == Some(bond) {
            return;
        }
        let is_meant = |l: &Link, bond: &Bond| bond.is_of(l) && meant(l.target());
        let mut has = into.is_none_or(|into| self.links.iter().any(|l| is_meant(l, into)));
        let mut notes = Vec::new();
        self.links.retain_mut(|link| {
            if !is_meant(link, bond) {
                return true;
            }
            if let Some(into) = into {
                link.kind.clone_from(&into.kind);
                link.times.clone_from(&into.times);
            }
            let stays = !std::mem::replace(&mut has, true);
            if !stays {
                notes.extend(link.note.take());
            }
            stays
        });
        // What was noted about those that went is not lost.
        let kept = into.and_then(|into| self.links.iter_mut().find(|l| is_meant(l, into)));
        if let Some(kept) = kept {
            kept.note = joined(kept.note.take().into_iter().chain(notes));
        }
    }

    /// Sets the note of the links of one bond that are `meant`, by their target.
    pub fn set_note(&mut self, bond: &Bond, note: &str, meant: impl Fn(&str) -> bool) {
        let note = note.trim();
        for link in &mut self.links {
            if bond.is_of(link) && meant(link.target()) {
                link.note = (!note.is_empty()).then(|| note.to_owned());
            }
        }
    }

    /// Sets the names of an entry. Each comes with the number that it has now, or `None` if it
    /// is new, so that what Lexi does not know about it stays. One without a text is that of
    /// the file, and comes first. False, with nothing changed, if there is none with a number.
    pub fn set_names(&mut self, names: impl IntoIterator<Item = (Option<usize>, Name)>) -> bool {
        let mut all = Vec::new();
        for (from, name) in names {
            let old = match from {
                Some(at) => match self.names.get(at) {
                    Some(old) => Some(old),
                    None => return false,
                },
                None => None,
            };
            let filled = |text: Option<String>| {
                let text = text.map(|t| t.trim().to_owned());
                text.filter(|t| !t.is_empty())
            };
            let new = Name {
                name: filled(name.name),
                kind: filled(name.kind),
                times: Times {
                    after: filled(name.times.after),
                    until: filled(name.times.until),
                },
                underline: name.underline,
                origin: old.map(|o| o.origin).unwrap_or_default(),
            };
            // One that was empty already has something in the file that Lexi does not know.
            let is_empty = new.name.is_none() && new.kind.is_none() && new.underline.is_none();
            if !is_empty || old == Some(&new) {
                all.push(new);
            }
        }
        all.sort_by_key(|n| n.name.is_some());
        self.names = all;
        true
    }

    /// Sets what a field was until a moment. An empty text says that there was nothing yet;
    /// `None` takes it out of the history. Says whether that is possible: the field can hold
    /// something else there.
    pub fn set_past(&mut self, until: &str, field: &str, text: Option<&str>) -> bool {
        // A moment can come twice, if another program wrote it.
        let same = |p: &&mut Past| same_moment(&p.until, until);
        let has = |p: &Past| p.fields.iter().any(|f| f.name == field);
        let all = || self.history.iter().filter(|p| same_moment(&p.until, until));
        let is_there = all().any(has);
        if !is_there && text.is_none() {
            return true;
        }
        if all().next().is_none() {
            self.history.push(Past {
                until: until.trim().to_owned(),
                ..Past::default()
            });
        }
        let mut pasts = self.history.iter_mut().filter(same);
        let Some(past) = pasts.find(|p| !is_there || has(p)) else {
            return false;
        };
        match (past.fields.iter().position(|f| f.name == field), text) {
            (Some(i), _) if past.fields[i].value.is_none() => return false,
            (Some(i), Some(text)) => past.fields[i].value = Some(text.to_owned()),
            (Some(i), None) => drop(past.fields.remove(i)),
            (None, Some(text)) => past.fields.push(Field::new(field, text)),
            (None, None) => {}
        }
        true
    }

    /// Notes what happened at the end of a moment, or takes that out if it is empty.
    pub fn set_past_note(&mut self, until: &str, note: &str) {
        let note = note.trim();
        let note = (!note.is_empty()).then(|| note.to_owned());
        let mut pasts = self.history.iter_mut();
        match pasts.find(|p| same_moment(&p.until, until)) {
            Some(past) => past.note = note,
            None if note.is_none() => {}
            None => self.history.push(Past {
                until: until.trim().to_owned(),
                note,
                ..Past::default()
            }),
        }
    }

    /// Takes what is noted until a moment out of the history. Names and relationships stay.
    pub fn drop_past(&mut self, until: &str) {
        self.history.retain(|p| !same_moment(&p.until, until));
    }

    /// The moments named in the history, the names and the links. One can come several times.
    pub fn moments(&self) -> impl Iterator<Item = &str> {
        let past = self.history.iter().map(|p| &p.until);
        let names = self.names.iter().map(|n| &n.times);
        let times = names.chain(self.links.iter().map(|l| &l.times));
        let all = past.chain(times.flat_map(|t| t.after.iter().chain(&t.until)));
        all.map(String::as_str).filter(|m| !m.trim().is_empty())
    }

    /// Whether a moment is named here, by a tag too if `tags`.
    pub fn has_moment(&self, name: &str, tags: bool) -> bool {
        (tags && self.tags.iter().any(|t| same_moment(t, name)))
            || self.moments().any(|m| same_moment(m, name))
    }

    /// Gives a moment another name, wherever it is named. If there is something about the other
    /// one already, both become one: what that has goes first. What cannot go there, because
    /// Lexi does not read it, stays in an item of its own.
    pub fn rename_moment(&mut self, from: &str, to: &str) {
        self.rename_tag(from, to);
        let names = self.names.iter_mut().map(|n| &mut n.times);
        let times = names.chain(self.links.iter_mut().map(|l| &mut l.times));
        for moment in times.flat_map(Times::all) {
            if same_moment(moment, from) {
                to.clone_into(moment);
            }
        }
        if same_moment(from, to) {
            let same = self.history.iter_mut();
            same.filter(|p| same_moment(&p.until, from))
                .for_each(|p| to.clone_into(&mut p.until));
            return;
        }
        let mut target = (self.history.iter()).position(|p| same_moment(&p.until, to));
        let mut i = 0;
        while i < self.history.len() {
            if !same_moment(&self.history[i].until, from) {
                i += 1;
                continue;
            }
            let Some(at) = target else {
                to.clone_into(&mut self.history[i].until);
                target = Some(i);
                continue;
            };
            let there = self.history.iter().filter(|p| same_moment(&p.until, to));
            let there = there.flat_map(|p| p.fields.iter().map(|f| f.name.clone()));
            let there: Vec<String> = there.collect();
            let old = &mut self.history[i];
            to.clone_into(&mut old.until);
            let note = old.note.take();
            let mut fields = std::mem::take(&mut old.fields);
            fields.retain(|f| !there.contains(&f.name));
            let (plain, other): (Vec<_>, Vec<_>) =
                fields.into_iter().partition(|f| f.value.is_some());
            old.fields = other;
            // One without anything goes when it is written, unless there is more in the file.
            let is_gone = old.fields.is_empty() && old.origin.0.is_none();
            let past = &mut self.history[at];
            past.note = joined(past.note.take().into_iter().chain(note));
            past.fields.extend(plain.into_iter().map(|f| Field {
                // It comes from another place.
                origin: Origin::default(),
                ..f
            }));
            if is_gone {
                self.history.remove(i);
                target = Some(if i < at { at - 1 } else { at });
            } else {
                i += 1;
            }
        }
    }

    /// Gives a tag another name; one that is there already does not come twice.
    pub fn rename_tag(&mut self, from: &str, to: &str) {
        let has = !same_moment(from, to) && self.tags.iter().any(|t| same_moment(t, to));
        if has {
            self.tags.retain(|t| !same_moment(t, from));
        }
        for tag in &mut self.tags {
            if same_moment(tag, from) {
                to.clone_into(tag);
            }
        }
    }

    /// Sets the abstract; one without words goes.
    pub fn put_summary(&mut self, text: &str) {
        let text = text.trim_end();
        self.summary = (!text.is_empty()).then(|| text.to_owned());
    }

    /// Sets the tags. Of those that are alike only the first stays.
    pub fn put_tags(&mut self, tags: &[String]) {
        self.tags = distinct(tags);
    }

    /// Sets the keywords in the same way.
    pub fn put_keywords(&mut self, keywords: &[String]) {
        self.keywords = distinct(keywords);
    }

    /// Lets a file or folder take place at a moment, or at none in particular. `moments` are
    /// those of the project: a tag with another one of them goes.
    pub fn set_moment(&mut self, moment: Option<&str>, moments: &[String]) {
        let is_moment = |tag: &String| {
            let mut all = moments.iter().map(String::as_str).chain([EARLIER]);
            all.any(|m| same_moment(tag, m))
        };
        let at = self.tags.iter().position(is_moment);
        self.tags.retain(|t| !is_moment(t));
        if let Some(moment) = moment {
            let at = at.unwrap_or(self.tags.len());
            self.tags.insert(at, moment.to_owned());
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

/// Notes as one, each once.
fn joined(notes: impl Iterator<Item = String>) -> Option<String> {
    let mut all: Vec<String> = Vec::new();
    for note in notes {
        if !all.contains(&note) {
            all.push(note);
        }
    }
    (!all.is_empty()).then(|| all.join("; "))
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
    History,
}

impl MetadataEntry {
    pub const ALL: [Self; 7] = [
        Self::Names,
        Self::Keywords,
        Self::Tags,
        Self::Summary,
        Self::Links,
        Self::Fields,
        Self::History,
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
            Self::History => "history",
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
            Self::History => a.history == b.history,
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
            let mut link = Link::read(
                to.to_owned(),
                None,
                None,
                Times::default(),
                Origin::default(),
            );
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
        let changed = |kind, into: Option<&str>| {
            let links = links
                .iter()
                .map(|(to, kind)| Link::new(to, *kind))
                .collect();
            let mut metadata = Metadata {
                links,
                ..Metadata::default()
            };
            metadata.change_links(
                &Bond::of(kind),
                into.map(|k| Bond::of(Some(k))).as_ref(),
                |to| to.eq_ignore_ascii_case("a"),
            );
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
            metadata.change_links(
                &Bond::of(Some("rival of")),
                Some(&Bond::of(Some("friend of"))),
                |to| to == "Tom",
            );
            assert_eq!(metadata.links.len(), 1);
            metadata.links.remove(0).note
        };
        assert_eq!(merged(["a", "b", "c"]).as_deref(), Some("a; b; c"));
        assert_eq!(merged(["a", "a", ""]).as_deref(), Some("a"));
        assert_eq!(merged(["", "", "c"]).as_deref(), Some("c"));
        assert_eq!(merged(["", "", ""]), None);
    }
}
