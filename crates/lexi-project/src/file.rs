//! Reads and writes one text file without losing text (M2_PLAN section 3.2).
//!
//! A write goes to a temporary file in the same folder, is flushed to the disk and
//! then replaces the old file, so a crash cannot leave half a file. Before that the
//! file on disk is compared with the [`Version`] last read or written, so changes
//! made by another program are not overwritten unnoticed. The comparison is made
//! again just before the replacement; no system offers the two as one step, so a
//! change in the instant between them can still be missed.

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
    pub(crate) fn of(bytes: &[u8]) -> Self {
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
    /// The file is marked read-only, or the user may not write to it.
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
    let bytes = retry(|| fs::read(path))?;
    let version = Version::of(&bytes);
    let text = String::from_utf8(bytes).map_err(|_| FileError::NotText)?;
    Ok((text, version))
}

/// Checks that the file is still the `version` last read or written.
///
/// # Errors
/// [`FileError::Changed`], [`FileError::Missing`], or the system's error.
pub fn check(path: &Path, version: &Version) -> Result<(), FileError> {
    if Version::of(&retry(|| fs::read(path))?) == *version {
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
    let target = resolve_link(path);
    match expect {
        Expect::Any => replace_contents(&target, text, None),
        Expect::Same(version) => {
            check(&target, version)?;
            replace_contents(&target, text, Some(version))
        }
        Expect::New => {
            // Creating the file, empty, claims the name: this fails if there is one.
            let claimed = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&target);
            match claimed {
                Ok(_) => {}
                Err(e) if e.kind() == ErrorKind::AlreadyExists => return Err(FileError::Exists),
                Err(e) => return Err(e.into()),
            }
            let empty = Version::of(b"");
            let result = replace_contents(&target, text, Some(&empty));
            if result.is_err() && check(&target, &empty).is_ok() {
                let _ = fs::remove_file(&target);
            }
            result
        }
    }
}

/// The file a link points to, so that saving writes that file instead of replacing
/// the link. Other paths are kept: some drives cannot resolve them.
fn resolve_link(path: &Path) -> PathBuf {
    let is_link = fs::symlink_metadata(path).is_ok_and(|meta| meta.is_symlink());
    if is_link && let Ok(target) = fs::canonicalize(path) {
        return target;
    }
    path.to_path_buf()
}

