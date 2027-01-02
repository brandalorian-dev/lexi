//! Creating, renaming, moving, archiving and deleting what is in a project
//! (M3_PLAN 3.2).
//!
//! No operation loses or replaces a file, also when it is stopped halfway: a name goes
//! into the order of a folder before the file gets there, and leaves it after the file
//! has gone. Names in an order that are not there are skipped when it is read
//! (ADR-0014), so at every point in between all files are shown.
//!
//! Paths are those of [`Item::path`](crate::project::Item::path): relative to the
//! project, with `/` between the names, and `""` for the project's own folder.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use lexi_core::markdown::{metadata_of, with_metadata, with_title};
use lexi_core::metadata::Name;
use lexi_core::yaml::{Record, Value};

use crate::details::{EntryType, Form};
use crate::file::{self, Expect, FileError, retry};
use crate::names::{compare, disk_name, same_name};
use crate::project::{
    ARCHIVE, FOLDER_FILE, Fixed, Folder, FolderProblem, PROJECT_FILE, PUBLICATIONS, Project,
    inside, order_and_title, read_folder, read_title, taken, text_stem, title_for,
};
use crate::recycle_bin;
use crate::settings::Settings;

mod compendium;
mod links;
mod metadata;
mod moments;
mod rework;
mod undo;

pub(crate) use links::Links;
pub use metadata::{AboutChange, LinkChange};
pub use moments::MomentChange;
pub use rework::{Action, EntryChange, GroupChange, LinksTo, NameChange, Reworded, Work};
pub use undo::Undo;

/// How often a `folder.yaml` that another program changes meanwhile is read again.
const TRIES: usize = 3;

/// Where an item goes in a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    First,
    /// Behind the item with this name on disk.
    After(String),
    Last,
}

#[derive(Debug)]
pub enum OperationError {
    /// The path leads out of the project, or to a file that is Lexi's own or hidden.
    NotInProject,
    /// One of the project's fixed folders.
    Fixed,
    /// The Compendium cannot have this name.
    BadName,
    /// The folder to put something in is a file or a link.
    NotAFolder,
    /// A folder cannot be put into itself.
    IntoItself,
    /// There is something with this name already.
    Exists,
    /// It is not known where the archived item came from, or that folder is gone.
    NoOrigin,
    /// The folder's `folder.yaml` cannot be understood, so Lexi does not write to it.
    Damaged,
    /// The header of the file cannot be read, or not be changed safely.
    Header,
    /// There is no moment with this name.
    NoMoment,
    /// The moment is used, and nothing was given to take its place.
    InUse,
    /// The system could not put it in the recycle bin.
    NoRecycleBin(String),
    File(FileError),
}

impl fmt::Display for OperationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotInProject => f.write_str("it is not in the project"),
            Self::Fixed => f.write_str("it is one of the project's fixed folders"),
            Self::BadName => f.write_str("this name cannot be used"),
            Self::NotAFolder => f.write_str("it is not a folder"),
            Self::IntoItself => f.write_str("a folder cannot be put into itself"),
            Self::Exists => f.write_str("there is a file or folder with this name already"),
            Self::NoOrigin => f.write_str("the folder it came from is not known or is gone"),
            Self::Damaged => f.write_str("the folder's folder.yaml cannot be understood"),
            Self::Header => f.write_str("the header at the top of the file cannot be changed"),
            Self::NoMoment => f.write_str("there is no moment with this name"),
            Self::InUse => f.write_str("the moment is in use"),
            Self::NoRecycleBin(e) => write!(f, "it could not be put in the recycle bin: {e}"),
            Self::File(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for OperationError {}

impl From<FileError> for OperationError {
    fn from(e: FileError) -> Self {
        match e {
            FileError::Exists => Self::Exists,
            e => Self::File(e),
        }
    }
}

impl From<io::Error> for OperationError {
    fn from(e: io::Error) -> Self {
        FileError::from(e).into()
    }
}

/// Something small that did not work while the operation itself did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    /// The order of this folder could not be written.
    Order(String),
    /// The full name of this item could not be written; it has its name on disk.
    Title(String),
    /// Where archived items came from could not be kept right. Restoring them may fail, or
    /// lead to another place.
    Records,
    /// Not all links in this file could follow.
    Links(String),
    /// This file or folder has kept the old name of a moment.
    Moments(String),
}

/// What an operation has done.
#[derive(Debug, Default)]
pub struct Done {
    /// The old and the new path of each item, in the order they were given.
    pub moved: Vec<(String, String)>,
    /// The item that failed. Those after it were left alone.
    pub failed: Option<(String, OperationError)>,
    pub notices: Vec<Notice>,
    /// How to undo it, if it has changed something that can be.
    pub undo: Option<Undo>,
    /// What links said, by [`lexi_core::link_name`], and what they say now. Only with
    /// [`Project::following`].
    pub links: Vec<(String, String)>,
    /// What has happened to the words of links and to headers besides, for open documents.
    pub work: Option<Work>,
    /// The files in which links have changed, with the versions they have now.
    pub written: Vec<(String, String)>,
    /// The files that say the same as before, although other files with such links changed.
    pub stayed: Vec<String>,
    /// The name that a moment had, and what it is called now or what has taken its place.
    pub moments: Option<(String, String)>,
    /// The only files in which it is that name now. The others can have had it before, for
    /// another moment. `None` if none had.
    pub moments_in: Option<Vec<String>>,
}

type Result<T, E = OperationError> = std::result::Result<T, E>;

