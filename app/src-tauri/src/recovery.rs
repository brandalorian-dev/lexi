//! Copies of text that is not on disk yet, for when Lexi or the computer crashes (M3_PLAN
//! 3.7). They are in Lexi's data folder: `recovery/<session>/<id>.json`, one folder for each
//! running Lexi. It holds a lock on `<session>.lock` beside it, which the system releases when
//! Lexi ends in any way, so a folder with copies and without a lock was left by a crash.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use lexi_project::file::{self, Expect, FileError};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::files::CommandError;
use crate::memory::{data_folder, now};

/// The unsaved text of one document (`Copy` in `recovery.ts`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Copy {
    /// The file it belongs to, if it has one.
    path: Option<PathBuf>,
    name: String,
    /// The project that was open.
    root: Option<PathBuf>,
    /// What was on disk when the text was opened or saved last. If another version of Lexi
    /// names the same contents otherwise, the user is asked which text to keep.
    version: Option<String>,
    text: String,
}

#[derive(Debug, Deserialize, Serialize)]
struct Record {
    /// In milliseconds since 1970.
    at: u64,
    copy: Copy,
}

#[derive(Debug, Serialize)]
pub struct FoundCopy {
    key: String,
    at: u64,
    #[serde(flatten)]
    copy: Copy,
}

/// The folder of a Lexi that runs, or of a crashed one that this one takes care of. No other
/// one touches it while the lock is held.
struct Session {
    folder: PathBuf,
    _lock: File,
}

impl Session {
    /// The process's number is in the name for the tests, which end the process.
    fn create(base: &Path) -> io::Result<Self> {
        create_private(base)?;
        let mut stamp = now();
        loop {
            let name = format!("{}-{stamp}", std::process::id());
            let options = OpenOptions::new().write(true).create_new(true).clone();
            match options.open(base.join(format!("{name}.lock"))) {
                Ok(lock) => {
                    // Locked before the folder is there, so nobody takes it for a crashed one.
                    lock.lock()?;
                    let folder = base.join(name);
                    fs::create_dir(&folder)?;
                    return Ok(Self {
                        folder,
                        _lock: lock,
                    });
                }
                Err(e) if e.kind() == ErrorKind::AlreadyExists => stamp += 1,
                Err(e) => return Err(e),
            }
        }
    }

    /// Takes over a folder that nobody holds.
    fn claim(folder: PathBuf) -> Option<Self> {
        let lock = hold(&lock_of(&folder)).ok()??;
        // The one who held it may have removed it just now.
        folder.is_dir().then_some(Self {
            folder,
            _lock: lock,
        })
    }

    fn files(&self) -> Vec<PathBuf> {
        let entries = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let is_copy = |path: &PathBuf| path.extension().is_some_and(|e| e == "json");
        let mut files: Vec<_> = entries.map(|e| e.path()).filter(is_copy).collect();
        files.sort();
        files
    }

    fn remove(self) {
        let _ = fs::remove_dir_all(&self.folder);
        let _ = fs::remove_file(lock_of(&self.folder));
    }
}

fn lock_of(folder: &Path) -> PathBuf {
    let mut name = folder.as_os_str().to_owned();
    name.push(".lock");
    name.into()
}

/// The lock on a file, which is made if needed, or `None` if another Lexi has it.
pub fn hold(path: &Path) -> io::Result<Option<File>> {
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(e)) => Err(e),
    }
}

/// Texts can be private, also from other users of the computer.
fn create_private(folder: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder)
}

pub struct Copies {
    base: PathBuf,
    /// This Lexi's own, once it has kept something.
    own: Option<Session>,
    /// Left by crashed ones, until the user has decided about all that is in them.
    left: Vec<Session>,
}

impl Copies {
    fn new(base: PathBuf) -> Self {
        Self {
            base,
            own: None,
            left: Vec::new(),
        }
    }

