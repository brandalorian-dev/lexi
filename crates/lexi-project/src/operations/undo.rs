//! Undoing one operation (M3_PLAN 3.5).
//!
//! Before an operation Lexi notes what it can change: the names and titles of the items,
//! the orders of the folders they are in and the records of the Archive. Undoing brings
//! back exactly that. It follows the same rules as the operations: nothing is replaced,
//! and all files are shown wherever it stops.

use lexi_core::yaml::Record;
use serde::{Deserialize, Serialize};

use super::links::Kept;
use super::{
    Done, Notice, OperationError, Result, before_change, field, is_called, is_folder, is_own,
    is_plain, order, same_or_in, split,
};
use crate::file;
use crate::names::same_name;
use crate::project::{FolderProblem, Project};
use crate::settings::Settings;

/// What it takes to undo an operation. Only the last one can be undone: others would
/// have changed the same folders since.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Undo {
    /// In the order in which they were moved.
    items: Vec<Step>,
    /// The folders whose order has changed.
    folders: Vec<OrderBefore>,
    /// The records of the Archive, if they have changed.
    archived: Option<Vec<Record>>,
    /// What links say since, and what they said before.
    pub(super) links: Vec<(String, String)>,
    /// Files whose links that is not enough for.
    pub(super) texts: Vec<Kept>,
    /// What links say that has led to one file only since.
    pub(super) vague: Vec<String>,
    /// A file of which only the header was changed.
    #[serde(default)]
    pub(super) changed: Option<Kept>,
    /// What the Compendium was called, for an operation that has done nothing else.
    #[serde(default)]
    compendium: Option<String>,
    /// For an operation that has changed nothing but moments.
    #[serde(default)]
    moments: Option<super::moments::Before>,
    /// For an operation that has only changed what a folder says about itself.
    #[serde(default)]
    pub(super) about: Option<super::metadata::AboutBefore>,
    /// What has happened to links and headers besides, the other way round.
    #[serde(default)]
    pub(super) work: Option<super::rework::Work>,
}

impl Undo {
    /// For an operation that has done nothing but give a file another text.
    pub(super) fn of_text(changed: Kept) -> Self {
        Self {
            changed: Some(changed),
            ..Self::empty()
        }
    }

    pub(super) fn of_compendium(name: &str) -> Self {
        Self {
            compendium: Some(name.to_owned()),
            ..Self::empty()
        }
    }

    pub(super) fn of_moments(before: super::moments::Before) -> Self {
        Self {
            moments: Some(before),
            ..Self::empty()
        }
    }

    pub(super) fn of_about(before: super::metadata::AboutBefore) -> Self {
        Self {
            about: Some(before),
            ..Self::empty()
        }
    }