impl Project {
    /// Makes an empty Markdown file in `folder` and returns its path. Without a `place`
    /// it comes last; where names decide the order, the place does not matter.
    ///
    /// # Errors
    /// [`OperationError::Exists`] if the name is taken, or why it could not be made.
    pub fn create_file(&self, folder: &str, name: &str, place: Option<&Place>) -> Result<Done> {
        self.create_named(folder, name, place, &[])
    }

    /// Makes a file like [`create_file`](Self::create_file). If it is a character, `parts` are
    /// its names, which the name of the file was taken apart to.
    ///
    /// # Errors
    /// As for [`create_file`](Self::create_file).
    pub fn create_named(
        &self,
        folder: &str,
        name: &str,
        place: Option<&Place>,
        parts: &[Name],
    ) -> Result<Done> {
        let name = text_stem(name).unwrap_or(name);
        let disk = format!("{}.md", disk_name(name));
        let title = full_name(name, &disk_name(name));
        let form = Form::of(&inside(folder, &disk), self.compendium());
        let mut text = String::new();
        if form.is_some_and(|f| f.entry_type() == EntryType::Character) && !parts.is_empty() {
            let mut metadata = metadata_of(&text).metadata;
            if !metadata.set_names(parts.iter().map(|part| (None, part.clone()))) {
                return Err(OperationError::Damaged);
            }
            text = with_metadata(&text, &metadata).map_err(|_| OperationError::Damaged)?;
        }
        let text = with_title(&text, title).map_err(|_| OperationError::Damaged)?;
        self.make(folder, &disk, place, true, |path| {
            file::write(path, &text, &Expect::New)?;
            Ok(())
        })
    }

    /// Makes a folder in `folder`, like [`create_file`](Self::create_file).
    ///
    /// # Errors
    /// As for a file.
    pub fn create_folder(&self, folder: &str, name: &str, place: Option<&Place>) -> Result<Done> {
        let disk = disk_name(name);
        let title = full_name(name, &disk).map(str::to_owned);
        let mut done = self.make(folder, &disk, place, false, |path| {
            Ok(fs::create_dir(path)?)
        })?;
        let path = done.moved[0].1.clone();
        if title.is_some() {
            self.put_title(&path, title.as_deref(), &disk, &mut done);
        }
        Ok(done)
    }

    fn make(
        &self,
        folder: &str,
        disk: &str,
        place: Option<&Place>,
        is_file: bool,
        make: impl FnOnce(&Path) -> Result<()>,
    ) -> Result<Done> {
        let parent = self.folder(folder)?;
        if self.is_taken(folder, disk)? {
            return Err(OperationError::Exists);
        }
        if is_file {
            // Links can name another file with this name.
            self.announce([(String::new(), inside(folder, disk))]);
        }
        let mut done = Done::default();
        if self.is_archive(folder) {
            // Of an item with this name that was deleted.
            let cleared = self.edit_archive(|list| list.retain(|r| !is_called(r, disk)));
            self.note_records(cleared, &mut done);
        }
        let place = self.place(folder, place).unwrap_or(Place::Last);
        let ordered = self.edit_order(folder, false, |list| put(list, &[disk], &place));
        done.note(ordered, Notice::Order(folder.to_owned()));
        before_change();
        make(&parent.join(disk))?;
        done.moved.push((String::new(), inside(folder, disk)));
        Ok(done)
    }

    /// Gives a file or folder another name. It keeps its place.
    ///
    /// # Errors
    /// [`OperationError::Exists`] if the name is taken, or why it could not be renamed.
    pub fn rename(&self, path: &str, name: &str) -> Result<Done> {
        self.undoable(&[path], &[split(path).0], || self.rename_as(path, name))
    }

    fn rename_as(&self, path: &str, name: &str) -> Result<Done> {
        let from = self.item(path)?;
        let (folder, old) = split(path);
        let is_folder = is_folder(&from);
        let ending = if is_folder { None } else { text_ending(old) };
        // What was typed may have the ending already.
        let name = match ending {
            Some(_) => text_stem(name).unwrap_or(name),
            None => name,
        };
        let stem = disk_name(name);
        let has_title = is_folder || ending.is_some();
        let new = if has_title {
            format!("{stem}{}", ending.unwrap_or(""))
        } else {
            other_name(name)
        };
        let was = &old[..old.len() - ending.map_or(0, str::len)];
        let title = full_name(name, &stem);
        let to_path = inside(folder, &new);
        let mut done = Done::default();
        if new != old {
            let parent = self.folder(folder)?;
            if !same_name(&new, old) && self.is_taken(folder, &new)? {
                return Err(OperationError::Exists);
            }
            self.announce([(path.to_owned(), to_path.clone())]);
            let ordered = self.edit_order(folder, false, |list| {
                list.retain(|n| *n != new);
                if let Some(at) = list.iter().position(|n| n == old) {
                    list.insert(at + 1, new.clone());
                }
            });
            done.note(ordered, Notice::Order(folder.to_owned()));
            before_change();
            file::rename(&from, &parent.join(&new))?;
            let followed = self.follow(path, &to_path);
            self.note_records(followed, &mut done);
            let ordered = self.leave_order(folder, &[old]);
            done.note(ordered, Notice::Order(folder.to_owned()));
        } else if has_title && title_for(self.title(path), was).as_deref() != title {
            let followed = self.follow(path, path);
            self.note_records(followed, &mut done);
        }
        if has_title {
            self.put_title(&to_path, title, was, &mut done);
        } else if new != name.trim() {
            done.notices.push(Notice::Title(to_path.clone()));
        }
        done.moved.push((path.to_owned(), to_path));
        Ok(done)
    }

