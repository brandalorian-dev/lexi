//! The moments of a project: their list in `lexi.yaml` and what has them (ADR-0019).

use lexi_core::Metadata;
use lexi_core::markdown::{metadata_of, unread_moment, with_moment};
use lexi_core::metadata::{EARLIER, same_moment};
use lexi_core::yaml::Value;
use serde::{Deserialize, Serialize};

use super::links::Kept;
use super::{Done, Notice, OperationError, Result, Undo, before_change, is_folder};
use crate::file;
use crate::index::{Index, listed};
use crate::project::{Folder, PROJECT_FILE, Project, ProjectError, moments_in};

/// What happens to the list of moments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MomentChange<'a> {
    /// A new one, after all others.
    Add(&'a str),
    /// It gets this place in the list, counted without it.
    Move(&'a str, usize),
    /// It gets another name, everywhere.
    Rename(&'a str, &'a str),
    /// It goes. What takes place then or has history until then has the other moment
    /// instead.
    Remove(&'a str, Option<&'a str>),
}

/// How to undo a change of moments.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Before {
    /// The list, if it has changed.
    list: Option<Vec<String>>,
    /// The name that a moment has got, and the one it had.
    names: Option<(String, String)>,
    /// That name was in use before, for the moment that has taken the place of the other one.
    #[serde(default)]
    is_merged: bool,
    /// The files in which it has got that.
    files: Vec<String>,
    /// Those for which the names are not enough, because two moments have become one.
    texts: Vec<Kept>,
    /// The tags of folders.
    folders: Vec<(String, Vec<String>)>,
}

/// The folders whose tags have this moment, with all their tags.
fn tagged<'a>(folder: &'a Folder, name: &str, all: &mut Vec<(&'a str, &'a [String])>) {
    for item in &folder.items {
        let Some(folder) = item.folder() else {
            continue;
        };
        if folder.tags.iter().any(|t| same_moment(t, name)) {
            all.push((&item.path, &folder.tags));
        }
        tagged(folder, name, all);
    }
}

/// All folders in this one.
fn folders_in<'a>(folder: &'a Folder, all: &mut Vec<&'a str>) {
    for item in &folder.items {
        if let Some(folder) = item.folder() {
            all.push(&item.path);
            folders_in(folder, all);
        }
    }
}

fn place_of(list: &[String], name: &str) -> Option<usize> {
    list.iter().position(|m| same_moment(m, name))
}

impl Project {
    /// Changes the moments of the project, as one operation. If something cannot be changed
    /// when a moment gets another name, both names stay in the list, and there is a notice.
    ///
    /// # Errors
    /// [`OperationError::Exists`] if there is a moment with the name,
    /// [`OperationError::BadName`] if none can have it, [`OperationError::InUse`] if one that is
    /// used would go without another, or why the list could not be written. Nothing has
    /// changed then.
    pub fn change_moments(&self, index: &mut Index, change: MomentChange) -> Result<Done> {
        let list = self.moments_now()?;
        let name_for = |name: &str, old: Option<&str>| {
            let name = name.trim();
            let is_same = old.is_some_and(|old| same_moment(old, name));
            if name.is_empty() || name.contains(char::is_control) || same_moment(name, EARLIER) {
                Err(OperationError::BadName)
            } else if !is_same && place_of(&list, name).is_some() {
                Err(OperationError::Exists)
            } else {
                Ok(name.to_owned())
            }
        };
        let at = |name| place_of(&list, name).ok_or(OperationError::NoMoment);
        let mut new = list.clone();
        match change {
            MomentChange::Add(name) => new.push(name_for(name, None)?),
            MomentChange::Move(name, to) => {
                let moment = new.remove(at(name)?);
                new.insert(to.min(new.len()), moment);
            }
            MomentChange::Rename(from, to) => {
                let i = at(from)?;
                new[i] = name_for(to, Some(from))?;
                let to = new[i].clone();
                if to == list[i] {
                    return Ok(Done::default());
                }
                return self.replace_moment(index, &list, &new, &list[i], &to);
            }
            MomentChange::Remove(name, instead) => {
                let old = new.remove(at(name)?);
                index.update(listed(&self.tree()));
                match instead {
                    Some(to) => {
                        let is_earlier = same_moment(to, EARLIER);
                        let to = place_of(&new, to).map(|i| new[i].clone());
                        let to = to.or(is_earlier.then(|| EARLIER.to_owned()));
                        let to = to.ok_or(OperationError::NoMoment)?;
                        return self.replace_moment(index, &list, &new, &old, &to);
                    }
                    None if self.uses_moment(index, &old, false) => {
                        return Err(OperationError::InUse);
                    }
                    None => {}
                }
            }
        }
        if new == list {
            return Ok(Done::default());
        }
        self.write_moments(&new)?;
        Ok(Done {
            undo: Some(Undo::of_moments(Before {
                list: Some(list),
                ..Before::default()
            })),
            ..Done::default()
        })
    }

