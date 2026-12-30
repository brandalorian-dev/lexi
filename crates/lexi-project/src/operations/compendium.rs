//! Giving the Compendium another name (ADR-0019): the folder and `lexi.yaml` together.

use std::fs;
use std::path::Path;

use super::{Done, OperationError, Result, Undo, before_change};
use crate::file;
use crate::names::same_name;
use crate::project::{Project, ProjectError, can_be_compendium, taken};

impl Project {
    /// Gives the Compendium another name. If its folder is missing or has no files in it, a
    /// folder that has the name already becomes the Compendium; that cannot be undone.
    ///
    /// The project itself goes on under the old name: open it again.
    ///
    /// # Errors
    /// [`OperationError::BadName`], [`OperationError::Exists`] if something else has the name,
    /// or why it could not be done. Nothing has changed then.
    pub fn rename_compendium(&self, name: &str) -> Result<Done> {
        let (name, old) = (name.trim(), self.compendium());
        if !can_be_compendium(name) {
            return Err(OperationError::BadName);
        }
        if name == old {
            return Ok(Done::default());
        }
        if !self.is_readable() {
            return Err(OperationError::Damaged);
        }
        let root = self.root();
        let there = self.compendium_folder();
        let only_case = there.as_ref().is_some_and(|there| same_name(there, name));
        if taken(root, name)? && !only_case {
            return self.adopt_compendium(name, there.as_deref());
        }
        let mut done = Done::default();
        if let Some(there) = there.filter(|there| there != name) {
            let before = self.announce_compendium(Some((there.clone(), name.to_owned())));
            self.announce([(there.clone(), name.to_owned())]);
            before_change();
            if let Err(e) = file::rename(&root.join(&there), &root.join(name)) {
                self.announce_compendium(before);
                return Err(e.into());
            }
            before_change();
            if let Err(e) = self.write_compendium(name) {
                if file::rename(&root.join(name), &root.join(&there)).is_ok() {
                    self.announce_compendium(before);
                }
                return Err(e);
            }
            let followed = self.follow(&there, name);
            self.note_records(followed, &mut done);
            done.moved.push((there, name.to_owned()));
        } else {
            before_change();
            self.write_compendium(name)?;
        }
        done.undo = Some(Undo::of_compendium(old));
        Ok(done)
    }

    /// The name of its folder on disk, unless it is missing or no folder has the name.
    fn compendium_folder(&self) -> Option<String> {
        let items = self.list("").items.into_iter();
        let mut items = items.filter(|i| i.fixed && !i.missing);
        let found = items.find(|i| same_name(&i.name, self.compendium()));
        found.map(|i| i.name)
    }

    fn adopt_compendium(&self, name: &str, there: Option<&str>) -> Result<Done> {
        let root = self.root();
        let is_folder = fs::symlink_metadata(root.join(name)).is_ok_and(|m| m.is_dir());
        let old = there.map(|there| root.join(there));
        if !is_folder || old.as_ref().is_some_and(|old| has_files(old)) {
            return Err(OperationError::Exists);
        }
        before_change();
        self.write_compendium(name)?;
        if let Some(old) = old {
            before_change();
            // An empty one that stays does no harm.
            let _ = remove_folders(&old);
        }
        Ok(Done::default())
    }

    fn write_compendium(&self, name: &str) -> Result<()> {
        self.set_compendium(name).map_err(|e| match e {
            ProjectError::File(e) => e.into(),
            _ => OperationError::Damaged,
        })?;
        // What was still to be written is no longer what the user wants.
        self.announce_compendium(None);
        Ok(())
    }

    /// Does the rest if Lexi was stopped after the folder had got its new name. Says whether
    /// it is done: `lexi.yaml` can be held by another program.
    pub(super) fn finish_compendium(&self, old: &str, name: &str) -> bool {
        let is_folder = |name: &str| self.root().join(name).is_dir();
        if !can_be_compendium(name) || !is_folder(name) || is_folder(old) {
            return true;
        }
        let _ = self.follow(old, name);
        if name == self.compendium() {
            return true;
        }
        before_change();
        self.write_compendium(name).is_ok()
    }
}

/// Whether there is anything but folders in a folder, or it cannot be told.
fn has_files(folder: &Path) -> bool {
    let Ok(entries) = fs::read_dir(folder) else {
        return true;
    };
    entries.into_iter().any(|entry| {
        let kind = entry.and_then(|e| Ok((e.file_type()?, e.path())));
        kind.map_or(true, |(kind, path)| !kind.is_dir() || has_files(&path))
    })
}

/// Takes away a folder that has only folders in it. One with a file stays, with the folders
/// that lead there.
fn remove_folders(folder: &Path) -> std::io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            remove_folders(&entry.path())?;
        }
    }
    fs::remove_dir(folder)
}