    /// Moves items into `folder`, or to another place in it, one after the other. Where
    /// names decide the order, giving a `place` makes it the user's own. An item whose
    /// name is taken gets a number. An item in a folder that is also given goes with it.
    ///
    /// # Errors
    /// Nothing was moved. What fails later is in [`Done::failed`].
    pub fn move_items(&self, paths: &[&str], folder: &str, place: Option<&Place>) -> Result<Done> {
        let folders: Vec<&str> = std::iter::once(folder)
            .chain(paths.iter().map(|p| split(p).0))
            .collect();
        self.undoable(paths, &folders, || self.move_as(paths, folder, place, None))
    }

    /// Moves items. If there is only one, it can get another name on the way.
    fn move_as(
        &self,
        paths: &[&str],
        folder: &str,
        place: Option<&Place>,
        mut wanted: Option<Target>,
    ) -> Result<Done> {
        let paths = outermost(paths);
        for path in &paths {
            self.item(path)?;
            if same_or_in(folder, path) {
                return Err(OperationError::IntoItself);
            }
        }
        let parent = self.folder(folder)?;

        // The names there, before anything is changed.
        let mut names: Vec<Target> = Vec::new();
        for path in &paths {
            let (from, name) = split(path);
            let target = wanted.take().unwrap_or_else(|| Target::new(name));
            names.push(if from == folder {
                target
            } else {
                self.free_name(path, target, folder, &names)?
            });
        }
        let stays = |i: usize| split(paths[i]).0 == folder;

        self.announce((0..paths.len()).filter(|i| !stays(*i)).map(|i| {
            let to = inside(folder, &names[i].name);
            (paths[i].to_owned(), to)
        }));
        let mut done = Done::default();
        let into_archive = self.is_archive(folder);
        if into_archive {
            let records = (0..paths.len()).filter(|i| !stays(*i));
            let records: Vec<Record> = records
                .map(|i| self.origin(paths[i], &names[i].name))
                .collect();
            self.edit_archive(|list| {
                for record in &records {
                    list.retain(|r| !field(record, "name").is_some_and(|n| is_called(r, n)));
                    list.push(record.clone());
                }
            })?;
        }

        let on_disk: Vec<&str> = names.iter().map(|n| n.name.as_str()).collect();
        // Without a place, what is there already stays where it is.
        let placed: Vec<&str> = (0..paths.len())
            .filter(|i| place.is_some() || !stays(*i))
            .map(|i| on_disk[i])
            .collect();
        let to = self.place(folder, place).unwrap_or(Place::Last);
        let ordered = self.edit_order(folder, place.is_some(), |list| {
            put(list, &placed, &to);
        });
        if (0..paths.len()).all(stays) {
            ordered?;
        } else {
            done.note(ordered, Notice::Order(folder.to_owned()));
        }

        for (i, path) in paths.iter().enumerate() {
            let Target { name, title, lost } = &names[i];
            let to_path = inside(folder, name);
            if !stays(i) {
                before_change();
                let moved = self
                    .item(path)
                    .and_then(|from| Ok(file::rename(&from, &parent.join(name))?));
                if let Err(e) = moved {
                    done.failed = Some(((*path).to_owned(), e));
                    break;
                }
                let followed = self.follow(path, &to_path);
                self.note_records(followed, &mut done);
                if let Some(title) = title {
                    let old = split(path).1;
                    let was = parts(old, is_folder(&parent.join(name))).0;
                    self.put_title(&to_path, title.as_deref(), was, &mut done);
                }
                if *lost {
                    done.notices.push(Notice::Title(to_path.clone()));
                }
            }
            done.moved.push(((*path).to_owned(), to_path));
        }

        // Out of the orders they have left, or did not get to.
        let count = done.moved.len();
        let failed: Vec<&str> = (count..paths.len())
            .filter(|i| !stays(*i))
            .map(|i| on_disk[i])
            .collect();
        if !failed.is_empty() {
            let _ = self.leave_order(folder, &failed);
            if into_archive {
                let _ = self.leave_archive(&failed);
            }
        }
        let mut left: Vec<(&str, Vec<&str>)> = Vec::new();
        for i in (0..count).filter(|i| !stays(*i)) {
            let (from, name) = split(paths[i]);
            match left.iter_mut().find(|(f, _)| *f == from) {
                Some((_, names)) => names.push(name),
                None => left.push((from, vec![name])),
            }
        }
        for (from, names) in left {
            let ordered = self.leave_order(from, &names);
            done.note(ordered, Notice::Order(from.to_owned()));
            if self.is_archive(from) {
                let left = self.leave_archive(&names);
                self.note_records(left, &mut done);
            }
        }
        Ok(done)
    }

    /// Moves items to the Archive, which remembers where they came from.
    ///
    /// # Errors
    /// Nothing was moved. What fails later is in [`Done::failed`].
    pub fn archive(&self, paths: &[&str]) -> Result<Done> {
        let archive = self.archive_folder();
        let paths = outermost(paths);
        if paths.iter().any(|p| same_or_in(p, &archive)) {
            return Err(OperationError::Exists);
        }
        self.move_items(&paths, &archive, None)
    }

