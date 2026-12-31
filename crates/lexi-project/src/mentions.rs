//! The words of a project that lead to entries of its Compendium, and the files that mention
//! an entry (M4_PLAN section 3.8).

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use lexi_core::keywords::{Keyword, Keywords, Role};
use lexi_core::markdown;
use lexi_core::metadata::Name;

use crate::details::Group;
use crate::file::{self, Version};
use crate::index::{Index, Listed};
use crate::name_kinds::{Kind, Usage};
use crate::names::folded;
use crate::project::side_by_side;

/// The words that lead to entries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Words {
    /// The entries, by the numbers that the words name them with.
    pub entries: Vec<Listed>,
    pub words: Vec<Keyword>,
}

/// Whether names of a kind are underlined if they do not say so themselves.
fn is_found(kind: Option<&Kind>, group: Group) -> bool {
    kind.map_or(group != Group::Themes, |k| k.found)
}

/// How a name is found in texts, or `None` if it is not. `underline` is what it says itself.
/// `kind` is `None` for one without a kind, or of one that is not listed.
fn role(kind: Option<&Kind>, group: Group, underline: Option<bool>) -> Option<Role> {
    let usage = kind.map_or(Usage::Alone, |k| k.usage);
    let found = is_found(kind, group);
    if underline == Some(true) {
        return Some(Role::Name);
    }
    let is_off = underline == Some(false);
    match usage {
        _ if group == Group::Themes => None,
        // "Red" can be too common a word, but "Red Voss" is not.
        Usage::Alone | Usage::Built if found && is_off => Some(Role::Within),
        Usage::Alone | Usage::Built if found => Some(Role::Name),
        Usage::Alone => None,
        _ if is_off => None,
        // A middle initial.
        Usage::Built | Usage::Within => Some(Role::Within),
        Usage::InFront => Some(Role::InFront),
        Usage::Behind => Some(Role::Behind),
    }
}

impl Index {
    /// The words of all entries. `kinds` has the kinds of names for a type of entries
    /// ([`Project::name_kinds`](crate::project::Project::name_kinds)). Names that no longer hold
    /// count too: earlier books have them.
    #[must_use]
    pub fn words(&self, kinds: impl Fn(Group) -> Vec<Kind>) -> Words {
        let mut known: HashMap<Group, HashMap<String, Kind>> = HashMap::new();
        let mut all = Words::default();
        for file in self.files() {
            if self.form_of(&file.path).is_none() {
                continue;
            }
            let group = self.group_of(&file.path);
            let kinds = known.entry(group).or_insert_with(|| {
                let kinds = kinds(group).into_iter();
                kinds.map(|k| (folded(&k.name), k)).collect()
            });
            let Ok(entry) = u32::try_from(all.entries.len()) else {
                break;
            };
            let mut add = |text: &str, role: Option<Role>| {
                all.words.extend(role.map(|role| Keyword {
                    text: text.to_owned(),
                    entry,
                    role,
                }));
            };
            let metadata = self.contents(&file.path).map(|c| &c.header.metadata);
            let names = metadata.map_or(&[][..], |m| &m.names);
            let role_of = |name: &Name| {
                let kind = name.kind.as_deref().and_then(|k| kinds.get(&folded(k)));
                role(kind, group, name.underline)
            };
            // Without an item of its own the name of the file counts, also where the same name
            // is a rank. If that one is switched off, so is this: the form shows only that one
            // (`isUnderlined` in names.ts).
            let is_on = |name: &Name| {
                let kind = name.kind.as_deref().and_then(|k| kinds.get(&folded(k)));
                name.underline.unwrap_or(is_found(kind, group))
            };
            let mut same = names
                .iter()
                .filter(|n| n.name.as_deref() == Some(file.shown_name()) && n.times.until.is_none())
                .peekable();
            let is_off = same.peek().is_some() && !same.any(is_on);
            if !is_off && names.iter().all(|n| n.name.is_some()) {
                add(file.shown_name(), role(None, group, None));
            }
            for name in names {
                let text = name.name.as_deref().unwrap_or(file.shown_name());
                add(text, role_of(name));
            }
            for word in metadata.into_iter().flat_map(|m| &m.keywords) {
                add(word, Some(Role::Name));
            }
            all.entries.push(file.clone());
        }
        all
    }

