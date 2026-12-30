//! What the Information pane says about a file besides its own header (M4_PLAN 3.5): what
//! links to it, and the entries of the Compendium that it can be linked to.

use std::collections::{HashMap, HashSet};

use lexi_core::metadata::{EARLIER, Times, same_moment};

use crate::index::{Index, LinkPlace, Listed, Target};
use crate::names::{compare, folded, same_name};
use crate::operations::same_or_in;
use crate::project::text_stem;

/// Where in a project a file is. In the Compendium the folder is the type of an entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    Characters,
    Settings,
    Organizations,
    Systems,
    Themes,
    Publications,
    Research,
    Archive,
    /// Next to the fixed folders.
    Other,
}

impl Group {
    /// The group of the file at a place in the project, whose Compendium has this name.
    #[must_use]
    pub fn of(path: &str, compendium: &str) -> Self {
        let mut folders: Vec<&str> = path.split('/').collect();
        folders.pop();
        let is = |i: usize, name| folders.get(i).is_some_and(|f| same_name(f, name));
        let entries = [
            ("Characters", Self::Characters),
            ("Settings", Self::Settings),
            ("Organizations", Self::Organizations),
            ("Systems", Self::Systems),
            ("Themes", Self::Themes),
        ];
        let others = [
            ("Publications", Self::Publications),
            ("Research", Self::Research),
            ("Archive", Self::Archive),
        ];
        let found = if is(0, compendium) {
            entries.into_iter().find(|(name, _)| is(1, name))
        } else {
            others.into_iter().find(|(name, _)| is(0, name))
        };
        found.map_or(Self::Other, |(_, group)| group)
    }

    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Characters => "characters",
            Self::Settings => "settings",
            Self::Organizations => "organizations",
            Self::Systems => "systems",
            Self::Themes => "themes",
            Self::Publications => "publications",
            Self::Research => "research",
            Self::Archive => "archive",
            Self::Other => "other",
        }
    }

    pub(crate) fn is_compendium(self) -> bool {
        matches!(
            self,
            Self::Characters | Self::Settings | Self::Organizations | Self::Systems | Self::Themes
        )
    }
}

/// The types of entries of the Compendium.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryType {
    Character,
    Place,
    Period,
    Organization,
    System,
    Theme,
}

impl EntryType {
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Character => "character",
            Self::Place => "place",
            Self::Period => "period",
            Self::Organization => "organization",
            Self::System => "system",
            Self::Theme => "theme",
        }
    }
}

/// The form that an entry has (`docs/profiles`): one for each type, and two for characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Major,
    Minor,
    Other(EntryType),
}

impl Form {
    /// The form of the file at a place in the project, whose Compendium has this name; `None`
    /// for a file that is no entry. A character next to the two folders is a major one, and
    /// what is directly in Settings is a place.
    #[must_use]
    pub fn of(path: &str, compendium: &str) -> Option<Self> {
        text_stem(path)?;
        let folder = path
            .split('/')
            .nth(2)
            .filter(|_| path.matches('/').count() > 2);
        let is_in = |name| folder.is_some_and(|f| same_name(f, name));
        Some(match Group::of(path, compendium) {
            Group::Characters if is_in("Minor") => Self::Minor,
            Group::Characters => Self::Major,
            Group::Settings if is_in("Periods") => Self::Other(EntryType::Period),
            Group::Settings => Self::Other(EntryType::Place),
            Group::Organizations => Self::Other(EntryType::Organization),
            Group::Systems => Self::Other(EntryType::System),
            Group::Themes => Self::Other(EntryType::Theme),
            _ => return None,
        })
    }