    /// Moves items that are directly in the Archive back to where they came from.
    pub fn restore(&self, paths: &[&str]) -> Done {
        let archive = self.archive_folder();
        let records = self.records().unwrap_or_default();
        let from = || records.iter().filter_map(|r| field(r, "from"));
        // A folder that comes back too is still in the Archive, and others may go into it.
        let mut within: Vec<String> = Vec::new();
        for record in &records {
            let (Some(name), Some(origin)) = (field(record, "name"), field(record, "from")) else {
                continue;
            };
            let path = inside(&archive, name);
            if !paths.contains(&path.as_str()) {
                continue;
            }
            let was = inside(origin, field(record, "was").unwrap_or(name));
            let into = from().filter(|f| same_or_in(f, &was));
            within.extend(into.map(|f| format!("{path}{}", &f[was.len()..])));
        }
        let folders: Vec<&str> = std::iter::once(archive.as_str())
            .chain(from())
            .chain(within.iter().map(String::as_str))
            .collect();
        let done = self.undoable(paths, &folders, || Ok(self.restore_each(paths)));
        done.unwrap_or_default()
    }

    fn restore_each(&self, paths: &[&str]) -> Done {
        let mut done = Done::default();
        for path in outermost(paths) {
            match self.restore_one(path) {
                Ok(one) => {
                    done.moved.extend(one.moved);
                    done.notices.extend(one.notices);
                    done.failed = one.failed;
                }
                Err(e) => done.failed = Some((path.to_owned(), e)),
            }
            if done.failed.is_some() {
                break;
            }
        }
        done
    }

    fn restore_one(&self, path: &str) -> Result<Done> {
        let (archive, name) = split(path);
        if !self.is_archive(archive) {
            return Err(OperationError::NoOrigin);
        }
        let records = self.records()?;
        let record_of = |name: &str| records.iter().find(|r| field(r, "name") == Some(name));
        let record = record_of(name).ok_or(OperationError::NoOrigin)?;
        let from = field(record, "from").ok_or(OperationError::NoOrigin)?;
        // The folder may have been moved into the item since.
        if same_or_in(from, path) {
            return Err(OperationError::NoOrigin);
        }
        self.folder(from).map_err(|_| OperationError::NoOrigin)?;

        let list = self.list(from);
        let there = |name: &str| list.items.iter().any(|i| i.name == name);
        let mut place = Place::First;
        let mut after = field(record, "after");
        // A neighbour that is archived too names its own. At most once through all.
        for _ in 0..=records.len() {
            let Some(name) = after else { break };
            if there(name) {
                place = Place::After(name.to_owned());
                break;
            }
            let neighbour = records.iter().find(|r| {
                field(r, "from") == Some(from) && field(r, "was").or(field(r, "name")) == Some(name)
            });
            let Some(neighbour) = neighbour else {
                place = Place::Last;
                break;
            };
            after = field(neighbour, "after");
        }
        let place = list.own_order.then_some(place);
        let was = field(record, "was").filter(|was| is_plain(was) && !is_own(from, was));
        let wanted = was.map(|was| self.without_number(path, was));
        self.move_as(&[path], from, place.as_ref(), wanted)
    }

    /// The name `was` for an item that has got a number, and its full name without it.
    fn without_number(&self, path: &str, was: &str) -> Target {
        let mut target = Target::new(was);
        let is_folder = is_folder(&self.root().join(path));
        let stem = parts(split(path).1, is_folder).0;
        let was = parts(was, is_folder).0;
        let title = self.title(path);
        // Too long for a number, so it was left as it is, and counts again.
        if title_for(title.clone(), was).is_some() {
            return target;
        }
        let shown = title_for(title, stem).unwrap_or_else(|| stem.to_owned());
        if let Some((full, number)) = shown.rsplit_once(' ')
            && number.bytes().all(|b| b.is_ascii_digit())
            && disk_name(full) == was
        {
            target.title = Some(full_name(full, was).map(str::to_owned));
        }
        target
    }

    /// Sends items to the system's recycle bin. They keep their place in the order, so
    /// one that is put back from there has it again.
    ///
    /// # Errors
    /// Nothing was deleted. What fails later is in [`Done::failed`].
    pub fn delete(&self, paths: &[&str]) -> Result<Done> {
        self.delete_with(paths, |path| {
            recycle_bin::put(path).map_err(OperationError::NoRecycleBin)
        })
    }

    fn delete_with(
        &self,
        paths: &[&str],
        mut to_bin: impl FnMut(&Path) -> Result<()>,
    ) -> Result<Done> {
        let paths = outermost(paths);
        for path in &paths {
            self.item(path)?;
        }
        let mut done = Done::default();
        for path in paths {
            before_change();
            if let Err(e) = self.item(path).and_then(|p| to_bin(&p)) {
                done.failed = Some((path.to_owned(), e));
                break;
            }
            done.moved.push((path.to_owned(), String::new()));
        }
        Ok(done)
    }

    /// Lets the names decide the order of a folder again. In Publications, where the
    /// user always decides, the items are put in the order of their names.
    ///
    /// # Errors
    /// Why `folder.yaml` could not be written.
    pub fn sort_by_name(&self, folder: &str) -> Result<Done> {
        self.undoable(&[], &[folder], || {
            self.sort(folder)?;
            Ok(Done::default())
        })
    }

