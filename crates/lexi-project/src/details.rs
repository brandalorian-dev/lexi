//! What the Information pane says about a file besides its own header (M4_PLAN 3.5): what
//! links to it, and the entries of the Compendium that it can be linked to.

use crate::index::{Index, LinkPlace, Listed};
use crate::names::{folded, same_name};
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
    /// The group of the file at a place in the project.
    #[must_use]
    pub fn of(path: &str) -> Self {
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
        let found = if is(0, "Compendium") {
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

    fn is_compendium(self) -> bool {
        matches!(
            self,
            Self::Characters | Self::Settings | Self::Organizations | Self::Systems | Self::Themes
        )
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

    /// Whether it is an entry of the Compendium (ADR-0018).
    #[must_use]
    pub fn is_entry(&self) -> bool {
        self.is_text && Group::of(&self.path).is_compendium()
    }
}

/// A file with links to another one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkedFrom {
    pub file: Listed,
    /// The kinds of those in its header, in their order; `None` for one without a kind.
    pub kinds: Vec<Option<String>>,
    /// There is one in its text too.
    pub in_text: bool,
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
                }
            }
        }
        all
    }

    /// The entries of the Compendium with a name or a keyword that has `query` in it. Those
    /// that begin with it come first, then those in which a word does.
    #[must_use]
    pub fn find_entries(&self, query: &str, limit: usize) -> Vec<Found> {
        let query = folded(query.trim());
        if query.is_empty() {
            return Vec::new();
        }
        let fits = |text: &str| -> Option<u8> {
            let text = folded(text);
            let mut before = text.match_indices(&*query).map(|(i, _)| &text[..i]);
            let first = before.next()?;
            let begins_word = |b: &str| b.ends_with(|c: char| !c.is_alphanumeric());
            Some(if first.is_empty() {
                0
            } else if begins_word(first) || before.any(begins_word) {
                2
            } else {
                4
            })
        };
        let mut found: Vec<(u8, Found)> = Vec::new();
        for file in self.files().filter(|f| f.is_entry()) {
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
        found.into_iter().take(limit).map(|(_, f)| f).collect()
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
            assert_eq!(Group::of(path), group, "{path}");
        }
        assert!(Listed::at("Compendium/Themes/a.md").is_entry());
        assert!(!Listed::at("Compendium/Themes/a.png").is_entry());
        assert!(!Listed::at("Research/a.md").is_entry());
        assert_eq!(Listed::at("Research/a b.md").shown_name(), "a b");
        assert_eq!(Listed::at("Research/a.png").shown_name(), "a.png");
    }
}
