//! The system's recycle bin.

use std::path::Path;

/// Puts a file or folder in the recycle bin. If that fails, it stays where it is.
///
/// # Errors
/// Why it did not work, in words.
pub fn put(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    linux::check(path)?;
    trash::delete(path).map_err(|e| e.to_string())
}

/// Where a folder cannot be moved to the bin, the library copies it there and deletes
/// it piece by piece. If that stops halfway, part of it is gone and the copy does not
/// show in the bin. So Lexi looks first whether the folder can be moved. A single file
/// has no halfway: it stays if it cannot be deleted.
#[cfg(target_os = "linux")]
mod linux {
    use std::env;
    use std::ffi::OsString;
    use std::fs::{self, Metadata};
    use std::os::unix::ffi::OsStringExt;
    use std::os::unix::fs::MetadataExt;
    use std::path::{Path, PathBuf};

    use rustix::fs::Access;

    pub fn check(path: &Path) -> Result<(), String> {
        let path = std::path::absolute(path).map_err(|e| e.to_string())?;
        if !fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir()) {
            return Ok(());
        }
        let data = env::var_os("XDG_DATA_HOME").filter(|p| Path::new(p).is_absolute());
        let data = data.map(PathBuf::from).or_else(|| {
            let home = env::var_os("HOME").filter(|p| !p.is_empty())?;
            Some(PathBuf::from(home).join(".local/share"))
        });
        let home = data.ok_or("there is no home folder")?.join("Trash");
        if can_move(&path, &home, &drives()) {
            Ok(())
        } else {
            Err("this drive has no recycle bin that can be used for folders".to_owned())
        }
    }

    /// Whether the library moves a folder to the bin without copying it. `home` is the
    /// user's own bin and `drives` the folders where drives begin.
    pub(super) fn can_move(path: &Path, home: &Path, drives: &[PathBuf]) -> bool {
        // Links in front of the item lead to the drive that counts.
        let Some((Ok(parent), name)) = path.parent().map(Path::canonicalize).zip(path.file_name())
        else {
            return false;
        };
        let path = parent.join(name);
        let Some(home) = home.ancestors().find_map(|p| p.canonicalize().ok()) else {
            return false;
        };
        let (Ok(item), Ok(folder), Ok(at_home)) = (
            fs::symlink_metadata(&path),
            fs::metadata(&parent),
            fs::metadata(&home),
        ) else {
            return false;
        };
        let drive_of = |path: &Path| {
            let holding = drives.iter().filter(|d| path.starts_with(d));
            holding.max_by_key(|d| d.components().count())
        };
        let Some(drive) = drive_of(&path) else {
            return false;
        };
        if Some(drive) == drive_of(&home) {
            return item.dev() == at_home.dev();
        }

        // The bin of the other drive. If the user may not use it, the library goes on to
        // the one at home, and copies.
        let user = rustix::process::getuid().as_raw();
        let may_leave = |of: &Metadata| {
            of.mode() & 0o1000 == 0 || item.uid() == user || of.uid() == user || user == 0
        };
        let own = drive.join(format!(".Trash-{user}"));
        let shared = drive.join(".Trash").join(user.to_string());
        fs::metadata(drive).is_ok_and(|m| m.dev() == item.dev())
            && may_change(&path)
            && may_change(&parent)
            && may_leave(&folder)
            && (if own.exists() {
                is_usable(&own)
            } else {
                may_change(drive)
            })
            && (!shared.exists() || is_usable(&shared))
    }

    fn is_usable(bin: &Path) -> bool {
        let inside = [bin.join("files"), bin.join("info")];
        may_change(bin) && inside.iter().all(|p| !p.exists() || may_change(p))
    }

    fn may_change(folder: &Path) -> bool {
        folder.is_dir() && rustix::fs::access(folder, Access::WRITE_OK | Access::EXEC_OK).is_ok()
    }

    /// The folders where drives begin.
    fn drives() -> Vec<PathBuf> {
        let list = fs::read("/proc/self/mountinfo").unwrap_or_default();
        let lines = list.split(|b| *b == b'\n');
        let folders = lines.filter_map(|line| line.split(|b| *b == b' ').nth(4));
        folders
            .map(|f| PathBuf::from(OsString::from_vec(unescaped(f))))
            .collect()
    }

    /// Spaces and the like are written there as `\040`.
    fn unescaped(text: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut rest = text;
        while let Some((&first, after)) = rest.split_first() {
            let code = after.get(..3).and_then(|c| std::str::from_utf8(c).ok());
            let code = code.and_then(|c| u8::from_str_radix(c, 8).ok());
            match code.filter(|_| first == b'\\') {
                Some(byte) => {
                    out.push(byte);
                    rest = &after[3..];
                }
                None => {
                    out.push(first);
                    rest = after;
                }
            }
        }
        out
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::os::unix::fs::PermissionsExt;

        #[test]
        fn a_folder_is_never_copied_to_the_bin() {
            assert_eq!(unescaped(b"/a\\040b\\134"), b"/a b\\");
            assert!(drives().contains(&PathBuf::from("/")));
            if rustix::process::getuid().is_root() {
                return; // May change everything.
            }
            let temp = env::temp_dir().join(format!("lexi-bin-{}", std::process::id()));
            let drive = temp.join("drive");
            let item = drive.join("Series/Part");
            fs::create_dir_all(&item).unwrap();
            let temp = temp.canonicalize().unwrap();
            let drive = temp.join("drive");
            let home = temp.join("home/Trash");
            let mode = |path: &Path, mode| {
                fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
            };
            let two = [PathBuf::from("/"), drive.clone()];
            let one = [PathBuf::from("/")];

            assert!(can_move(&item, &home, &one));
            assert!(can_move(&item, &home, &two));
            // No bin on the drive, and none can be made.
            mode(&drive, 0o555);
            assert!(!can_move(&item, &home, &two));
            assert!(can_move(&item, &home, &one));
            mode(&drive, 0o755);
            // There is one, but it is not for the user.
            let bin = drive.join(format!(".Trash-{}", rustix::process::getuid().as_raw()));
            fs::create_dir_all(bin.join("files")).unwrap();
            assert!(can_move(&item, &home, &two));
            mode(&bin.join("files"), 0o555);
            assert!(!can_move(&item, &home, &two));
            mode(&bin.join("files"), 0o755);
            // The folder itself cannot leave.
            mode(&drive.join("Series"), 0o555);
            assert!(!can_move(&item, &home, &two));
            mode(&drive.join("Series"), 0o755);
            // Another drive that is not listed as one, as with some file systems.
            let other = Path::new("/dev/shm");
            if other.is_dir() {
                assert!(!can_move(&item, &other.join("Trash"), &one));
            }
            fs::remove_dir_all(&temp).unwrap();
        }
    }
}