    fn sort(&self, folder: &str) -> Result<()> {
        self.folder(folder)?;
        if self.in_publications(folder) {
            return self.edit_order(folder, true, |list| {
                let items = self.list(folder).items;
                let shown = |name: &String| items.iter().find(|i| i.name == *name);
                list.retain(|name| shown(name).is_some());
                list.sort_by(|a, b| match (shown(a), shown(b)) {
                    (Some(a), Some(b)) => (a.folder().is_none())
                        .cmp(&b.folder().is_none())
                        .then_with(|| compare(a.shown_name(), b.shown_name())),
                    _ => a.cmp(b),
                });
            });
        }
        self.edit_folder_file(folder, |settings| {
            settings
                .set("order", None)
                .map_err(|_| OperationError::Damaged)
        })
    }

    // Paths

    /// The place on disk of a path, whose folders must all be real folders.
    fn on_disk(&self, path: &str) -> Result<PathBuf> {
        let mut disk = self.root().to_owned();
        if path.is_empty() {
            return Ok(disk);
        }
        let names: Vec<&str> = path.split('/').collect();
        for (i, name) in names.iter().enumerate() {
            if !is_plain(name) {
                return Err(OperationError::NotInProject);
            }
            // A link could lead anywhere.
            if i > 0 && fs::symlink_metadata(&disk).is_ok_and(|m| !m.is_dir()) {
                return Err(OperationError::NotInProject);
            }
            disk.push(name);
        }
        Ok(disk)
    }

    /// An item that may be renamed, moved or deleted.
    fn item(&self, path: &str) -> Result<PathBuf> {
        let disk = self.on_disk(path)?;
        if path.is_empty() || self.fixed_in(path).is_some() {
            return Err(OperationError::Fixed);
        }
        let meta = fs::symlink_metadata(&disk)?;
        let (folder, name) = split(path);
        if is_own(folder, name) && !meta.is_dir() {
            return Err(OperationError::NotInProject);
        }
        Ok(disk)
    }

    /// A folder to put something in. A fixed one is made if it is missing.
    fn folder(&self, path: &str) -> Result<PathBuf> {
        let disk = self.on_disk(path)?;
        match fs::symlink_metadata(&disk) {
            Ok(meta) if meta.is_dir() => Ok(disk),
            Ok(_) => Err(OperationError::NotAFolder),
            Err(e) if e.kind() == io::ErrorKind::NotFound && self.fixed_in(path).is_some() => {
                self.folder(split(path).0)?;
                before_change();
                fs::create_dir(&disk)?;
                Ok(disk)
            }
            Err(e) => Err(e.into()),
        }
    }