    pub(super) fn empty() -> Self {
        Self {
            items: Vec::new(),
            folders: Vec::new(),
            archived: None,
            links: Vec::new(),
            texts: Vec::new(),
            vague: Vec::new(),
            changed: None,
            compendium: None,
            moments: None,
            about: None,
            work: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Step {
    from: String,
    to: String,
    /// The operation has changed the title, which was `title`.
    retitled: bool,
    title: Option<String>,
}

/// The order of a folder before the operation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct OrderBefore {
    folder: String,
    /// All names in the order they were shown; `None` where names decided it.
    shown: Option<Vec<String>>,
    /// What `folder.yaml` said.
    written: Option<Vec<String>>,
}

/// What an operation can change, before it does.
struct Before {
    titles: Vec<(String, Option<String>)>,
    folders: Vec<OrderBefore>,
    archived: Option<Vec<Record>>,
}

impl Project {
    /// Runs an operation on `paths` that changes the order of no other folders than
    /// `folders`, and notes how to undo it. If it fails at the first item, nothing has
    /// changed.
    pub(super) fn undoable(
        &self,
        paths: &[&str],
        folders: &[&str],
        operation: impl FnOnce() -> Result<Done>,
    ) -> Result<Done> {
        let mut before = Before {
            titles: Vec::new(),
            folders: Vec::new(),
            archived: self.records().ok(),
        };
        for path in paths.iter().filter(|p| self.item(p).is_ok()) {
            before.titles.push(((*path).to_owned(), self.title(path)));
        }
        for folder in folders {
            if !before.folders.iter().any(|f| f.folder == *folder) {
                before.folders.extend(self.order_of(folder));
            }
        }
        let mut done = operation()?;
        let steps = std::mem::take(&mut done.moved);
        done.moved = joined(&steps);
        done.undo = self.undo_of(before, steps, &done.moved);
        if done.failed.is_some() && done.moved.is_empty() {
            // Names and records were written for items that did not come.
            if let Some(undo) = done.undo.take() {
                let _ = self.put_back(&undo);
            }
        }
        Ok(done)
    }

    fn undo_of(
        &self,
        before: Before,
        steps: Vec<(String, String)>,
        moved: &[(String, String)],
    ) -> Option<Undo> {
        let items: Vec<Step> = steps
            .into_iter()
            .zip(moved)
            .map(|((from, to), (start, now))| {
                let title = before.titles.iter().find(|(path, _)| path == start);
                let title = title.and_then(|(_, title)| title.clone());
                Step {
                    retitled: self.title(now) != title,
                    from,
                    to,
                    title,
                }
            })
            .collect();
        let changed = |f: &OrderBefore| self.order_of(&f.folder).as_ref() != Some(f);
        let folders: Vec<_> = before.folders.into_iter().filter(changed).collect();
        let archived = before
            .archived
            .filter(|old| self.records().ok().as_ref() != Some(old));
        let changes = !folders.is_empty()
            || archived.is_some()
            || items.iter().any(|i| i.from != i.to || i.retitled);
        changes.then_some(Undo {
            items,
            folders,
            archived,
            ..Undo::empty()
        })
    }

    /// Puts everything back to how it was before an operation, or nothing: if one item
    /// cannot be put back, the others stay too, and it can be tried again. That happens
    /// if another program holds it, or has made something with its old name since.
    ///
    /// # Errors
    /// Nothing was moved. The item that cannot be put back is in [`Done::failed`].
    pub fn undo(&self, undo: &Undo) -> Result<Done> {
        self.announce_undo(undo);
        if let Some(name) = &undo.compendium {
            let mut done = self.rename_compendium(name)?;
            done.undo = None;
            return Ok(done);
        }
        if let Some(moments) = &undo.moments {
            return self.moments_back(moments);
        }
        if let Some(about) = &undo.about {
            return self.about_back(about);
        }
        let steps: Vec<_> = undo
            .items
            .iter()
            .map(|i| (i.from.clone(), i.to.clone()))
            .collect();
        let now = joined(&steps);
        let paths: Vec<&str> = now.iter().map(|(_, now)| now.as_str()).collect();
        let folders: Vec<&str> = undo
            .folders
            .iter()
            .map(|f| f.folder.as_str())
            .chain(paths.iter().map(|p| split(p).0))
            .collect();
        let mut done = self.undoable(&paths, &folders, || self.put_back(undo))?;
        let again = done.undo.take();
        if let Some((failed, _)) = &mut done.failed {
            // Under the path that the caller knows.
            if let Some(i) = undo.items.iter().position(|i| i.to == *failed) {
                failed.clone_from(&now[i].1);
            }
            if let Some(again) = again
                && self.put_back(&again).is_ok_and(|d| d.failed.is_none())
            {
                done.moved.clear();
                done.notices.clear();
            }
        }
        // In the order of the operation.
        done.moved.reverse();
        Ok(done)
    }

    fn put_back(&self, undo: &Undo) -> Result<Done> {
        let mut done = Done::default();
        if let Some(changed) = &undo.changed {
            self.text_back(changed)?;
        }
        self.announce(
            undo.items
                .iter()
                .rev()
                .map(|i| (i.to.clone(), i.from.clone())),
        );
        // As in the operations: records and names are there before the items are. Without a
        // record the Archive could not give an item back, so then it does not get any.
        let back = |keep| match &undo.archived {
            Some(records) => self.records_back(records, keep),
            None => Ok(()),
        };
        let into_archive =
            |i: &Step| self.is_archive(split(&i.from).0) && !self.is_archive(split(&i.to).0);
        let recorded = back(true);
        if undo.items.iter().any(into_archive) {
            recorded?;
        } else {
            done.note(recorded, Notice::Records);
        }
        for order in &undo.folders {
            // A folder may only get its old path back below.
            let _ = self.order_back(order);
        }
        for item in undo.items.iter().rev() {
            if let Err(e) = self.step_back(item, &mut done) {
                done.failed = Some((item.to.clone(), e));
                break;
            }
            done.moved.push((item.to.clone(), item.from.clone()));
        }
        let moves = undo.items.iter().any(|i| i.from != i.to);
        if done.failed.is_none() {
            for order in &undo.folders {
                let ordered = self.order_back(order);
                if !moves {
                    ordered?;
                } else {
                    done.note(ordered, Notice::Order(order.folder.clone()));
                }
            }
        }
        // Without those of items that are no longer there. They do no harm.
        let _ = back(done.failed.is_some());
        Ok(done)
    }

    fn step_back(&self, step: &Step, done: &mut Done) -> Result<()> {
        let Step { from, to, .. } = step;
        let disk = self.item(to)?;
        if from != to {
            let ((folder, name), (now_in, now)) = (split(from), split(to));
            if !is_plain(name) || (is_own(folder, name) && !is_folder(&disk)) {
                return Err(OperationError::NotInProject);
            }
            let parent = self.folder(folder)?;
            let only_case = folder == now_in && same_name(name, now);
            if !only_case && self.is_taken(folder, name)? {
                return Err(OperationError::Exists);
            }
            before_change();
            file::rename(&disk, &parent.join(name))?;
        }
        let is_link = self.root().join(from).is_symlink();
        if step.retitled && !is_link && self.title(from) != step.title {
            let written = self.write_title(from, step.title.as_deref());
            done.note(written, Notice::Title(from.clone()));
        }
        Ok(())
    }

    /// The order of a folder now, or `None` if its `folder.yaml` cannot be understood or
    /// it is not there. (A fixed folder always counts as there: it is made when needed.)
    /// A record of the Archive can name a folder that comes back with the operation:
    /// [`Project::restore`] names the place in the Archive too, where it is before.
    pub(super) fn order_of(&self, folder: &str) -> Option<OrderBefore> {
        // That record can hold any text. A full path, such as one on another computer, would
        // take the place of the project's own, and on Windows even a look there signs the
        // user in.
        let disk = self.on_disk(folder).ok()?;
        if !is_folder(&disk) && self.fixed_in(folder).is_none() {
            return None;
        }
        let shown = self.list(folder);
        let settings = Settings::read(&super::folder_file(&disk)).ok()?;
        let written = order(&settings).ok()?;
        let all = super::all_names(&shown, &written);
        let has_order = settings.get("order").is_ok_and(|o| o.is_some());
        Some(OrderBefore {
            folder: folder.to_owned(),
            shown: shown.own_order.then_some(all),
            written: has_order.then_some(written),
        })
    }

    /// Gives a folder its order back. Items that were not there then stay behind the
    /// one that is in front of them now.
    fn order_back(&self, before: &OrderBefore) -> Result<()> {
        self.folder(&before.folder)?;
        self.edit_folder_file(&before.folder, |settings| {
            let now = self.list(&before.folder);
            if now.problems.contains(&FolderProblem::Order) {
                return Err(OperationError::Damaged);
            }
            let mut value = before.written.clone();
            if let Some(shown) = &before.shown {
                let mut list = shown.clone();
                let mut front = 0;
                for item in now.items.iter().filter(|i| !i.fixed) {
                    let at = list.iter().position(|n| *n == item.name);
                    let at = at.unwrap_or_else(|| {
                        list.insert(front, item.name.clone());
                        front
                    });
                    front = at + 1;
                }
                if list != *shown {
                    value = Some(list);
                }
            }
            let value = value.map(lexi_core::yaml::Value::List);
            let set = settings.set("order", value.as_ref());
            set.map_err(|_| OperationError::Damaged)
        })
    }

    /// Gives the Archive its records back. `keep` keeps newer ones of items that are there.
    fn records_back(&self, before: &[Record], keep: bool) -> Result<()> {
        let archive = self.archive_folder();
        let folder = self.folder(&archive)?;
        self.edit_archive(|list| {
            let newer = |r: &Record| {
                field(r, "name").is_some_and(|name| {
                    keep && !before.iter().any(|b| is_called(b, name))
                        && is_plain(name)
                        && folder.join(name).symlink_metadata().is_ok()
                })
            };
            let newer: Vec<Record> = list.iter().filter(|r| newer(r)).cloned().collect();
            *list = before.iter().cloned().chain(newer).collect();
        })
    }
}

#[cfg(test)]
impl Undo {
    /// As a damaged one could come back from the interface.
    pub(super) fn with_first_path(mut self, from: &str) -> Self {
        from.clone_into(&mut self.items[0].from);
        self
    }
}

/// Moves one after the other, as if at once: an item that was put into a folder which
/// was moved later is where that folder is now, and one that was taken out of a folder
/// which was moved before comes from where that was.
fn joined(steps: &[(String, String)]) -> Vec<(String, String)> {
    let mut moved: Vec<(String, String)> = Vec::new();
    for (i, (from, to)) in steps.iter().enumerate() {
        let mut start = from.clone();
        for (from, to) in steps[..i].iter().rev() {
            if same_or_in(&start, to) {
                start = format!("{from}{}", &start[to.len()..]);
            }
        }
        for (_, now) in moved.iter_mut().filter(|(_, now)| same_or_in(now, from)) {
            *now = format!("{to}{}", &now[from.len()..]);
        }
        moved.push((start, to.clone()));
    }
    moved
}