    /// Replaces the copy of the document `id`.
    fn keep(&mut self, id: u32, copy: Copy) -> Result<(), FileError> {
        let session = match self.own.take() {
            // Somebody may have emptied the data folder.
            Some(own) if own.folder.is_dir() => self.own.insert(own),
            _ => self.own.insert(Session::create(&self.base)?),
        };
        let record = Record { at: now(), copy };
        let text = serde_json::to_string(&record).map_err(io::Error::from)?;
        file::write(
            &session.folder.join(format!("{id}.json")),
            &text,
            &Expect::Any,
        )?;
        Ok(())
    }

    fn drop_copy(&self, id: u32) -> io::Result<()> {
        match &self.own {
            Some(own) => remove(&own.folder.join(format!("{id}.json"))),
            None => Ok(()),
        }
    }

    /// What crashed Lexis have left, the latest first. Another Lexi does not get to see it
    /// while this one runs.
    fn found(&mut self) -> Vec<FoundCopy> {
        for entry in fs::read_dir(&self.base).into_iter().flatten().flatten() {
            let folder = entry.path();
            let is_known = |s: &Session| s.folder == folder;
            if !folder.is_dir() || self.own.iter().chain(&self.left).any(is_known) {
                continue;
            }
            self.left.extend(Session::claim(folder));
        }
        let mut found = Vec::new();
        for session in std::mem::take(&mut self.left) {
            for path in session.files() {
                let Some(Record { at, copy }) = read(&path) else {
                    continue;
                };
                if is_saved(&copy) {
                    // The crash came right after saving.
                    let _ = remove(&path);
                } else {
                    let key = key_of(&path);
                    found.push(FoundCopy { key, at, copy });
                }
            }
            self.keep_if_needed(session);
        }
        found.sort_by_key(|f| std::cmp::Reverse(f.at));
        found
    }

    /// Removes a found copy for good.
    fn forget(&mut self, key: &str) -> io::Result<()> {
        let mut result = Ok(());
        for session in std::mem::take(&mut self.left) {
            if let Some(path) = session.files().iter().find(|p| key_of(p) == key) {
                result = remove(path);
            }
            self.keep_if_needed(session);
        }
        result
    }

    /// One without copies goes. What cannot be read stays: it may be a newer Lexi's.
    fn keep_if_needed(&mut self, session: Session) {
        if session.files().is_empty() {
            session.remove();
        } else {
            self.left.push(session);
        }
    }
}

fn key_of(path: &Path) -> String {
    let name = |p: Option<&Path>| {
        p.and_then(Path::file_name)
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    };
    format!("{}/{}", name(path.parent()), name(Some(path)))
}

fn read(path: &Path) -> Option<Record> {
    serde_json::from_str(&file::read(path).ok()?.0).ok()
}

fn is_saved(copy: &Copy) -> bool {
    let on_disk = copy.path.as_deref().and_then(|p| file::read(p).ok());
    on_disk.is_some_and(|(text, _)| text == copy.text)
}

fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// The copies, once the first command has said where they are.
#[derive(Default)]
pub struct Recovery(Mutex<Option<Copies>>);

impl Recovery {
    fn with<T>(
        &self,
        app: &AppHandle,
        run: impl FnOnce(&mut Copies) -> T,
    ) -> Result<T, CommandError> {
        let mut copies: MutexGuard<Option<Copies>> =
            self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if copies.is_none() {
            *copies = Some(Copies::new(data_folder(app)?.join("recovery")));
        }
        Ok(run(copies.as_mut().expect("it was made above")))
    }
}

#[tauri::command(async)]
pub fn keep_copy(
    app: AppHandle,
    recovery: State<'_, Recovery>,
    id: u32,
    copy: Copy,
) -> Result<(), CommandError> {
    Ok(recovery.with(&app, |c| c.keep(id, copy))??)
}

#[tauri::command(async)]
pub fn drop_copy(
    app: AppHandle,
    recovery: State<'_, Recovery>,
    id: u32,
) -> Result<(), CommandError> {
    Ok(recovery
        .with(&app, |c| c.drop_copy(id))?
        .map_err(FileError::from)?)
}