    /// Lets a file or folder take place at a moment, or at none in particular.
    ///
    /// # Errors
    /// [`OperationError::NoMoment`] if there is none with the name, or why the file could not be
    /// changed.
    pub fn set_moment(&self, path: &str, moment: Option<&str>) -> Result<Done> {
        let list = self.moments_now()?;
        let moment = match moment {
            Some(name) => {
                let at = place_of(&list, name).ok_or(OperationError::NoMoment)?;
                Some(&*list[at])
            }
            None => None,
        };
        if !is_folder(&self.on_disk(path)?) {
            return self.change_metadata(path, |m| m.set_moment(moment, &list));
        }
        self.folder(path)?;
        let before = self.folder_tags(path)?;
        self.edit_tags(path, |m| m.set_moment(moment, &list))?;
        let changed = self.folder_tags(path)? != before;
        Ok(Done {
            undo: changed.then(|| {
                Undo::of_moments(Before {
                    folders: vec![(path.to_owned(), before)],
                    ..Before::default()
                })
            }),
            ..Done::default()
        })
    }

    /// The list as it is on disk now.
    fn moments_now(&self) -> Result<Vec<String>> {
        moments_in(&self.settings()?).ok_or(OperationError::Damaged)
    }

    fn write_moments(&self, list: &[String]) -> Result<()> {
        let value = (!list.is_empty()).then(|| Value::List(list.to_vec()));
        before_change();
        let written = self.change_settings(|settings| {
            let set = settings.set("moments", value.as_ref());
            set.map_err(|_| ProjectError::Damaged)
        });
        written.map_err(|e| match e {
            ProjectError::File(e) => e.into(),
            _ => OperationError::Damaged,
        })
    }

    /// Whether a file or folder has a moment, one of the Compendium also by a tag if `all_tags`.
    fn uses_moment(&self, index: &Index, name: &str, all_tags: bool) -> bool {
        let tree = self.tree();
        let mut folders = Vec::new();
        tagged(&tree, name, &mut folders);
        let mut files = index.files();
        !folders.is_empty()
            || files.any(|f| {
                // A tag of an entry says nothing about a moment.
                let tags = all_tags || index.form_of(&f.path).is_none();
                let contents = index.contents(&f.path);
                contents.is_some_and(|c| c.header.metadata.has_moment(name, tags))
            })
            || !self.unread_with(index, &tree, name).is_empty()
    }

    /// The files and folders that name a moment where Lexi cannot read it.
    fn unread_with(&self, index: &Index, tree: &Folder, name: &str) -> Vec<String> {
        let files = index.files().filter(|f| {
            let header = index.contents(&f.path).map(|c| &c.header);
            let header = header.filter(|h| h.problem.is_some() || !h.unusable.is_empty());
            header.is_some_and(|h| {
                let text = self.text_of(&f.path);
                text.is_ok_and(|t| unread_moment(&t, h, name))
            })
        });
        let mut all: Vec<String> = files.map(|f| f.path.clone()).collect();
        let mut folders = Vec::new();
        folders_in(tree, &mut folders);
        let folders = folders.into_iter().filter(|path| {
            let file = super::folder_file(&self.root().join(path));
            let settings = crate::settings::Settings::read(&file);
            settings.is_ok_and(|s| s.has_unread_moment(name))
        });
        all.extend(folders.map(str::to_owned));
        all
    }