    #[must_use]
    pub fn entry_type(self) -> EntryType {
        match self {
            Self::Major | Self::Minor => EntryType::Character,
            Self::Other(entry_type) => entry_type,
        }
    }

    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Major => "major",
            Self::Minor => "minor",
            Self::Other(entry_type) => entry_type.key(),
        }
    }

    /// The headings that the page of a new entry has, each with its level.
    #[must_use]
    pub fn headings(self) -> &'static [(u8, &'static str)] {
        match self {
            Self::Major => &[
                (1, "Personality"),
                (2, "Traits"),
                (2, "Cognition"),
                (1, "Background"),
                (1, "Knowledge, skills, and abilities"),
            ],
            Self::Minor | Self::Other(EntryType::Character) => &[],
            Self::Other(EntryType::Place) => {
                &[(1, "Description"), (1, "History"), (1, "Daily life")]
            }
            Self::Other(EntryType::Period) => {
                &[(1, "Overview"), (1, "What came before"), (1, "Daily life")]
            }
            Self::Other(EntryType::Organization) => {
                &[(1, "History"), (1, "Structure"), (1, "Culture")]
            }
            Self::Other(EntryType::System) => &[
                (1, "How it works"),
                (1, "Origin and history"),
                (1, "Effects on daily life"),
                (1, "Open questions"),
            ],
            Self::Other(EntryType::Theme) => &[(1, "Thoughts"), (1, "Examples from other works")],
        }
    }

    /// The page of a new entry.
    pub(crate) fn page(self) -> String {
        let line = |(level, text): &(u8, &str)| format!("{} {text}\n", "#".repeat((*level).into()));
        let lines: Vec<String> = self.headings().iter().map(line).collect();
        lines.join("\n")
    }
}

impl Listed {
    /// A file at a place in the project, by its name on disk.
    #[must_use]
    pub fn at(path: &str) -> Self {
        Self {
            path: path.to_owned(),
            title: None,
            is_text: text_stem(path).is_some(),
        }
    }

    /// The name the user sees.
    #[must_use]
    pub fn shown_name(&self) -> &str {
        let name = self.path.rsplit('/').next().unwrap_or(&self.path);
        let on_disk = self.is_text.then(|| text_stem(name)).flatten();
        self.title.as_deref().or(on_disk).unwrap_or(name)
    }
}

/// The links that lead to some entries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LinksInto {
    /// What the links in texts show, and how many show it.
    pub words: Vec<(String, usize)>,
    /// The links in headers with a kind.
    pub relationships: usize,
    /// Those without.
    pub assignments: usize,
    /// So many files have them.
    pub files: usize,
}

/// A rank or position in an organization.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rank {
    pub name: String,
    pub abbreviation: Option<String>,
    pub addressed_as: Option<String>,
    /// The name of the organization.
    pub organization: String,
}

/// What the entries of a project have already, to offer it for another one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Used {
    /// The fields in entries of the same type, the ones used most first.
    pub fields: Vec<String>,
    /// Short texts that they have in these fields.
    pub values: Vec<(String, Vec<String>)>,
    /// Kinds of names in all entries, the ones used most first.
    pub name_kinds: Vec<String>,
    /// The names of each kind in entries of the same type.
    pub names: Vec<(String, Vec<String>)>,
    /// Most characters have their family name in front.
    pub family_first: bool,
}

/// What was counted, the most frequent first.
#[derive(Default)]
struct Counts<'a>(HashMap<&'a str, usize>);

impl<'a> Counts<'a> {
    fn add(&mut self, word: &'a str) {
        *self.0.entry(word).or_insert(0) += 1;
    }

    fn sorted(self, limit: usize) -> Vec<String> {
        let mut all: Vec<(&str, usize)> = self.0.into_iter().collect();
        all.sort_by(|(a, n), (b, m)| m.cmp(n).then_with(|| a.cmp(b)));
        let words = all.into_iter().take(limit);
        words.map(|(word, _)| word.to_owned()).collect()
    }
}

/// A file with links to another one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkedFrom {
    pub file: Listed,
    /// The kinds of those in its header, in their order; `None` for one without a kind.
    pub kinds: Vec<Option<String>>,
    /// What is noted about each of these.
    pub notes: Vec<Option<String>>,
    /// When each of these holds.
    pub times: Vec<Times>,
    /// There is one in its text too.
    pub in_text: bool,
}

/// A moment, and what has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MomentUse {
    pub name: String,
    /// It is in the list of the project, or [`EARLIER`].
    pub listed: bool,
    /// The files that take place then, by a tag. Those in a folder with the tag are not here.
    pub files: Vec<Listed>,
    /// The entries with history until then, or a name or relationship that ends or begins.
    pub profiles: Vec<Listed>,
    /// The period that is described under the same name.
    pub period: Option<Listed>,
}

/// An entry that was looked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub file: Listed,
    /// The other name or the keyword it was found by, if not the name of the file.
    pub by: Option<String>,
}