#[tauri::command(async)]
pub fn found_copies(
    app: AppHandle,
    recovery: State<'_, Recovery>,
) -> Result<Vec<FoundCopy>, CommandError> {
    recovery.with(&app, Copies::found)
}

#[tauri::command(async)]
pub fn forget_copy(
    app: AppHandle,
    recovery: State<'_, Recovery>,
    key: &str,
) -> Result<(), CommandError> {
    Ok(recovery
        .with(&app, |c| c.forget(key))?
        .map_err(FileError::from)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(name: &str) -> PathBuf {
        let base =
            std::env::temp_dir().join(format!("lexi-recovery-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        base
    }

    fn copy(path: Option<&Path>, text: &str) -> Copy {
        Copy {
            path: path.map(Path::to_owned),
            name: "a.md".into(),
            root: None,
            version: None,
            text: text.into(),
        }
    }

    fn texts(copies: &mut Copies) -> Vec<String> {
        copies.found().into_iter().map(|f| f.copy.text).collect()
    }

    #[test]
    fn a_crash_leaves_what_was_not_saved_for_one_other_lexi() {
        let base = base("crash");
        let mut first = Copies::new(base.clone());
        first.keep(1, copy(None, "one")).unwrap();
        first.keep(1, copy(None, "one more")).unwrap();
        first.keep(2, copy(None, "two")).unwrap();
        first.keep(3, copy(None, "saved")).unwrap();
        first.drop_copy(3).unwrap();
        first.drop_copy(4).unwrap();
        assert!(first.found().is_empty());

        // It still runs.
        let mut second = Copies::new(base.clone());
        assert!(second.found().is_empty());
        second.keep(1, copy(None, "second's own")).unwrap();

        // The system closes its files.
        drop(first);
        let mut found = texts(&mut second);
        found.sort();
        assert_eq!(found, ["one more", "two"]);
        assert!(Copies::new(base.clone()).found().is_empty());

        // Not decided before it ends: offered again, with its own.
        drop(second);
        let mut third = Copies::new(base.clone());
        let found = third.found();
        assert_eq!(found.len(), 3);
        for f in &found {
            third.forget(&f.key).unwrap();
        }
        assert!(third.found().is_empty());
        assert_eq!(fs::read_dir(&base).unwrap().count(), 0);
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn a_text_that_was_saved_right_before_the_crash_is_not_offered() {
        let base = base("saved");
        let file = base.join("a.md");
        fs::write(&file, "text").unwrap();
        let mut first = Copies::new(base.join("recovery"));
        first.keep(1, copy(Some(&file), "text")).unwrap();
        first
            .keep(2, copy(Some(&base.join("b.md")), "text"))
            .unwrap();
        drop(first);
        let mut second = Copies::new(base.join("recovery"));
        assert_eq!(second.found().len(), 1);
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn leaves_what_it_cannot_read() {
        let base = base("newer");
        let session = base.join("1-1");
        fs::create_dir_all(&session).unwrap();
        fs::write(session.join("1.json"), "{\"newer\":1}").unwrap();
        fs::create_dir_all(base.join("1-2")).unwrap();
        assert!(Copies::new(base.clone()).found().is_empty());
        assert!(session.join("1.json").exists());
        assert!(!base.join("1-2").exists());
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn goes_on_after_the_data_folder_was_emptied() {
        let base = base("emptied");
        let mut copies = Copies::new(base.clone());
        copies.keep(1, copy(None, "one")).unwrap();
        fs::remove_dir_all(&copies.own.as_ref().unwrap().folder).unwrap();
        copies.keep(1, copy(None, "two")).unwrap();
        drop(copies);
        assert_eq!(texts(&mut Copies::new(base.clone())), ["two"]);
        fs::remove_dir_all(&base).unwrap();
    }
}