/// Replaces `target` as a whole, or creates it. With `expected`, only if the file
/// still has that version once the new text is on the disk.
fn replace_contents(
    target: &Path,
    text: &str,
    expected: Option<&Version>,
) -> Result<Version, FileError> {
    let old = match fs::metadata(target) {
        Ok(meta) => Some(meta),
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    if let Some(meta) = &old {
        if meta.is_dir() {
            return Err(FileError::Io(ErrorKind::IsADirectory.into()));
        }
        if !meta.is_file() {
            return Err(FileError::Io(ErrorKind::InvalidInput.into()));
        }
        // Replacing a file needs permission only for its folder on Linux, so ask for
        // the file itself.
        if meta.permissions().readonly() {
            return Err(FileError::ReadOnly);
        }
        match retry(|| OpenOptions::new().write(true).open(target)) {
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::PermissionDenied => return Err(FileError::ReadOnly),
            Err(e) => return Err(e.into()),
        }
    }

    let (temp, mut file) = create_temp(target, old.is_some())?;
    let result = (|| {
        if let Some(meta) = &old {
            // Before the text is written, so that it is never open to more people.
            access::copy(target, meta, &temp, &file);
        }
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        if let Some(version) = expected {
            check(target, version)?;
        }
        retry(|| fs::rename(&temp, target))?;
        Ok(Version::of(text.as_bytes()))
    })();
    match &result {
        Ok(_) => sync_folder(target),
        Err(_) => {
            let _ = fs::remove_file(&temp);
        }
    }
    result
}

/// Creates an empty file in the folder of `target`; with `private`, one that only
/// the user can read. Its name does not include the target's, which may already be
/// as long as names can be.
fn create_temp(target: &Path, private: bool) -> io::Result<(PathBuf, File)> {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if private {
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    }
    #[cfg(not(unix))]
    let _ = private;
    loop {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let temp = target.with_file_name(format!(".lexi-{}-{n}.tmp", std::process::id()));
        match options.open(&temp) {
            Ok(file) => return Ok((temp, file)),
            // Left by an earlier run that had the same process id.
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
}

/// Runs a file operation. On Windows a virus scanner or sync program may hold the
/// file for a moment, so a refusal is tried again a few times.
pub(crate) fn retry<T>(mut operation: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let mut tries = if cfg!(windows) { 5 } else { 0 };
    loop {
        match operation() {
            Err(e) if tries > 0 && is_held(&e) => {
                tries -= 1;
                std::thread::sleep(Duration::from_millis(30));
            }
            result => return result,
        }
    }
}

/// Whether Windows refused because another program holds the file. The standard
/// library has no `ErrorKind` for the sharing and lock violations.
fn is_held(e: &io::Error) -> bool {
    const ERROR_SHARING_VIOLATION: i32 = 32;
    const ERROR_LOCK_VIOLATION: i32 = 33;
    e.kind() == ErrorKind::PermissionDenied
        || matches!(
            e.raw_os_error(),
            Some(ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION)
        )
}

/// The one path of a file, whatever links or spelling lead to it. The file itself does
/// not have to be there.
#[must_use]
pub fn identity(path: &Path) -> PathBuf {
    if let Ok(real) = path.canonicalize() {
        return as_listed(&real);
    }
    match (path.parent().map(Path::canonicalize), path.file_name()) {
        (Some(Ok(folder)), Some(name)) => as_listed(&folder).join(name),
        _ => path.to_owned(),
    }
}

/// The path with each name spelled as its folder lists it. Resolving a path on Unix keeps
/// upper and lower case as typed, also on a drive that ignores it (exFAT, a Windows share).
#[cfg(unix)]
fn as_listed(path: &Path) -> PathBuf {
    let mut listed = PathBuf::new();
    for part in path.components() {
        let name = part.as_os_str().to_str();
        match name.and_then(|name| listed_name(&listed, name)) {
            Some(name) => listed.push(name),
            None => listed.push(part),
        }
    }
    listed
}

/// Windows resolves the case itself.
#[cfg(not(unix))]
fn as_listed(path: &Path) -> PathBuf {
    path.to_owned()
}

/// How a folder that ignores case lists `name`; `None` if that is not needed.
#[cfg(unix)]
fn listed_name(folder: &Path, name: &str) -> Option<String> {
    // Listing a folder can be slow, so first look whether another spelling is there too.
    fs::symlink_metadata(folder.join(other_case(name)?)).ok()?;
    let mut found = None;
    for entry in fs::read_dir(folder).ok()?.flatten() {
        let Ok(entry) = entry.file_name().into_string() else {
            continue;
        };
        if entry == name {
            return None;
        }
        if entry.to_lowercase() == name.to_lowercase() {
            found = Some(entry);
        }
    }
    found
}

/// The name with the case of its first letter that has one changed.
#[cfg(unix)]
fn other_case(name: &str) -> Option<String> {
    name.char_indices().find_map(|(at, c)| {
        let other: String = if c.is_uppercase() {
            c.to_lowercase().collect()
        } else {
            c.to_uppercase().collect()
        };
        let rest = &name[at + c.len_utf8()..];
        (other.chars().count() == 1 && !other.starts_with(c))
            .then(|| format!("{}{other}{rest}", &name[..at]))
    })
}

/// Renames or moves a file or folder, and never replaces anything.
///
/// # Errors
/// [`FileError::Exists`] if there is something at `to`, or the system's error.
pub fn rename(from: &Path, to: &Path) -> Result<(), FileError> {
    match retry(|| rename_new(from, to)) {
        Ok(()) => {
            sync_folder(to);
            sync_folder(from);
            Ok(())
        }
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            if is_itself(from, to) {
                retry(|| fs::rename(from, to))?;
                sync_folder(to);
                return Ok(());
            }
            Err(FileError::Exists)
        }
        Err(e) => Err(e.into()),
    }
}

/// Whether what is at `to` is the file at `from`, on a drive that ignores case. Then
/// only the case of its name is to change.
#[cfg(unix)]
fn is_itself(from: &Path, to: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let id = |path: &Path| fs::symlink_metadata(path).map(|m| (m.dev(), m.ino())).ok();
    let folder = |path: &Path| path.parent().map(Path::to_owned);
    if from == to || folder(from) != folder(to) || id(from).is_none() || id(from) != id(to) {
        return false;
    }
    // Two names of one file would both be listed.
    let entries = to.parent().map(fs::read_dir);
    entries.is_some_and(|e| {
        e.is_ok_and(|mut e| !e.any(|e| e.is_ok_and(|e| Some(&*e.file_name()) == to.file_name())))
    })
}

/// Windows changes the case without help.
#[cfg(not(unix))]
fn is_itself(_from: &Path, _to: &Path) -> bool {
    false
}

#[cfg(target_os = "linux")]
fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    use rustix::io::Errno;
    match renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE) {
        // Some drives cannot do it in one step, among them Windows folders in WSL.
        Err(Errno::INVAL | Errno::NOSYS | Errno::OPNOTSUPP) => rename_checked(from, to),
        result => Ok(result?),
    }
}