impl Index {
    /// The other files with links to the one at `path`, in the order of the tree.
    #[must_use]
    pub fn linked_from(&self, path: &str) -> Vec<LinkedFrom> {
        let mut all: Vec<LinkedFrom> = Vec::new();
        for (from, place) in self.links_to(path).filter(|(from, _)| *from != path) {
            if all.last().is_none_or(|l| l.file.path != from) {
                let Some(file) = self.file(from) else {
                    continue;
                };
                all.push(LinkedFrom {
                    file: file.clone(),
                    kinds: Vec::new(),
                    notes: Vec::new(),
                    times: Vec::new(),
                    in_text: false,
                });
            }
            let Some(last) = all.last_mut() else { continue };
            match place {
                LinkPlace::Text(_) => last.in_text = true,
                LinkPlace::Header(k) => {
                    let links = self.contents(from).map(|c| &c.header.metadata.links);
                    let link = links.and_then(|links| links.get(k));
                    last.kinds.push(link.and_then(|l| l.kind.clone()));
                    last.notes.push(link.and_then(|l| l.note.clone()));
                    last.times
                        .push(link.map(|l| l.times.clone()).unwrap_or_default());
                }
            }
        }
        all
    }

    /// The group of a file, which for an entry of the Compendium is its type.
    #[must_use]
    pub fn group_of(&self, path: &str) -> Group {
        Group::of(path, self.compendium())
    }

    /// The form of an entry; `None` for a file that is none.
    #[must_use]
    pub fn form_of(&self, path: &str) -> Option<Form> {
        Form::of(path, self.compendium())
    }

    /// What can be offered for the entry at `path`, from the others.
    #[must_use]
    pub fn used_for(&self, path: &str) -> Used {
        /// So many different ones for a field, which are no longer than this.
        const VALUES: usize = 30;
        const SHORT: usize = 60;
        let is_short = |text: &str| !text.contains('\n') && text.chars().count() <= SHORT;
        let sorted = |all: HashMap<&str, Counts>| {
            let mut all: Vec<_> = all.into_iter().collect();
            all.sort_by_key(|(name, _)| *name);
            let all = all.into_iter();
            all.map(|(name, counts)| (name.to_owned(), counts.sorted(VALUES)))
                .collect()
        };
        let (mut kinds, mut fields) = (Counts::default(), Counts::default());
        let (mut values, mut names) = (HashMap::new(), HashMap::new());
        let (mut family_first, mut given_first) = (0, 0);
        let own = self.form_of(path).map(Form::entry_type);
        for file in self.files().filter(|f| f.path != path) {
            let Some(form) = self.form_of(&file.path) else {
                continue;
            };
            let Some(contents) = self.contents(&file.path) else {
                continue;
            };
            let metadata = &contents.header.metadata;
            for kind in metadata.names.iter().filter_map(|n| n.kind.as_deref()) {
                kinds.add(kind);
            }
            if Some(form.entry_type()) != own {
                continue;
            }
            for field in &metadata.fields {
                fields.add(&field.name);
                let value = field.value.as_deref().filter(|v| !v.is_empty());
                if let Some(value) = value.filter(|v| is_short(v)) {
                    values
                        .entry(&*field.name)
                        .or_insert_with(Counts::default)
                        .add(value);
                }
            }
            let mut order = [None; 3];
            for name in &metadata.names {
                let (Some(kind), Some(text)) = (name.kind.as_deref(), name.name.as_deref()) else {
                    continue;
                };
                names.entry(kind).or_insert_with(Counts::default).add(text);
                match kind {
                    "given name" => order[0] = Some(text),
                    "family name" => order[1] = Some(text),
                    "full name" => order[2] = Some(text),
                    _ => {}
                }
            }
            let full = order[2].unwrap_or_else(|| file.shown_name());
            if let [Some(given), Some(family), _] = order {
                let (family, given) = (full.starts_with(family), full.starts_with(given));
                family_first += usize::from(family && !given);
                given_first += usize::from(given && !family);
            }
        }
        Used {
            fields: fields.sorted(usize::MAX),
            values: sorted(values),
            name_kinds: kinds.sorted(usize::MAX),
            names: sorted(names),
            family_first: family_first > given_first,
        }
    }