    /// The fixed folders in the fixed folder at `path`; `None` for any other path. It
    /// goes by what is on disk, as the tree does: a file can have taken the name of a
    /// fixed folder, or a second folder can differ from it only in case.
    fn fixed_in(&self, path: &str) -> Option<Vec<Fixed<'_>>> {
        let mut fixed = self.fixed().to_vec();
        if path.is_empty() {
            return Some(fixed);
        }
        let mut disk = self.root().to_owned();
        for name in path.split('/') {
            let Fixed(usual, within) = *fixed.iter().find(|f| same_name(f.0, name))?;
            let mut there: Vec<String> = fs::read_dir(&disk)
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| same_name(n, name))
                .collect();
            there.sort();
            let chosen = there.iter().find(|n| *n == usual).or(there.first());
            if let Some(chosen) = chosen {
                let is_other = chosen != name && there.iter().any(|n| n == name);
                if is_other || !disk.join(chosen).is_dir() {
                    return None;
                }
            }
            disk.push(chosen.map_or(name, String::as_str));
            fixed = within.to_vec();
        }
        Some(fixed)
    }

    /// Whether the user always decides the order at `path`.
    fn in_publications(&self, path: &str) -> bool {
        let first = path.split('/').next().unwrap_or(path);
        same_name(first, PUBLICATIONS) && self.fixed_in(first).is_some()
    }

    fn is_archive(&self, path: &str) -> bool {
        same_name(path, ARCHIVE) && self.fixed_in(path).is_some()
    }

    fn archive_folder(&self) -> String {
        let root = self.list("");
        let archive = root
            .items
            .iter()
            .find(|i| i.fixed && same_name(&i.name, ARCHIVE));
        archive.map_or(ARCHIVE, |i| i.name.as_str()).to_owned()
    }

    /// The contents of one folder, without those of the folders in it.
    fn list(&self, path: &str) -> Folder {
        let fixed = self.fixed_in(path).unwrap_or_default();
        let disk = self.root().join(path);
        read_folder(&disk, path, &fixed, self.in_publications(path), false).0
    }

    /// The fixed folders are in front, so behind one of them is first.
    fn place(&self, folder: &str, place: Option<&Place>) -> Option<Place> {
        match place? {
            Place::After(name)
                if self
                    .list(folder)
                    .items
                    .iter()
                    .any(|i| i.fixed && i.name == *name) =>
            {
                Some(Place::First)
            }
            place => Some(place.clone()),
        }
    }

    // Names

    /// Whether a name is taken in a folder, also by a fixed folder that is missing.
    fn is_taken(&self, folder: &str, name: &str) -> Result<bool> {
        let fixed = self.fixed_in(folder).unwrap_or_default();
        Ok(fixed.iter().any(|f| same_name(f.0, name)) || taken(&self.root().join(folder), name)?)
    }

    /// The name an item gets in `folder`: the one it wants, or that with a number if it
    /// is taken there or in `also`.
    fn free_name(
        &self,
        path: &str,
        wanted: Target,
        folder: &str,
        also: &[Target],
    ) -> Result<Target> {
        let is_free = |name: &str| -> Result<bool> {
            Ok(!self.is_taken(folder, name)? && !also.iter().any(|t| same_name(&t.name, name)))
        };
        if is_free(&wanted.name)? {
            return Ok(wanted);
        }
        let (stem, ending) = parts(&wanted.name, is_folder(&self.on_disk(path)?));
        let title = match wanted.title {
            Some(title) => title,
            None => title_for(self.title(path), stem),
        };
        // Room for the number: names can be 255 bytes long.
        let mut end = stem.len().min(240 - ending.len());
        while !stem.is_char_boundary(end) {
            end -= 1;
        }
        let short = stem[..end].trim_end();
        let mut n = 2u32;
        loop {
            let number = format!(" {n}");
            // The full name decides: "Wait..." is "Wait", but then "Wait... 2".
            let full = title.as_ref().map(|t| format!("{t}{number}"));
            let full = full.map(|t| (disk_name(&t), t));
            let target = match full.filter(|(disk, _)| disk.ends_with(&number)) {
                Some((disk, full)) => Target {
                    title: Some((full != disk).then_some(full)),
                    name: format!("{disk}{ending}"),
                    lost: false,
                },
                // The full name is too long to get a number.
                None => Target {
                    name: format!("{short}{number}{ending}"),
                    title: None,
                    lost: title.is_some() || short.len() < stem.len(),
                },
            };
            if is_free(&target.name)? {
                return Ok(target);
            }
            n += 1;
        }
    }

    /// The `title` that is written for an item, whether it counts or not.
    fn title(&self, path: &str) -> Option<String> {
        let disk = self.root().join(path);
        if !is_folder(&disk) {
            return text_stem(split(path).1).and_then(|_| read_title(&disk));
        }
        let settings = Settings::read(&folder_file(&disk)).ok()?;
        match settings.get("title") {
            Ok(Some(Value::Text(title))) => Some(title),
            _ => None,
        }
    }

    /// Writes the full name of an item, or takes away the one it had as `was` or would
    /// have now. Any other title is another program's own and stays, unless the item
    /// needs one.
    fn put_title(&self, path: &str, title: Option<&str>, was: &str, done: &mut Done) {
        let (_, name) = split(path);
        let disk = self.root().join(path);
        let is_folder = is_folder(&disk);
        let stem = if is_folder {
            name
        } else {
            text_stem(name).unwrap_or(name)
        };
        let old = self.title(path);
        let counts = |stem| title_for(old.clone(), stem).is_some();
        if disk.is_symlink() {
            // The title is in the file it leads to, which is not this item's.
            if title.is_some() && old.as_deref() != title {
                done.notices.push(Notice::Title(path.to_owned()));
            }
            return;
        }
        if old.as_deref() == title || (title.is_none() && !counts(was) && !counts(stem)) {
            return;
        }
        let written = self.write_title(path, title);
        done.note(written, Notice::Title(path.to_owned()));
    }

    fn write_title(&self, path: &str, title: Option<&str>) -> Result<()> {
        let disk = self.root().join(path);
        if is_folder(&disk) {
            return self.edit_folder_file(path, |settings| {
                let value = title.map(|t| Value::Text(t.to_owned()));
                let set = settings.set("title", value.as_ref());
                set.map_err(|_| OperationError::Damaged)
            });
        }
        let (text, version) = file::read(&disk)?;
        let text = with_title(&text, title).map_err(|_| OperationError::Damaged)?;
        before_change();
        file::write(&disk, &text, &Expect::Same(version))?;
        Ok(())
    }

    // `folder.yaml`

    /// Reads a folder's `folder.yaml`, changes it and writes it if that made a
    /// difference. If another program changes it meanwhile, it is done again. One that Lexi
    /// does not understand is not written to, whatever the change is (ADR-0014).
    fn edit_folder_file(
        &self,
        folder: &str,
        change: impl Fn(&mut Settings) -> Result<()>,
    ) -> Result<()> {
        let path = folder_file(&self.root().join(folder));
        let mut tries = TRIES;
        loop {
            let mut settings = Settings::read(&path)?;
            let before = settings.clone();
            change(&mut settings)?;
            if settings == before {
                return Ok(());
            }
            order_and_title(&before).map_err(|_| OperationError::Damaged)?;
            before_change();
            // Nothing in it any more: only Lexi's entries were.
            let written = if settings.is_blank() {
                match Settings::read(&path) {
                    Ok(now) if now == before => {
                        retry(|| fs::remove_file(&path)).map_err(FileError::from)
                    }
                    Ok(_) => Err(FileError::Changed),
                    Err(e) => Err(e),
                }
            } else {
                settings.write(&path)
            };
            match written {
                Err(FileError::Changed | FileError::Missing | FileError::Exists) if tries > 1 => {
                    tries -= 1;
                }
                result => return Ok(result?),
            }
        }
    }

    /// Changes the order of a folder. It starts as the folder is shown, with the names
    /// that are not there kept in their places. Where names decide the order, nothing is
    /// done unless `own` makes it the user's.
    fn edit_order(&self, folder: &str, own: bool, change: impl Fn(&mut Vec<String>)) -> Result<()> {
        self.edit_folder_file(folder, |settings| {
            let shown = self.list(folder);
            if shown.problems.contains(&FolderProblem::Order) {
                return Err(OperationError::Damaged);
            }
            if !shown.own_order && !own {
                return Ok(());
            }
            let written = order(settings)?;
            let mut list = all_names(&shown, &written);
            change(&mut list);
            if list == written && (!list.is_empty() || shown.own_order) {
                return Ok(());
            }
            let set = settings.set("order", Some(&Value::List(list)));
            set.map_err(|_| OperationError::Damaged)
        })
    }

    /// Takes names out of the order of a folder, if they are in it.
    fn leave_order(&self, folder: &str, names: &[&str]) -> Result<()> {
        self.edit_folder_file(folder, |settings| {
            let mut list = order(settings)?;
            let count = list.len();
            list.retain(|n| !names.contains(&n.as_str()));
            if list.len() == count {
                return Ok(());
            }
            let set = settings.set("order", Some(&Value::List(list)));
            set.map_err(|_| OperationError::Damaged)
        })
    }

    // Where archived items came from

    /// The record for an item that goes into the Archive under `name`.
    fn origin(&self, path: &str, name: &str) -> Record {
        let (from, old) = split(path);
        let list = self.list(from);
        let mut record = vec![
            ("name".to_owned(), name.to_owned()),
            ("from".to_owned(), from.to_owned()),
        ];
        let mut add = |key: &str, value: &str| record.push((key.to_owned(), value.to_owned()));
        if old != name {
            add("was", old);
        }
        if list.own_order {
            let items = list.items.iter().filter(|i| !i.fixed);
            let before = items.take_while(|i| i.name != old).last();
            if let Some(before) = before {
                add("after", &before.name);
            }
        }
        record
    }

    fn records(&self) -> Result<Vec<Record>> {
        records(&Settings::read(&folder_file(
            &self.root().join(self.archive_folder()),
        ))?)
    }

    fn edit_archive(&self, change: impl Fn(&mut Vec<Record>)) -> Result<()> {
        self.edit_folder_file(&self.archive_folder(), |settings| {
            let old = records(settings)?;
            let mut new = old.clone();
            change(&mut new);
            if new == old {
                return Ok(());
            }
            let value = (!new.is_empty()).then_some(Value::Records(new));
            let set = settings.set("archived", value.as_ref());
            set.map_err(|_| OperationError::Damaged)
        })
    }

    fn leave_archive(&self, names: &[&str]) -> Result<()> {
        self.edit_archive(|list| {
            list.retain(|r| !field(r, "name").is_some_and(|n| names.contains(&n)));
        })
    }

    /// Notes that the records of the Archive could not be changed. If they cannot even be
    /// read, nothing can be restored anyway, and the change may not have been needed.
    fn note_records(&self, changed: Result<()>, done: &mut Done) {
        if changed.is_err() && !matches!(self.records(), Err(OperationError::Damaged)) {
            done.note(changed, Notice::Records);
        }
    }

    /// Keeps the records of the Archive right after an item was renamed or moved. If it
    /// fails, restoring what came from there only needs a place chosen by hand.
    fn follow(&self, old: &str, new: &str) -> Result<()> {
        let archive = self.archive_folder();
        if fs::symlink_metadata(self.root().join(&archive)).is_err() {
            return Ok(());
        }
        let ((old_folder, old_name), (new_folder, new_name)) = (split(old), split(new));
        let was_archived = old_folder == archive;
        let renamed_here = old_folder == new_folder;
        self.edit_archive(|list| {
            let is_item = |r: &Record| was_archived && field(r, "name") == Some(old_name);
            let item = list.iter().find(|r| is_item(r)).cloned();
            if was_archived && renamed_here {
                // Of an item with this name that was deleted.
                list.retain(|r| is_item(r) || !is_called(r, new_name));
                // The user chose this name, so the item keeps it when it is restored.
                for record in list.iter_mut().filter(|r| is_item(r)) {
                    set_field(record, "name", new_name);
                    record.retain(|(key, _)| key != "was");
                }
            }
            // Those that were behind it find it under its new name.
            let from = item.as_ref().and_then(|r| field(r, "from"));
            if let Some(item) = &item
                && (renamed_here || from == Some(new_folder))
            {
                let origin = field(item, "was").or(field(item, "name"));
                for record in list.iter_mut() {
                    if field(record, "from") == from && field(record, "after") == origin {
                        set_field(record, "after", new_name);
                    }
                }
            }
            for record in list {
                let from = field(record, "from").unwrap_or_default().to_owned();
                if same_or_in(&from, old) {
                    set_field(record, "from", &format!("{new}{}", &from[old.len()..]));
                } else if renamed_here
                    && from == old_folder
                    && field(record, "after") == Some(old_name)
                {
                    set_field(record, "after", new_name);
                }
            }
        })
    }
}