/// Looks before it renames: something put there in the instant between is replaced.
#[cfg(not(windows))]
fn rename_checked(from: &Path, to: &Path) -> io::Result<()> {
    match fs::symlink_metadata(to) {
        Ok(_) => Err(ErrorKind::AlreadyExists.into()),
        Err(e) if e.kind() == ErrorKind::NotFound => fs::rename(from, to),
        Err(e) => Err(e),
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
use rename_checked as rename_new;

#[cfg(windows)]
#[allow(unsafe_code)] // The standard library's rename replaces a file that is there.
fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
    let (from, to) = (access::wide(from), access::wide(to));
    // SAFETY: both names end in 0 and outlive the call.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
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

/// Who may read and write the new file: the same people as the old one. As far as
/// the system allows; a drive that keeps no such rules has none to lose.
#[cfg(unix)]
mod access {
    use std::fs::{File, Metadata, Permissions};
    use std::os::unix::fs::{MetadataExt, PermissionsExt, fchown};
    use std::path::Path;

    pub fn copy(_target: &Path, old: &Metadata, _temp: &Path, file: &File) {
        let mut mode = old.mode() & 0o777;
        let Ok(new) = file.metadata() else { return };
        if new.uid() != old.uid() {
            // Only root may give a file away; otherwise it becomes the user's.
            let _ = fchown(file, Some(old.uid()), None);
        }
        if new.gid() != old.gid() && fchown(file, None, Some(old.gid())).is_err() {
            // Another group now: it gets no more than everyone else.
            mode = (mode & !0o070) | ((mode & 0o007) << 3);
        }
        // If this fails, the file stays readable by the user only.
        let _ = file.set_permissions(Permissions::from_mode(mode));
    }
}

#[cfg(windows)]
mod access {
    use std::fs::{File, Metadata};
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr::null_mut;

    use windows_sys::Win32::Foundation::{ERROR_SUCCESS, LocalFree};
    use windows_sys::Win32::Security::Authorization::{
        GetNamedSecurityInfoW, SE_FILE_OBJECT, SetNamedSecurityInfoW,
    };
    use windows_sys::Win32::Security::{
        ACL, DACL_SECURITY_INFORMATION, GetSecurityDescriptorControl,
        PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, SE_DACL_PROTECTED,
        UNPROTECTED_DACL_SECURITY_INFORMATION,
    };

    /// The path for a system call, ending in 0. A long one gets the form without a limit
    /// of 260 characters, as the standard library does for its own calls.
    pub fn wide(path: &Path) -> Vec<u16> {
        let units = |path: &Path| path.as_os_str().encode_wide().collect::<Vec<u16>>();
        let mut out = units(path);
        let text = |text: &str| text.encode_utf16().collect::<Vec<u16>>();
        let is_special = |p: &[u16]| p.starts_with(&text(r"\\?\")) || p.starts_with(&text(r"\\.\"));
        // Folders have 12 characters less.
        if out.len() >= 240
            && !is_special(&out)
            && let Ok(absolute) = std::path::absolute(path)
        {
            let absolute = units(&absolute);
            out = match absolute.strip_prefix(&text(r"\\")[..]) {
                Some(share) => [&text(r"\\?\UNC\")[..], share].concat(),
                None => [text(r"\\?\"), absolute].concat(),
            };
        }
        out.push(0);
        out
    }

    /// Copies the access list, and whether it takes on the folder's rules.
    #[allow(unsafe_code)] // The standard library has no access lists.
    pub fn copy(target: &Path, _old: &Metadata, temp: &Path, _file: &File) {
        let (target, temp) = (wide(target), wide(temp));
        let mut list: *mut ACL = null_mut();
        let mut descriptor: PSECURITY_DESCRIPTOR = null_mut();
        // SAFETY: both names end in 0 and outlive the calls. `list` points into
        // `descriptor`, which the system allocates and which is freed once, last.
        unsafe {
            let found = GetNamedSecurityInfoW(
                target.as_ptr(),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION,
                null_mut(),
                null_mut(),
                &raw mut list,
                null_mut(),
                &raw mut descriptor,
            );
            if found != ERROR_SUCCESS {
                return;
            }
            let (mut control, mut revision) = (0, 0);
            let known =
                GetSecurityDescriptorControl(descriptor, &raw mut control, &raw mut revision) != 0;
            let inheritance = if known && control & SE_DACL_PROTECTED != 0 {
                PROTECTED_DACL_SECURITY_INFORMATION
            } else {
                UNPROTECTED_DACL_SECURITY_INFORMATION
            };
            // A missing list would mean access for everyone; keep the folder's rules.
            if !list.is_null() {
                SetNamedSecurityInfoW(
                    temp.as_ptr(),
                    SE_FILE_OBJECT,
                    DACL_SECURITY_INFORMATION | inheritance,
                    null_mut(),
                    null_mut(),
                    list,
                    null_mut(),
                );
            }
            LocalFree(descriptor);
        }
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
    fn a_file_has_one_identity() {
        let folder = Folder::new("identity");
        let file = folder.0.join("a.md");
        let around = folder.0.join("sub").join("..").join("a.md");
        fs::create_dir(folder.0.join("sub")).unwrap();
        // The same before the file is there as after.
        let before = identity(&around);
        fs::write(&file, "a").unwrap();
        assert_eq!(identity(&around), before);
        assert_eq!(identity(&file), before);
        assert_ne!(identity(&folder.0.join("b.md")), before);
        let other_case = folder.0.join("SUB").join("..").join("A.md");
        // Only on a drive that ignores case.
        if other_case.exists() {
            assert_eq!(identity(&other_case), before);
            fs::write(folder.0.join("sub").join("É.md"), "e").unwrap();
            let inside = identity(&folder.0.join("sub").join("É.md"));
            assert_eq!(identity(&folder.0.join("Sub").join("é.md")), inside);
        } else {
            fs::write(folder.0.join("A.md"), "another").unwrap();
            assert_ne!(identity(&folder.0.join("A.md")), before);
        }
        #[cfg(unix)]
        {
            let link = folder.0.join("link.md");
            std::os::unix::fs::symlink(&file, &link).unwrap();
            assert_eq!(identity(&link), before);
        }
    }

    #[test]
    fn a_rename_never_replaces() {
        let folder = Folder::new("rename");
        let (a, b) = (folder.0.join("a.md"), folder.0.join("b.md"));
        fs::write(&a, "a").unwrap();
        fs::write(&b, "b").unwrap();
        assert!(matches!(rename(&a, &b), Err(FileError::Exists)));
        assert_eq!(read(&b).unwrap().0, "b");
        fs::create_dir(folder.0.join("empty")).unwrap();
        let onto_folder = rename(&a, &folder.0.join("empty"));
        assert!(matches!(onto_folder, Err(FileError::Exists)));
        fs::remove_file(&b).unwrap();
        rename(&a, &b).unwrap();
        // Only the case changes.
        rename(&b, &folder.0.join("B.md")).unwrap();
        assert_eq!(folder.names(), ["B.md", "empty"]);
        assert!(matches!(rename(&a, &b), Err(FileError::Missing)));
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

    #[test]
    fn looks_again_just_before_replacing() {
        let folder = Folder::new("again");
        let path = folder.0.join("a.md");
        fs::write(&path, "theirs").unwrap();
        // As if the file changed after the first look.
        let result = replace_contents(&path, "mine", Some(&Version::of(b"old")));
        assert!(matches!(result, Err(FileError::Changed)));
        assert_eq!(fs::read(&path).unwrap(), b"theirs");
        assert_eq!(folder.names(), ["a.md"]);
    }

    #[test]
    fn saves_files_with_the_longest_names() {
        let folder = Folder::new("long");
        // 249 bytes, of at most 255.
        let path = folder.0.join(format!("{}.md", "語".repeat(82)));
        let version = write(&path, "one", &Expect::New).unwrap();
        write(&path, "two", &Expect::Same(version)).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
    }

    /// Another program that holds the file for a moment only delays a save.
    #[cfg(windows)]
    #[test]
    fn waits_for_a_program_that_holds_the_file() {
        use std::os::windows::fs::OpenOptionsExt;
        let folder = Folder::new("held");
        let path = folder.0.join("a.md");
        let version = write(&path, "old", &Expect::New).unwrap();
        // Opened without letting anyone else read, write or replace it.
        let held = OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)
            .unwrap();
        let holder = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            drop(held);
        });
        write(&path, "new", &Expect::Same(version)).unwrap();
        holder.join().unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
    }

    #[cfg(windows)]
    #[test]
    fn keeps_the_access_list() {
        let icacls = |path: &Path, args: &[&str]| {
            let output = std::process::Command::new("icacls")
                .arg(path)
                .args(args)
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            String::from_utf8_lossy(&output.stdout).into_owned()
        };
        let folder = Folder::new("access");
        let path = folder.0.join("a.md");
        write(&path, "old", &Expect::New).unwrap();
        let inherited = icacls(&path, &[]);
        write(&path, "newer", &Expect::Any).unwrap();
        assert_eq!(icacls(&path, &[]), inherited);

        // Only the user, and nothing from the folder.
        let user = std::env::var("USERNAME").unwrap();
        let grant = format!("{user}:F");
        icacls(&path, &["/inheritance:r", "/grant:r", &grant]);
        let restricted = icacls(&path, &[]);
        assert_ne!(restricted, inherited);
        write(&path, "newest", &Expect::Any).unwrap();
        assert_eq!(icacls(&path, &[]), restricted);
        assert_eq!(fs::read(&path).unwrap(), b"newest");
    }

    #[cfg(unix)]
    #[test]
    fn leaves_files_alone_that_the_user_may_not_write() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("denied");
        let path = folder.0.join("a.md");
        fs::write(&path, "old").unwrap();
        // Writable for the group, so not "read-only", but not for the user.
        fs::set_permissions(&path, fs::Permissions::from_mode(0o460)).unwrap();
        let result = write(&path, "new", &Expect::Any);
        assert!(matches!(result, Err(FileError::ReadOnly)));
        assert_eq!(fs::read(&path).unwrap(), b"old");
    }

    #[cfg(unix)]
    #[test]
    fn keeps_a_private_file_private_while_writing() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("private");
        let (temp, file) = create_temp(&folder.0.join("a.md"), true).unwrap();
        let mode = file.metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "{temp:?}");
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