    /// The entries that the one at `path` has a relationship with, from whichever side: `kind`
    /// is what it is called here, `other` there.
    fn related(&self, path: &str, kind: &str, other: &str) -> Vec<String> {
        let kind_of = |from: &str, place: LinkPlace| {
            let LinkPlace::Header(k) = place else {
                return None;
            };
            let links = &self.contents(from)?.header.metadata.links;
            links.get(k)?.kind.as_deref().map(folded)
        };
        let is = |found: Option<String>, name: &str| found.is_some_and(|k| k == folded(name));
        let own = self.links_from(path).iter();
        let own = own.filter(|link| is(kind_of(path, link.place), kind));
        let own = own.filter_map(|link| match &link.to {
            Target::File(to) => Some(to.clone()),
            _ => None,
        });
        let there = self.links_to(path);
        let there = there.filter(|(from, place)| is(kind_of(from, *place), other));
        own.chain(there.map(|(from, _)| from.to_owned())).collect()
    }

    /// The links to the entries among the files at `paths` and in these folders, from all other
    /// files, and with `itself` from their own texts too.
    #[must_use]
    pub fn links_into(&self, paths: &[&str], itself: bool) -> LinksInto {
        let is_in = |path: &str| paths.iter().any(|p| same_or_in(path, p));
        let mut all = LinksInto::default();
        let mut words: HashMap<&str, usize> = HashMap::new();
        let mut from_files = HashSet::new();
        for file in self.files().filter(|f| is_in(&f.path)) {
            if self.form_of(&file.path).is_none() {
                continue;
            }
            for (from, place) in self.links_to(&file.path) {
                let Some(contents) = self.contents(from).filter(|_| itself || !is_in(from)) else {
                    continue;
                };
                match place {
                    LinkPlace::Header(i) => match contents.header.metadata.links.get(i) {
                        Some(link) if link.kind.is_some() => all.relationships += 1,
                        Some(_) => all.assignments += 1,
                        None => continue,
                    },
                    LinkPlace::Text(i) => match contents.links.get(i) {
                        Some(link) => *words.entry(&link.words).or_default() += 1,
                        None => continue,
                    },
                }
                from_files.insert(from);
            }
        }
        all.files = from_files.len();
        all.words = words.into_iter().map(|(w, n)| (w.to_owned(), n)).collect();
        all.words
            .sort_by(|(a, m), (b, n)| n.cmp(m).then_with(|| a.cmp(b)));
        all
    }

    /// The entries among the files at `paths` and in these folders.
    #[must_use]
    pub fn entries_in(&self, paths: &[&str]) -> Vec<String> {
        let is_in = |path: &str| paths.iter().any(|p| same_or_in(path, p));
        let files = self.files().filter(|f| is_in(&f.path));
        let entries = files.filter(|f| self.form_of(&f.path).is_some());
        entries.map(|f| f.path.clone()).collect()
    }

    /// The characters that are or were members of an organization or of those that are part of
    /// it, sorted by their names (`docs/profiles/organization.md`).
    #[must_use]
    pub fn members_of(&self, organization: &str) -> Vec<&Listed> {
        let mut organizations = vec![organization.to_owned()];
        let mut members: Vec<&Listed> = Vec::new();
        let mut i = 0;
        while i < organizations.len() {
            let at = organizations[i].clone();
            i += 1;
            for part in self.related(&at, "has part", "part of") {
                let is_one = self.group_of(&part) == Group::Organizations;
                if is_one && !organizations.contains(&part) {
                    organizations.push(part);
                }
            }
            for member in self.related(&at, "has member", "member of") {
                let is_known = members.iter().any(|m| m.path == member);
                if !is_known && self.group_of(&member) == Group::Characters {
                    members.extend(self.file(&member));
                }
            }
        }
        members.sort_by(|a, b| compare(a.shown_name(), b.shown_name()));
        members
    }

