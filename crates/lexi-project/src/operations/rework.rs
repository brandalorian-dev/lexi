//! An entry of the Compendium gets another name, goes to the Archive or is deleted, or says
//! something else about its names (M4_PLAN 3.4): what becomes of the links to it.

use std::collections::HashMap;

use lexi_core::markdown::{
    mentions, metadata_of, title_of, with_metadata, with_rework, with_title,
};
use lexi_core::metadata::{Name, Times};
use lexi_core::{LinkWords, Rework};
use serde::{Deserialize, Serialize};

use super::links::{Kept, names};
use super::{Done, OperationError, Result, Undo, same_or_in};
use crate::file::{self, Version};
use crate::index::{Contents, Index};
use crate::project::Project;

/// What happens to the files themselves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action<'a> {
    /// They stay where they are.
    Stay,
    /// One gets another name.
    Rename(&'a str, &'a str),
    /// These go to the Archive.
    Archive(&'a [&'a str]),
    /// These go to the recycle bin.
    Delete(&'a [&'a str]),
}

/// What becomes of the links that lead to an entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinksTo {
    /// They lead there, and their words stay.
    Keep,
    /// They go; their words stay as plain text.
    Remove,
    /// They show other words, by those that they show now. Others stay.
    Say(Vec<(String, String)>),
}

/// A name as it is to be: `from` is its number in the header now, or `None` if it is new.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NameChange {
    pub from: Option<usize>,
    pub name: Option<String>,
    pub kind: Option<String>,
    /// Whether it is underlined in texts, if that is said.
    pub underline: Option<bool>,
    pub times: Times,
}

/// Another text for a field in the group `at` of a field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupChange {
    pub field: String,
    pub at: usize,
    pub name: String,
    pub text: String,
}

/// What happens to one entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryChange {
    pub path: String,
    /// All its names, if they change.
    pub names: Option<Vec<NameChange>>,
    pub group: Option<GroupChange>,
    pub links: LinksTo,
}

/// The links to one entry, for the files on disk and for documents that are open.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reworded {
    /// Where the entry was.
    path: String,
    /// What the links to it say, by [`lexi_core::link_name`].
    pub targets: Vec<String>,
    /// The words that they show, and what they show from now on. `None` if they go.
    pub words: Option<Vec<(String, String)>>,
}

/// What happens to links and headers along with an operation. It is written down for after a
/// crash, and for undoing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Work {
    pub links: Vec<Reworded>,
    /// The links from what is in here stay.
    pub within: Vec<String>,
    /// It takes back what was done.
    pub back: bool,
    /// The files whose header changes too.
    pub headers: Vec<String>,
    /// Files move first, and without that nothing is to be done.
    pub(super) waits: bool,
    /// The files that change, with the versions they have before; also those in `within`, which
    /// can be left behind.
    pub(super) files: Vec<(String, String)>,
    /// What files are to say; for those here that counts.
    pub(super) texts: Vec<Kept>,
}

impl Reworded {
    /// Its file is at another place now.
    pub(super) fn moved(&mut self, place: impl Fn(&str) -> Option<String>) {
        self.path = place(&self.path).unwrap_or_default();
    }
}

impl Work {
    pub(super) fn rework(&self) -> Rework {
        let mut rework = Rework::default();
        for entry in &self.links {
            let words = match &entry.words {
                Some(words) => LinkWords::Say(words.iter().cloned().collect()),
                None => LinkWords::Remove,
            };
            rework.add(entry.targets.iter().cloned(), words);
        }
        rework
    }

    pub(super) fn is_within(&self, path: &str) -> bool {
        self.within.iter().any(|w| same_or_in(path, w))
    }

    /// The same without what belongs to entries whose files have not moved. Links from what
    /// was left behind go too.
    pub(super) fn retain(&mut self, has_moved: impl Fn(&str) -> bool) {
        if self.waits {
            self.links.retain(|entry| has_moved(&entry.path));
            self.within.retain(|path| has_moved(path));
        }
    }

    /// What takes it back. `versions` are those that the files have after it.
    pub(super) fn reversed(&self, versions: Vec<(String, String)>, texts: Vec<Kept>) -> Self {
        let links = self.links.iter().map(|entry| {
            let mut words: Vec<(String, String)> = Vec::new();
            for (old, new) in entry.words.iter().flatten() {
                // Files in which that is not enough are in `texts`.
                if !words.iter().any(|(n, _)| n == new) {
                    words.push((new.clone(), old.clone()));
                }
            }
            Reworded {
                words: Some(words),
                ..entry.clone()
            }
        });
        Self {
            links: links.collect(),
            within: self.within.clone(),
            back: !self.back,
            headers: self.headers.clone(),
            waits: self.waits,
            files: versions,
            texts,
        }
    }
}