    /// Gives a moment another name, or puts another one in its place. `new` is the list from
    /// then on.
    ///
    /// Until all is done both are in the list, next to each other. So wherever it stops, each
    /// file has a moment that counts.
    fn replace_moment(
        &self,
        index: &mut Index,
        list: &[String],
        new: &[String],
        from: &str,
        to: &str,
    ) -> Result<Done> {
        let tree = self.tree();
        index.update(listed(&tree));
        let files = index.files().filter(|f| {
            let contents = index.contents(&f.path);
            contents.is_some_and(|c| c.header.metadata.has_moment(from, true))
        });
        let files: Vec<String> = files.map(|f| f.path.clone()).collect();
        let mut folders = Vec::new();
        tagged(&tree, from, &mut folders);
        let unread = self.unread_with(index, &tree, from);
        let is_merged = !same_moment(from, to) && self.uses_moment(index, to, true);

        let mut both = list.to_vec();
        if place_of(list, to).is_none() && !same_moment(to, EARLIER) {
            let at = place_of(list, from).map_or(list.len(), |i| i + 1);
            both.insert(at, to.to_owned());
        }
        if both != list {
            self.write_moments(&both)?;
        }
        let mut done = Done::default();
        let mut before = Before {
            list: Some(list.to_vec()),
            names: Some((to.to_owned(), from.to_owned())),
            is_merged,
            ..Before::default()
        };
        done.notices.extend(unread.into_iter().map(Notice::Moments));
        for path in files {
            match self.rename_moment_in(&path, from, to) {
                Ok(None) => {}
                Ok(Some(kept)) => {
                    done.moved.push((path.clone(), path.clone()));
                    // If it cannot be read now, all of the old text is kept.
                    let now = self.text_of(&path).ok();
                    let back = now.and_then(|text| with_moment(&text, to, from));
                    if back.as_deref() == Some(&*kept.text) {
                        before.files.push(path);
                    } else {
                        before.texts.push(kept);
                    }
                }
                Err(_) if done.notices.contains(&Notice::Moments(path.clone())) => {}
                Err(_) => done.notices.push(Notice::Moments(path)),
            }
        }
        for (path, tags) in folders {
            match self.edit_tags(path, |m| m.rename_tag(from, to)) {
                Ok(()) => before.folders.push((path.to_owned(), tags.to_vec())),
                Err(_) if done.notices.contains(&Notice::Moments(path.to_owned())) => {}
                Err(_) => done.notices.push(Notice::Moments(path.to_owned())),
            }
        }
        if done.notices.is_empty() && self.write_moments(new).is_err() {
            // Nothing is lost with both of them.
            done.notices.push(Notice::Moments(PROJECT_FILE.to_owned()));
        }
        done.moments = Some((from.to_owned(), to.to_owned()));
        done.undo = Some(Undo::of_moments(before));
        Ok(done)
    }

    /// The text that a file had before, if it has changed.
    fn rename_moment_in(&self, path: &str, from: &str, to: &str) -> Result<Option<Kept>> {
        let done = self.change_metadata(path, |m| m.rename_moment(from, to))?;
        Ok(done.undo.and_then(|undo| undo.changed))
    }

    fn text_of(&self, path: &str) -> Result<String> {
        Ok(file::read(&self.item(path)?)?.0)
    }

    fn folder_tags(&self, path: &str) -> Result<Vec<String>> {
        let settings = crate::settings::Settings::read(&super::folder_file(&self.folder(path)?))?;
        Ok(settings.metadata().metadata.tags)
    }

    fn edit_tags(&self, folder: &str, change: impl Fn(&mut Metadata)) -> Result<()> {
        self.edit_folder_file(folder, |settings| {
            let mut metadata = settings.metadata().metadata;
            change(&mut metadata);
            let set = settings.set_metadata(&metadata);
            set.map_err(|_| OperationError::Damaged)
        })
    }

    pub(super) fn moments_back(&self, before: &Before) -> Result<Done> {
        let mut done = Done::default();
        let now = self.moments_now()?;
        if let Some(list) = &before.list {
            // The old names first, so that each file has one that counts.
            let mut both = list.clone();
            let more = now.iter().filter(|m| place_of(list, m).is_none());
            both.extend(more.cloned());
            let is_enough = before.names.is_none();
            self.write_moments(if is_enough { list } else { &both })?;
        }
        if let Some((from, to)) = &before.names {
            let mut renamed = Vec::new();
            let mut rename =
                |done: &mut Done, path: &String| match self.rename_moment_in(path, from, to) {
                    Ok(_) => {
                        done.moved.push((path.clone(), path.clone()));
                        renamed.push(path.clone());
                    }
                    Err(_) => done.notices.push(Notice::Moments(path.clone())),
                };
            for path in &before.files {
                rename(&mut done, path);
            }
            for kept in &before.texts {
                let had_both = || metadata_of(&kept.text).metadata.has_moment(from, true);
                if self.text_back(kept).is_ok() {
                    done.moved.push((kept.path.clone(), kept.path.clone()));
                } else if had_both() {
                    // It has changed since, and what was there of which moment does not show.
                    done.notices.push(Notice::Moments(kept.path.clone()));
                } else {
                    rename(&mut done, &kept.path);
                }
            }
            done.moments_in = before.is_merged.then_some(renamed);
            done.moments = Some((from.clone(), to.clone()));
        }
        for (path, tags) in &before.folders {
            let set = self
                .folder(path)
                .and_then(|_| self.edit_tags(path, |m| m.tags.clone_from(tags)));
            if let Err(e) = set {
                if before.names.is_none() {
                    return Err(e);
                }
                done.notices.push(Notice::Moments(path.clone()));
            }
        }
        if let Some(list) = before.list.as_ref().filter(|_| done.notices.is_empty()) {
            self.write_moments(list)?;
        }
        Ok(done)
    }
}
