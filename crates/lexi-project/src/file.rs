//! Reads and writes one text file without losing text (M2_PLAN section 3.2).
//!
//! A write goes to a temporary file in the same folder, is flushed to the disk and
//! then replaces the old file, so a crash cannot leave half a file. Before that the
//! file on disk is compared with the [`Version`] last read or written, so changes
//! made by another program are not overwritten unnoticed.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::hash::Hasher;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

/// Identifies the contents of a file. Compared by content, not by time, so a
/// program that only touches the file (cloud sync, backup) is not taken for a change.
/// Valid only within one run of Lexi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version(String);

impl Version {
    fn of(bytes: &[u8]) -> Self {
        let mut hasher = std::hash::DefaultHasher::new();
        hasher.write(bytes);
        Self(format!("{:x}-{:016x}", bytes.len(), hasher.finish()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for Version {
    fn from(value: String) -> Self {
        Self(value)
    }
}

/// What a write expects to find on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expect {
    /// Anything: the user chose to replace what is there.
    Any,
    /// The file as it was last read or written.
    Same(Version),
    /// No file.
    New,
}

#[derive(Debug)]
pub enum FileError {
    /// The file is not UTF-8 text.
    NotText,
    /// The file is not what [`Expect::Same`] named: another program changed it.
    Changed,
    /// The file is no longer there.
    Missing,
    /// There is a file, and [`Expect::New`] wanted none.
    Exists,
    /// The file is marked read-only.
    ReadOnly,
    Io(io::Error),
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotText => f.write_str("the file is not UTF-8 text"),
            Self::Changed => f.write_str("the file was changed by another program"),
            Self::Missing => f.write_str("the file does not exist"),
            Self::Exists => f.write_str("the file already exists"),
            Self::ReadOnly => f.write_str("the file is read-only"),
            Self::Io(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for FileError {}

impl From<io::Error> for FileError {
    fn from(e: io::Error) -> Self {
        if e.kind() == ErrorKind::NotFound {
            Self::Missing
        } else {
            Self::Io(e)
        }
    }
}

/// Reads a UTF-8 file exactly, byte order mark and line endings included.
///
/// # Errors
/// [`FileError::NotText`] if it is not UTF-8, [`FileError::Missing`] if it is not
/// there, or the system's error.
pub fn read(path: &Path) -> Result<(String, Version), FileError> {
    let bytes = fs::read(path)?;
    let version = Version::of(&bytes);
    let text = String::from_utf8(bytes).map_err(|_| FileError::NotText)?;
    Ok((text, version))
}

/// Checks that the file is still the `version` last read or written.
///
/// # Errors
/// [`FileError::Changed`], [`FileError::Missing`], or the system's error.
pub fn check(path: &Path, version: &Version) -> Result<(), FileError> {
    if Version::of(&fs::read(path)?) == *version {
        Ok(())
    } else {
        Err(FileError::Changed)
    }
}

/// Writes `text`, replacing the file as a whole, and returns its new version.
/// On any error the file on disk is left as it was.
///
/// # Errors
/// [`FileError::Changed`], [`FileError::Missing`] or [`FileError::Exists`] if the
/// disk does not hold what `expect` names, [`FileError::ReadOnly`], or the system's
/// error.
pub fn write(path: &Path, text: &str, expect: &Expect) -> Result<Version, FileError> {
    // Through a link, write the file it points to instead of replacing the link.
    let target = match fs::canonicalize(path) {
        Ok(target) => target,
        Err(e) if e.kind() == ErrorKind::NotFound => path.to_path_buf(),
        Err(e) => return Err(e.into()),
    };
    let old = match fs::metadata(&target) {
        Ok(meta) => Some(meta),
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    match expect {
        Expect::Any => {}
        Expect::Same(version) => check(&target, version)?,
        Expect::New if old.is_some() => return Err(FileError::Exists),
        Expect::New => {}
    }
    if let Some(meta) = &old {
        if meta.is_dir() {
            return Err(FileError::Io(ErrorKind::IsADirectory.into()));
        }
        // Replacing a file needs no permission to write it on Linux, so look.
        if meta.permissions().readonly() {
            return Err(FileError::ReadOnly);
        }
    }

    let (temp, mut file) = create_temp(&target)?;
    let result = (|| {
        file.write_all(text.as_bytes())?;
        if let Some(meta) = &old {
            file.set_permissions(meta.permissions())?;
        }
        file.sync_all()?;
        drop(file);
        replace(&temp, &target)
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&temp);
        return Err(FileError::Io(e));
    }
    sync_folder(&target);
    Ok(Version::of(text.as_bytes()))
}

/// Creates an empty file next to `target`.
fn create_temp(target: &Path) -> io::Result<(PathBuf, File)> {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let name = target
        .file_name()
        .ok_or_else(|| io::Error::from(ErrorKind::InvalidInput))?;
    loop {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let mut temp = std::ffi::OsString::from(".");
        temp.push(name);
        temp.push(format!(".{}-{n}.tmp", std::process::id()));
        let temp = target.with_file_name(temp);
        match OpenOptions::new().write(true).create_new(true).open(&temp) {
            Ok(file) => return Ok((temp, file)),
            // Left by an earlier run that had the same process id.
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
}

/// Renames `temp` over `target`. On Windows a virus scanner or sync program may
/// hold the file for a moment, so a refusal is tried again a few times.
fn replace(temp: &Path, target: &Path) -> io::Result<()> {
    let mut tries = if cfg!(windows) { 5 } else { 0 };
    loop {
        match fs::rename(temp, target) {
            Err(e) if tries > 0 && e.kind() == ErrorKind::PermissionDenied => {
                tries -= 1;
                std::thread::sleep(Duration::from_millis(30));
            }
            result => return result,
        }
    }
}

/// Makes the rename itself survive a power cut. Best effort: the text is already
/// safe, and Windows has no such call.
fn sync_folder(target: &Path) {
    if cfg!(unix)
        && let Some(folder) = target.parent()
        && let Ok(folder) = File::open(folder)
    {
        let _ = folder.sync_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder for one test, removed when it ends.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("lexi-{}-{name}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn names(&self) -> Vec<String> {
            let mut names: Vec<_> = fs::read_dir(&self.0)
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn writes_and_reads_back_exactly() {
        let folder = Folder::new("roundtrip");
        let path = folder.0.join("Kapitel – ä.md");
        let text = "\u{feff}one\r\n\r\ntwo 🙂\r\n";
        let written = write(&path, text, &Expect::New).unwrap();
        assert_eq!(fs::read(&path).unwrap(), text.as_bytes());
        let (read_text, version) = read(&path).unwrap();
        assert_eq!(read_text, text);
        assert_eq!(version, written);
        check(&path, &version).unwrap();
        // No temporary file is left.
        assert_eq!(folder.names(), ["Kapitel – ä.md"]);
    }

    #[test]
    fn replaces_only_the_version_it_knows() {
        let folder = Folder::new("version");
        let path = folder.0.join("a.md");
        let first = write(&path, "first", &Expect::New).unwrap();
        let second = write(&path, "second", &Expect::Same(first.clone())).unwrap();
        fs::write(&path, "theirs").unwrap();
        for version in [first, second] {
            assert!(matches!(check(&path, &version), Err(FileError::Changed)));
            let result = write(&path, "mine", &Expect::Same(version));
            assert!(matches!(result, Err(FileError::Changed)));
        }
        assert_eq!(read(&path).unwrap().0, "theirs");
        write(&path, "mine", &Expect::Any).unwrap();
        assert_eq!(read(&path).unwrap().0, "mine");
        assert_eq!(folder.names(), ["a.md"]);
    }

    #[test]
    fn a_rewrite_with_the_same_text_is_not_a_change() {
        let folder = Folder::new("touch");
        let path = folder.0.join("a.md");
        let version = write(&path, "same", &Expect::New).unwrap();
        fs::write(&path, "same").unwrap();
        check(&path, &version).unwrap();
    }

    #[test]
    fn reports_missing_and_existing_files() {
        let folder = Folder::new("missing");
        let path = folder.0.join("a.md");
        assert!(matches!(read(&path), Err(FileError::Missing)));
        let version = write(&path, "text", &Expect::New).unwrap();
        let again = write(&path, "other", &Expect::New);
        assert!(matches!(again, Err(FileError::Exists)));
        fs::remove_file(&path).unwrap();
        let gone = write(&path, "text", &Expect::Same(version));
        assert!(matches!(gone, Err(FileError::Missing)));
        assert!(folder.names().is_empty());
        let nowhere = write(&folder.0.join("no/a.md"), "text", &Expect::Any);
        assert!(matches!(
            nowhere,
            Err(FileError::Missing | FileError::Io(_))
        ));
    }

    #[test]
    fn refuses_files_that_are_not_utf8() {
        let folder = Folder::new("utf8");
        let path = folder.0.join("latin1.md");
        fs::write(&path, b"caf\xe9").unwrap();
        assert!(matches!(read(&path), Err(FileError::NotText)));
        assert_eq!(fs::read(&path).unwrap(), b"caf\xe9");
    }

    #[test]
    fn leaves_read_only_files_alone() {
        let folder = Folder::new("readonly");
        let path = folder.0.join("a.md");
        write(&path, "old", &Expect::New).unwrap();
        let writable = fs::metadata(&path).unwrap().permissions();
        let mut locked = writable.clone();
        locked.set_readonly(true);
        fs::set_permissions(&path, locked).unwrap();
        let result = write(&path, "new", &Expect::Any);
        assert!(matches!(result, Err(FileError::ReadOnly)));
        assert_eq!(fs::read(&path).unwrap(), b"old");
        fs::set_permissions(&path, writable).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn keeps_links_and_permissions() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let folder = Folder::new("links");
        let path = folder.0.join("real.md");
        let link = folder.0.join("link.md");
        write(&path, "old", &Expect::New).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        symlink(&path, &link).unwrap();
        write(&link, "new", &Expect::Any).unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read(&path).unwrap(), b"new");
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