    /// The ranks of the organizations that a character is a member of, and of those that they
    /// are part of (`docs/profiles/organization.md`).
    #[must_use]
    pub fn ranks_for(&self, path: &str) -> Vec<Rank> {
        const FIELD: &str = "Ranks and positions";
        let is_organization = |path: &str| self.group_of(path) == Group::Organizations;
        let mut organizations = self.related(path, "member of", "has member");
        let mut ranks = Vec::new();
        let mut i = 0;
        while i < organizations.len() {
            let organization = organizations[i].clone();
            i += 1;
            if !is_organization(&organization) || organizations[..i - 1].contains(&organization) {
                continue;
            }
            organizations.extend(self.related(&organization, "part of", "has part"));
            let (Some(file), Some(contents)) =
                (self.file(&organization), self.contents(&organization))
            else {
                continue;
            };
            let fields = contents.header.metadata.fields.iter();
            for group in fields.filter(|f| f.name == FIELD).flat_map(|f| &f.groups) {
                let text = |name: &str| {
                    let field = group.fields.iter().find(|f| f.name == name)?;
                    field.value.clone().filter(|v| !v.is_empty())
                };
                ranks.extend(text("Name").map(|name| Rank {
                    name,
                    abbreviation: text("Abbreviation"),
                    addressed_as: text("Addressed as"),
                    organization: file.shown_name().to_owned(),
                }));
            }
        }
        ranks
    }

    /// The moments of the project, `moments`, in their order, with what has them. Before them
    /// comes [`EARLIER`] if it is used, and behind them those that only files name.
    #[must_use]
    pub fn moments(&self, moments: &[String]) -> Vec<MomentUse> {
        let new = |name: &str, listed| MomentUse {
            name: name.to_owned(),
            listed,
            files: Vec::new(),
            profiles: Vec::new(),
            period: None,
        };
        let listed = [EARLIER].into_iter().chain(moments.iter().map(|m| &**m));
        let mut all: Vec<MomentUse> = listed.map(|m| new(m, true)).collect();
        for file in self.files() {
            let form = self.form_of(&file.path);
            if form == Some(Form::Other(EntryType::Period)) {
                let name = file.shown_name();
                let same = all.iter_mut().find(|m| same_moment(&m.name, name));
                if let Some(moment) = same {
                    moment.period.get_or_insert_with(|| file.clone());
                }
            }
            let Some(contents) = self.contents(&file.path) else {
                continue;
            };
            let metadata = &contents.header.metadata;
            for tag in metadata.tags.iter().filter(|_| form.is_none()) {
                let moment = all
                    .iter_mut()
                    .find(|m| m.listed && same_moment(&m.name, tag));
                if let Some(moment) = moment.filter(|m| m.files.last() != Some(file)) {
                    moment.files.push(file.clone());
                }
            }
            for name in metadata.moments() {
                let at = all.iter().position(|m| same_moment(&m.name, name));
                let at = at.unwrap_or_else(|| {
                    all.push(new(name, false));
                    all.len() - 1
                });
                if all[at].profiles.last() != Some(file) {
                    all[at].profiles.push(file.clone());
                }
            }
        }
        if all[0].files.is_empty() && all[0].profiles.is_empty() {
            all.remove(0);
        }
        all
    }

    /// How many links in the project say a path that begins with this folder. They change if it
    /// gets another name.
    #[must_use]
    pub fn links_with_folder(&self, folder: &str) -> usize {
        let folder = folded(folder);
        let is_in = |target: &str| {
            let target = target.split_once('/').map(|(first, _)| folded(first));
            target.is_some_and(|first| first == folder)
        };
        let files = self.files().filter_map(|f| self.contents(&f.path));
        files
            .map(|contents| {
                let header = &contents.header.metadata.links;
                header.iter().filter(|l| is_in(l.target())).count()
                    + contents.links.iter().filter(|l| is_in(&l.target)).count()
            })
            .sum()
    }

    /// The entries of the Compendium with a name or a keyword that has `query` in it. Those
    /// that are just that come first, then those that begin with it, and then those in which a
    /// word does. Only those of the types
    /// that are `wanted` count.
    #[must_use]
    pub fn find_entries(
        &self,
        query: &str,
        limit: usize,
        wanted: impl Fn(EntryType) -> bool,
    ) -> Vec<Found> {
        if query.trim().is_empty() {
            return Vec::new();
        }
        let is_wanted = |f: &Listed| {
            let form = self.form_of(&f.path);
            form.is_some_and(|form| wanted(form.entry_type()))
        };
        let found = self.fitting(query, is_wanted).into_iter();
        found.take(limit).map(|(_, f)| f).collect()
    }

