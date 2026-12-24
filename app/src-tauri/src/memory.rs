//! What Lexi remembers about projects on this computer: when each was opened last, and
//! how the user left it. One small JSON file per project in Lexi's data folder, so that two
//! running Lexis do not overwrite each other's.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use lexi_project::file::{self, Expect, FileError};
use serde::{Deserialize, Serialize};
use serde_json::Value;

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

pub struct Memory {
    folder: PathBuf,
}

impl Memory {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// All projects, the one opened last first. Files that cannot be read are left out.
    pub fn recent(&self) -> Vec<Record> {
        let Ok(entries) = fs::read_dir(&self.folder) else {
            return Vec::new();
        };
        let is_record = |path: &PathBuf| path.extension().is_some_and(|e| e == "json");
        let mut records: Vec<Record> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(is_record)
            .filter_map(|path| read(&path))
            .collect();
        records.sort_by_key(|r| std::cmp::Reverse(r.opened));
        records
    }

    /// Notes that a project was opened, and returns how it was left the last time.
    pub fn opened(&self, root: &Path, name: &str) -> Result<Value, FileError> {
        let path = self.path(root);
        let old = read(&path);
        // Later than all others, also after the clock was set back.
        let last = self.recent().first().map_or(0, |r| r.opened);
        let session = old.map_or(Value::Null, |r| r.session);
        self.write(&Record {
            root: root.to_owned(),
            name: name.to_owned(),
            opened: now().max(last + 1),
            session: session.clone(),
        })?;
        Ok(session)
    }

    /// Keeps how a project was left. One that was forgotten meanwhile stays so.
    pub fn leave(&self, root: &Path, session: Value) -> Result<(), FileError> {
        match read(&self.path(root)) {
            Some(record) => self.write(&Record { session, ..record }),
            None => Ok(()),
        }
    }

    pub fn forget(&self, root: &Path) -> Result<(), FileError> {
        match fs::remove_file(self.path(root)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    fn write(&self, record: &Record) -> Result<(), FileError> {
        fs::create_dir_all(&self.folder)?;
        let text = serde_json::to_string(record).map_err(std::io::Error::from)?;
        file::write(&self.path(&record.root), &text, &Expect::Any)?;
        Ok(())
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

fn now() -> u64 {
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
        let (a, b) = (base.join("a"), base.join("b"));
        fs::create_dir_all(&a).unwrap();
        assert_eq!(memory.opened(&a, "A").unwrap(), Value::Null);
        memory.opened(&b, "B").unwrap();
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
        assert_eq!(
            memory.opened(&around, "A2").unwrap(),
            json!({ "tabs": [1] })
        );
        assert_eq!(names(), ["A2", "B"]);
        memory.forget(&a).unwrap();
        memory.forget(&a).unwrap();
        memory.leave(&a, json!(1)).unwrap();
        assert_eq!(names(), ["B"]);
        fs::remove_dir_all(&base).unwrap();
    }
}