/// The name an item gets where it goes.
struct Target {
    name: String,
    /// The full name to write, or that it has none any more. `None` leaves it alone.
    title: Option<Option<String>>,
    /// Whether part of its name could not be kept.
    lost: bool,
}

impl Target {
    fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            title: None,
            lost: false,
        }
    }
}

impl Done {
    fn note(&mut self, result: Result<()>, notice: Notice) {
        if result.is_err() && !self.notices.contains(&notice) {
            self.notices.push(notice);
        }
    }
}

/// The folder and the name of a path.
fn split(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}

/// Whether `path` is `folder` or something in it.
pub(crate) fn same_or_in(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Each path once, without those in a folder that is also given.
fn outermost<'a>(paths: &[&'a str]) -> Vec<&'a str> {
    let mut out: Vec<&str> = Vec::new();
    for path in paths {
        let inner = paths.iter().any(|p| p != path && same_or_in(path, p));
        if !inner && !out.contains(path) {
            out.push(path);
        }
    }
    out
}

/// Whether this can be the name of an item: no path, and not hidden.
fn is_plain(name: &str) -> bool {
    let mut parts = Path::new(name).components();
    let is_name = matches!(
        (parts.next(), parts.next()),
        (Some(std::path::Component::Normal(part)), None) if part == name
    );
    is_name && !name.starts_with('.')
}