    /// The Markdown files that fit what the user types for a link in the text, except those in
    /// the Archive: entries of the Compendium first, and of the others some if there are any.
    /// Without a query all fit.
    #[must_use]
    pub fn find_files(&self, query: &str, limit: usize) -> Vec<Found> {
        /// So many of the others show at least, if they fit.
        const OTHERS: usize = 3;
        let is_wanted = |f: &Listed| f.is_text && self.group_of(&f.path) != Group::Archive;
        let found = self.fitting(query, is_wanted).into_iter();
        let is_entry = |(_, f): &(u8, Found)| self.form_of(&f.file.path).is_some();
        let (mut entries, others): (Vec<_>, Vec<_>) = found.partition(is_entry);
        entries.truncate(limit - others.len().min(OTHERS).min(limit));
        let all = entries.into_iter().chain(others);
        all.take(limit).map(|(_, f)| f).collect()
    }

    /// The files that are wanted with a name or a keyword that has `query` in it, the best
    /// first, each with its rank.
    fn fitting(&self, query: &str, is_wanted: impl Fn(&Listed) -> bool) -> Vec<(u8, Found)> {
        // As typed, an apostrophe can be a straight or a curly one.
        let plain = |text: &str| folded(text).replace(['\u{2018}', '\u{2019}'], "'");
        let query = plain(query.trim());
        let fits = |text: &str| -> Option<u8> {
            let text = plain(text);
            let mut before = text.match_indices(&*query).map(|(i, _)| &text[..i]);
            let first = before.next()?;
            let begins_word = |b: &str| b.ends_with(|c: char| !c.is_alphanumeric());
            Some(if text == query {
                0
            } else if first.is_empty() {
                2
            } else if begins_word(first) || before.any(begins_word) {
                4
            } else {
                6
            })
        };
        let mut found: Vec<(u8, Found)> = Vec::new();
        for file in self.files().filter(|f| is_wanted(f)) {
            let own = fits(file.shown_name()).map(|rank| (rank, None));
            let metadata = self.contents(&file.path).map(|c| &c.header.metadata);
            let names = metadata.into_iter().flat_map(|m| &m.names);
            let others = names.filter_map(|n| n.name.as_ref());
            let others = others.chain(metadata.into_iter().flat_map(|m| &m.keywords));
            let others = others.filter_map(|word| Some((fits(word)? + 1, Some(word))));
            if let Some((rank, by)) = own.into_iter().chain(others).min_by_key(|(rank, _)| *rank) {
                let (file, by) = (file.clone(), by.cloned());
                found.push((rank, Found { file, by }));
            }
        }
        found.sort_by_key(|(rank, _)| *rank);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_is_the_type() {
        for (path, group) in [
            ("Compendium/Characters/Major/Mara.md", Group::Characters),
            ("compendium/characters/Mara.md", Group::Characters),
            ("Compendium/Settings/Old/Harbour.md", Group::Settings),
            ("Compendium/Themes.md", Group::Other),
            ("Compendium/Mine/a.md", Group::Other),
            ("Publications/Book/Settings/a.md", Group::Publications),
            ("Archive/Compendium/Systems/a.md", Group::Archive),
            ("Research/a.md", Group::Research),
            ("a.md", Group::Other),
        ] {
            assert_eq!(Group::of(path, "Compendium"), group, "{path}");
        }
        let form = |path| Form::of(path, "Lore").map(Form::key);
        assert_eq!(Group::of("Lore/Themes/a.md", "Lore"), Group::Themes);
        assert_eq!(Group::of("Compendium/Themes/a.md", "Lore"), Group::Other);
        assert_eq!(form("Lore/Themes/a.md"), Some("theme"));
        assert_eq!(form("Lore/Themes/a.png"), None);
        assert_eq!(form("Research/a.md"), None);
        assert_eq!(form("lore/characters/minor/Old/a.md"), Some("minor"));
        assert_eq!(form("Lore/Characters/Minor.md"), Some("major"));
        assert_eq!(form("Lore/Settings/Periods/a.md"), Some("period"));
        assert_eq!(form("Lore/Settings/Places/a.md"), Some("place"));
        assert_eq!(form("Lore/Settings/a.md"), Some("place"));
        assert_eq!(Listed::at("Research/a b.md").shown_name(), "a b");
        assert_eq!(Listed::at("Research/a.png").shown_name(), "a.png");
    }
}
