//! What Lexi remembers about projects on this computer: when each was opened last, and
//! how the user left it. One small JSON file per project in Lexi's data folder, so that two
//! running Lexis do not overwrite each other's.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use lexi_project::file::{self, Expect, FileError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::files::CommandError;
use crate::recovery;

/// Lexi's data folder, or the one that `LEXI_DATA` names (for the tests).
pub fn data_folder(app: &AppHandle) -> Result<PathBuf, CommandError> {
    match std::env::var_os("LEXI_DATA").filter(|f| !f.is_empty()) {
        Some(folder) => Ok(folder.into()),
        None => (app.path().app_local_data_dir()).map_err(|e| CommandError::new("other", &e)),
    }
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Record {
    /// The project's folder, as the user opened it.
    pub root: PathBuf,
    pub name: String,
    /// When it was opened last, in milliseconds since 1970.
    pub opened: u64,
    /// The interface's own data: open tabs and folders (`session.ts`).
    #[serde(default)]
    pub session: Value,
}

/// An open project, which no other Lexi can open while this exists. The file stays: if it
/// were removed, one could lock the old file and another a new one.
pub struct Lock {
    /// The project's folder, as the user opened it.
    pub root: PathBuf,
    path: PathBuf,
    file: Arc<File>,
}

pub struct Memory {
    folder: PathBuf,
}

impl Memory {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// All projects, the one opened last first. Files that cannot be read are left out.
    pub fn recent(&self) -> Vec<Record> {
        self.files().into_iter().map(|(_, record)| record).collect()
    }

    fn files(&self) -> Vec<(PathBuf, Record)> {
        let Ok(entries) = fs::read_dir(&self.folder) else {
            return Vec::new();
        };
        let is_record = |path: &PathBuf| path.extension().is_some_and(|e| e == "json");
        let mut files: Vec<(PathBuf, Record)> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(is_record)
            .filter_map(|path| read(&path).map(|record| (path, record)))
            .collect();
        files.sort_by_key(|(_, record)| std::cmp::Reverse(record.opened));
        files
    }

    /// The record of a project under the path it was opened by. Not by `path`, which looks
    /// at the disk: for a project that is gone, or on a drive that is away, it is another.
    fn find(&self, root: &Path) -> Option<(PathBuf, Record)> {
        self.files().into_iter().find(|(_, r)| r.root == root)
    }

    /// Notes that a project was opened, and returns how it was left the last time, also if
    /// the note could not be written.
    pub fn opened(&self, root: &Path, name: &str) -> (Value, Result<(), FileError>) {
        let path = self.path(root);
        let old = read(&path);
        // Later than all others, also after the clock was set back.
        let last = self.recent().first().map_or(0, |r| r.opened);
        let session = old.map_or(Value::Null, |r| r.session);
        let record = Record {
            root: root.to_owned(),
            name: name.to_owned(),
            opened: now().max(last + 1),
            session: session.clone(),
        };
        (session, self.write(&path, &record))
    }

    /// Keeps how a project was left. One that was forgotten meanwhile stays so.
    pub fn leave(&self, root: &Path, session: Value) -> Result<(), FileError> {
        match self.find(root) {
            Some((path, record)) => self.write(&path, &Record { session, ..record }),
            None => Ok(()),
        }
    }

    pub fn forget(&self, root: &Path) -> Result<(), FileError> {
        match self.find(root) {
            Some((path, _)) => Ok(fs::remove_file(path)?),
            None => Ok(()),
        }
    }

    fn write(&self, path: &Path, record: &Record) -> Result<(), FileError> {
        fs::create_dir_all(&self.folder)?;
        let text = serde_json::to_string(record).map_err(std::io::Error::from)?;
        file::write(path, &text, &Expect::Any)?;
        Ok(())
    }

    /// Notes in `locks` that this Lexi has the project open. False if another one has.
    pub fn lock(&self, root: &Path, locks: &mut Vec<Lock>) -> std::io::Result<bool> {
        let path = self.path(root).with_extension("lock");
        let file = match locks.iter().find(|l| l.path == path) {
            Some(own) if own.root == root => return Ok(true),
            // By another path that leads there.
            Some(own) => Arc::clone(&own.file),
            None => {
                fs::create_dir_all(&self.folder)?;
                match recovery::hold(&path)? {
                    Some(file) => Arc::new(file),
                    None => return Ok(false),
                }
            }
        };
        let root = root.to_owned();
        locks.push(Lock { root, path, file });
        Ok(true)
    }

    /// The same for every path that leads to the project.
    fn path(&self, root: &Path) -> PathBuf {
        let id = file::identity(root);
        self.folder.join(format!(
            "{:016x}.json",
            hash(id.as_os_str().as_encoded_bytes())
        ))
    }
}

fn read(path: &Path) -> Option<Record> {
    serde_json::from_str(&file::read(path).ok()?.0).ok()
}

/// FNV-1a: the standard library's hash may change between versions of Rust.
fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

pub fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn remembers_projects_and_how_they_were_left() {
        let base = std::env::temp_dir().join(format!("lexi-memory-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let memory = Memory::new(base.join("data"));
        assert!(memory.recent().is_empty());
        let opened = |root: &Path, name: &str| {
            let (session, written) = memory.opened(root, name);
            written.unwrap();
            session
        };
        let (a, b) = (base.join("a"), base.join("b"));
        fs::create_dir_all(&a).unwrap();
        assert_eq!(opened(&a, "A"), Value::Null);
        opened(&b, "B");
        memory.leave(&a, json!({ "tabs": [1] })).unwrap();
        fs::write(base.join("data").join("broken.json"), "{").unwrap();
        let names = || {
            memory
                .recent()
                .into_iter()
                .map(|r| r.name)
                .collect::<Vec<_>>()
        };
        assert_eq!(names(), ["B", "A"]);
        // By another path, and under a new name.
        let around = b.join("..").join("a");
        fs::create_dir_all(&b).unwrap();
        assert_eq!(opened(&around, "A2"), json!({ "tabs": [1] }));
        assert_eq!(names(), ["A2", "B"]);
        memory.forget(&around).unwrap();
        memory.forget(&around).unwrap();
        memory.leave(&around, json!(1)).unwrap();
        assert_eq!(names(), ["B"]);
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn a_project_is_open_in_one_lexi_only() {
        let base = std::env::temp_dir().join(format!("lexi-memory-lock-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (a, b) = (base.join("a"), base.join("b"));
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        let memory = Memory::new(base.join("data"));
        let (mut first, mut second) = (Vec::new(), Vec::new());
        assert!(memory.lock(&a, &mut first).unwrap());
        assert!(memory.lock(&a, &mut first).unwrap());
        assert_eq!(first.len(), 1);
        // Not by another path either.
        let around = b.join("..").join("a");
        assert!(!memory.lock(&around, &mut second).unwrap());
        assert!(memory.lock(&b, &mut second).unwrap());
        // The one that has it can open it that way, and leave the other path.
        assert!(memory.lock(&around, &mut first).unwrap());
        first.retain(|l| l.root != a);
        assert!(!memory.lock(&a, &mut second).unwrap());
        first.clear();
        assert!(memory.lock(&a, &mut second).unwrap());
        fs::remove_dir_all(&base).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_project_that_is_gone_can_be_forgotten() {
        let base = std::env::temp_dir().join(format!("lexi-memory-gone-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("drive").join("saga")).unwrap();
        // The path that leads there is not the real one, as a drive's letter on Windows.
        std::os::unix::fs::symlink(base.join("drive"), base.join("link")).unwrap();
        let root = base.join("link").join("saga");
        let memory = Memory::new(base.join("data"));
        memory.opened(&root, "Saga").1.unwrap();
        fs::remove_dir_all(base.join("drive")).unwrap();
        memory.leave(&root, json!(1)).unwrap();
        assert_eq!(memory.recent()[0].session, json!(1));
        memory.forget(&root).unwrap();
        assert!(memory.recent().is_empty());
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn a_record_that_cannot_be_written_still_gives_the_session() {
        let base = std::env::temp_dir().join(format!("lexi-memory-ro-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let memory = Memory::new(base.join("data"));
        memory.opened(&base, "A").1.unwrap();
        memory.leave(&base, json!([1])).unwrap();
        let file = memory.path(&base);
        let set = |readonly: bool| {
            let mut permissions = fs::metadata(&file).unwrap().permissions();
            permissions.set_readonly(readonly);
            fs::set_permissions(&file, permissions).unwrap();
        };
        set(true);
        let (session, written) = memory.opened(&base, "A");
        assert_eq!(session, json!([1]));
        assert!(written.is_err());
        set(false);
        fs::remove_dir_all(&base).unwrap();
    }
}