/// Whether a file with this name in `folder` is Lexi's own.
fn is_own(folder: &str, name: &str) -> bool {
    same_name(name, FOLDER_FILE) || (folder.is_empty() && same_name(name, PROJECT_FILE))
}

/// A name without its ending, and the ending with its dot. A folder has none.
fn parts(name: &str, is_folder: bool) -> (&str, &str) {
    if is_folder {
        return (name, "");
    }
    if let Some(stem) = text_stem(name) {
        return name.split_at(stem.len());
    }
    match name.rfind('.') {
        Some(dot) if dot > 0 && is_ending(&name[dot + 1..]) => name.split_at(dot),
        _ => (name, ""),
    }
}

fn is_ending(text: &str) -> bool {
    (1..=16).contains(&text.len()) && text.chars().all(char::is_alphanumeric)
}

/// The name on disk of a file that is not Markdown. A long one keeps its ending.
fn other_name(name: &str) -> String {
    let name = name.trim();
    let disk = disk_name(name);
    let (stem, ending) = parts(name, false);
    if disk.ends_with(ending) {
        disk
    } else {
        format!("{}{ending}", disk_name(stem))
    }
}

/// Whether a record is about an item with this name in the Archive.
fn is_called(record: &Record, name: &str) -> bool {
    field(record, "name").is_some_and(|n| same_name(n, name))
}

/// Whether there is a real folder, not a link to one.
fn is_folder(disk: &Path) -> bool {
    fs::symlink_metadata(disk).is_ok_and(|m| m.is_dir())
}

/// The ending of a Markdown file, with its dot.
fn text_ending(name: &str) -> Option<&str> {
    text_stem(name).map(|stem| &name[stem.len()..])
}

/// The title that `name` needs if it is `disk` on disk.
fn full_name<'a>(name: &'a str, disk: &str) -> Option<&'a str> {
    (name != disk && !name.trim().is_empty()).then_some(name)
}

/// A folder's `folder.yaml`, which may be spelled in other upper or lower case.
fn folder_file(folder: &Path) -> PathBuf {
    let usual = folder.join(FOLDER_FILE);
    if usual.exists() {
        return usual;
    }
    let mut names: Vec<_> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| same_name(&e.file_name().to_string_lossy(), FOLDER_FILE))
        .map(|e| e.path())
        .filter(|p| !p.is_dir())
        .collect();
    names.sort();
    names.into_iter().next().unwrap_or(usual)
}

fn order(settings: &Settings) -> Result<Vec<String>> {
    match settings.get("order") {
        Ok(None) => Ok(Vec::new()),
        Ok(Some(Value::List(names))) => Ok(names),
        _ => Err(OperationError::Damaged),
    }
}

fn records(settings: &Settings) -> Result<Vec<Record>> {
    match settings.get("archived") {
        Ok(None) => Ok(Vec::new()),
        Ok(Some(Value::List(names))) if names.is_empty() => Ok(Vec::new()),
        Ok(Some(Value::Records(records))) => Ok(records),
        _ => Err(OperationError::Damaged),
    }
}

fn field<'a>(record: &'a Record, key: &str) -> Option<&'a str> {
    record
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, value)| value.as_str())
}

fn set_field(record: &mut Record, key: &str, value: &str) {
    if let Some((_, old)) = record.iter_mut().find(|(k, _)| k == key) {
        value.clone_into(old);
    }
}

/// The names in the order of a folder as it is shown, with those in `written` that are
/// not there kept in their places.
fn all_names(shown: &Folder, written: &[String]) -> Vec<String> {
    let names: Vec<&str> = shown
        .items
        .iter()
        .filter(|i| !i.fixed)
        .map(|i| i.name.as_str())
        .collect();
    let mut list: Vec<String> = Vec::new();
    for name in written {
        let exact = names.iter().find(|n| *n == name);
        // A file that is listed itself is not the one meant here.
        let is_other = |n: &&&str| same_name(n, name) && !written.iter().any(|w| w == **n);
        let there = exact.or_else(|| names.iter().find(is_other));
        let name = there.map_or(name.as_str(), |n| *n);
        if !list.iter().any(|n| n == name) {
            list.push(name.to_owned());
        }
    }
    for name in names {
        if !list.iter().any(|n| n == name) {
            list.push(name.to_owned());
        }
    }
    list
}

/// Puts `names` together at a place in the list, out of any they had.
fn put(list: &mut Vec<String>, names: &[&str], place: &Place) {
    let is_one = |name: &String| names.contains(&name.as_str());
    let at = match place {
        Place::First => 0,
        Place::Last => list.len(),
        Place::After(anchor) => list
            .iter()
            .position(|n| n == anchor)
            .map_or(list.len(), |i| i + 1),
    };
    // Those of `names` in front go away.
    let at = at - list[..at].iter().filter(|n| is_one(n)).count();
    list.retain(|n| !is_one(n));
    list.splice(at..at, names.iter().map(|n| (*n).to_owned()));
}

/// Called before each change to the disk, so that tests can stop there.
#[cfg(not(test))]
fn before_change() {}

#[cfg(test)]
use tests::before_change;

#[cfg(test)]
mod links_tests;
#[cfg(test)]
mod metadata_tests;
#[cfg(test)]
mod moments_tests;
#[cfg(test)]
mod rework_tests;
#[cfg(test)]
mod tests;