/// Whether a file that says `now` still has the version that it had when `kept` was noted, but
/// for its title.
pub(super) fn is_as_noted(kept: &Kept, now: &str) -> bool {
    let is = |text: &str| Version::of(text.as_bytes()).as_str() == kept.version;
    let title = title_of(kept.after.as_ref().unwrap_or(&kept.text));
    is(now) || with_title(now, title.as_deref()).is_ok_and(|text| is(&text))
}

impl Project {
    /// Runs an operation on entries of the Compendium, and changes along with it what they say
    /// about their names and what the links to them show, as one operation. The links lead
    /// where they did, as with [`following`](Self::following), which this is besides.
    ///
    /// # Errors
    /// Those of the operation, or [`OperationError::Header`] if the header of an entry cannot
    /// be changed. Then nothing has changed.
    pub fn change_entries(
        &self,
        index: &mut Index,
        names: &[String],
        action: Action,
        changes: &[EntryChange],
    ) -> Result<Done> {
        self.reworking(index, names, action, changes, |project| match action {
            Action::Stay => Ok(Done {
                undo: Some(Undo::empty()),
                ..Done::default()
            }),
            Action::Rename(path, name) => project.rename(path, name),
            Action::Archive(paths) => project.archive(paths),
            Action::Delete(paths) => project.delete(paths),
        })
    }

    /// How often these names stand in the texts of the project without a link.
    #[must_use]
    pub fn mentions(&self, files: &[String], names: &[String]) -> usize {
        let texts = files.iter();
        let texts = texts.filter_map(|path| file::read(&self.root().join(path)).ok());
        texts.map(|(text, _)| mentions(&text, names)).sum()
    }

    /// Works out what is to be done besides the operation, before anything changes. `targets`
    /// are the names in links with the file that each leads to.
    pub(super) fn work(
        &self,
        index: &Index,
        targets: &[(String, String)],
        action: Action,
        changes: &[EntryChange],
    ) -> Result<Option<Work>> {
        let mut work = Work {
            waits: action != Action::Stay,
            within: match action {
                Action::Archive(paths) | Action::Delete(paths) => {
                    paths.iter().map(|p| (*p).to_owned()).collect()
                }
                _ => Vec::new(),
            },
            ..Work::default()
        };
        for change in changes {
            let words = match &change.links {
                LinksTo::Keep => continue,
                LinksTo::Remove => None,
                LinksTo::Say(words) => Some(words.clone()),
            };
            let targets = targets.iter().filter(|(_, path)| *path == change.path);
            work.links.push(Reworded {
                path: change.path.clone(),
                targets: targets.map(|(name, _)| name.clone()).collect(),
                words,
            });
        }
        let rework = work.rework();
        for change in changes {
            if change.names.is_none() && change.group.is_none() {
                continue;
            }
            let (before, version) = file::read(&self.item(&change.path)?)?;
            let mut metadata = metadata_of(&before).metadata;
            let was = metadata.clone();
            if let Some(names) = &change.names {
                let names = names.iter().cloned().map(|n| {
                    let name = Name {
                        name: n.name,
                        kind: n.kind,
                        underline: n.underline,
                        times: n.times,
                        ..Name::default()
                    };
                    (n.from, name)
                });
                if !metadata.set_names(names) {
                    return Err(OperationError::Header);
                }
            }
            if let Some(GroupChange {
                field,
                at,
                name,
                text,
            }) = &change.group
                && !metadata.set_in_group(field, *at, name, text)
            {
                return Err(OperationError::Header);
            }
            if metadata == was {
                continue;
            }
            let text = with_metadata(&before, &metadata).map_err(|_| OperationError::Header)?;
            work.headers.push(change.path.clone());
            work.texts.push(Kept {
                path: change.path.clone(),
                version: version.as_str().to_owned(),
                text: with_rework(&text, &rework).0,
                after: None,
            });
        }
        let is_changed = |path: &str, contents: &Contents| {
            work.texts.iter().any(|t| t.path == path)
                || names(contents).any(|n| rework.of(&n).is_some())
        };
        let files = index.files().filter_map(|f| {
            let contents = index.contents(&f.path)?;
            is_changed(&f.path, contents)
                .then(|| (f.path.clone(), contents.version.as_str().to_owned()))
        });
        work.files = files.collect();
        let is_empty = work.links.is_empty() && work.texts.is_empty();
        Ok((!is_empty).then_some(work))
    }
}

/// The versions as they can be looked up.
pub(super) fn by_path(files: &[(String, String)]) -> HashMap<&str, &str> {
    files.iter().map(|(p, v)| (&**p, &**v)).collect()
}