    /// The Markdown files with what tells whether each has changed.
    #[must_use]
    pub fn versions(&self) -> Vec<(String, Version)> {
        let files = self.files().filter(|f| f.is_text);
        let files = files.filter_map(|f| {
            let contents = self.contents(&f.path)?;
            Some((f.path.clone(), contents.version.clone()))
        });
        files.collect()
    }
}

/// Which entries each file mentions. A file is only read again once it has changed, or the
/// words have.
#[derive(Default)]
pub struct Mentions {
    words: Words,
    keywords: Keywords,
    /// By their paths, with the numbers of the entries.
    files: HashMap<String, (Version, Arc<HashSet<u32>>)>,
}

impl Mentions {
    /// The words to look for.
    pub fn set_words(&mut self, words: Words) {
        if self.words != words {
            self.keywords = Keywords::new(words.words.iter().cloned());
            self.words = words;
            self.files.clear();
        }
    }

    /// Reads those of `files` that are not known as they are now. If `goes_on` says no, which
    /// is asked before each file, it stops, keeps what it has, and returns false.
    pub fn read(
        &mut self,
        root: &Path,
        files: &[(String, Version)],
        goes_on: &(dyn Fn() -> bool + Sync),
    ) -> bool {
        let is_known = |(path, version): &&(String, Version)| {
            self.files.get(path).is_some_and(|(v, _)| v == version)
        };
        let new: Vec<_> = files.iter().filter(|f| !is_known(f)).collect();
        let numbers = self.words.entries.iter().zip(0..);
        let numbers: HashMap<&str, u32> = numbers.map(|(e, n)| (&*e.path, n)).collect();
        let found = side_by_side(new.len(), |i| {
            let (path, _) = new[i];
            // One that cannot be read now mentions nothing, until it can.
            goes_on().then(|| {
                let (text, version) = file::read(&root.join(path)).ok()?;
                let own = numbers.get(&**path).copied();
                Some((path.clone(), (version, Arc::new(self.look(&text, own)))))
            })
        });
        let is_done = found.iter().all(Option::is_some);
        self.files.extend(found.into_iter().flatten().flatten());
        is_done
    }

    /// The entries that a text mentions outside links.
    fn look(&self, text: &str, own: Option<u32>) -> HashSet<u32> {
        let document = markdown::read(text).document;
        let blocks = document.blocks().iter();
        blocks
            .flat_map(|b| self.keywords.find_in(b, own))
            .flat_map(|m| m.entries)
            .collect()
    }

    /// The entries that a file mentions, in the order of the tree.
    pub fn in_file(&self, path: &str) -> impl Iterator<Item = &Listed> {
        let found = self.files.get(path).map(|(_, all)| Arc::clone(all));
        let entries = self.words.entries.iter().zip(0u32..);
        entries.filter_map(move |(entry, n)| found.as_ref()?.contains(&n).then_some(entry))
    }

    /// Those of `files` that mention the entry at `path`.
    #[must_use]
    pub fn of_entry<'a>(&self, path: &str, files: &'a [(String, Version)]) -> Vec<&'a str> {
        let mut entries = self.words.entries.iter().zip(0u32..);
        let Some((_, entry)) = entries.find(|(e, _)| e.path == path) else {
            return Vec::new();
        };
        let mentions = |path: &str| {
            let found = self.files.get(path);
            found.is_some_and(|(_, all)| all.contains(&entry))
        };
        let files = files.iter().map(|(path, _)| &**path);
        files.filter(|path| mentions(path)).collect()
    }
}
