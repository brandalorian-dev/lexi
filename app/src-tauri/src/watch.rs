//! Tells when something in a folder has changed (M3_PLAN 3.6).
//!
//! Only that: what has changed is for the reader to find out. Systems report the same
//! change in different ways, can leave some out, and report nothing at all for some
//! network drives.

use std::path::{Component, Path};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use notify::{Config, Event, EventKindMask, RecommendedWatcher, RecursiveMode, Watcher as _};

/// Changes come in bursts: it is told once nothing has happened for this long…
const QUIET: Duration = Duration::from_millis(200);
/// …and at the latest this long after the first, when they do not stop.
const LATEST: Duration = Duration::from_secs(1);

/// Watches a folder and what is in it for as long as it exists.
pub struct Watcher {
    /// Dropping it ends the thread, as nothing can send to it any more.
    _watcher: RecommendedWatcher,
}

impl Watcher {
    /// Calls `changed` on a thread of its own after changes in `folder`. Changes of
    /// names that start with a dot do not count: those are Lexi's own (`.lexi`, and the
    /// temporary files that [`write`](lexi_project::file::write) replaces a file with) or
    /// hidden.
    ///
    /// # Errors
    /// Why the system cannot watch the folder.
    pub fn new(folder: &Path, changed: impl Fn() + Send + 'static) -> Result<Self, String> {
        let (sender, receiver) = mpsc::channel();
        let root = folder.to_owned();
        let on_event = move |event: notify::Result<Event>| {
            // After an error events may be missing, so it counts as a change too.
            if event.map_or(true, |e| counts(&e, &root)) {
                let _ = sender.send(());
            }
        };
        let config = Config::default()
            .with_follow_symlinks(false)
            // Not when files are only read: Lexi does that itself after each change.
            .with_event_kinds(EventKindMask::CORE);
        let mut watcher = RecommendedWatcher::new(on_event, config).map_err(|e| e.to_string())?;
        watcher
            .watch(folder, RecursiveMode::Recursive)
            .map_err(|e| e.to_string())?;
        thread::spawn(move || tell(&receiver, &changed));
        Ok(Self { _watcher: watcher })
    }
}

fn counts(event: &Event, root: &Path) -> bool {
    let is_hidden = |path: &Path| {
        let inside = path.strip_prefix(root).unwrap_or(Path::new(""));
        inside.components().any(
            |c| matches!(c, Component::Normal(name) if name.as_encoded_bytes().starts_with(b".")),
        )
    };
    event.need_rescan() || event.paths.is_empty() || !event.paths.iter().all(|p| is_hidden(p))
}

/// Calls `changed` once for each burst of messages, until there is no sender any more.
fn tell(receiver: &Receiver<()>, changed: &impl Fn()) {
    while receiver.recv().is_ok() {
        let first = Instant::now();
        loop {
            let left = LATEST.saturating_sub(first.elapsed());
            match receiver.recv_timeout(QUIET.min(left)) {
                Ok(()) if !left.is_zero() => {}
                Ok(()) | Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        changed();
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::mpsc::channel;

    use lexi_project::file::{Expect, write};

    use super::*;

    /// A folder for one test, removed when it ends.
    struct Temp(PathBuf);

    impl Temp {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("lexi-watch-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(path.join("Book")).unwrap();
            fs::create_dir_all(path.join(".lexi")).unwrap();
            // macOS and some Linux systems have links in the path.
            Self(fs::canonicalize(path).unwrap())
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    type Change<'a> = Box<dyn Fn() + 'a>;

    #[test]
    fn tells_of_changes_of_every_kind() {
        let temp = Temp::new("kinds");
        let (sender, told) = channel();
        let watcher = Watcher::new(&temp.0, move || sender.send(()).unwrap()).unwrap();
        let soon = Duration::from_secs(5);
        let book = temp.0.join("Book");
        let changes: [(&str, Change); 6] = [
            (
                "make",
                Box::new(|| fs::write(book.join("a.md"), "1").unwrap()),
            ),
            (
                "write",
                Box::new(|| fs::write(book.join("a.md"), "2").unwrap()),
            ),
            (
                "replace",
                Box::new(|| {
                    write(&book.join("a.md"), "3", &Expect::Any).unwrap();
                }),
            ),
            (
                "folder",
                Box::new(|| fs::create_dir(book.join("Part")).unwrap()),
            ),
            (
                "rename",
                Box::new(|| {
                    fs::rename(book.join("a.md"), book.join("Part/b.md")).unwrap();
                }),
            ),
            (
                "delete",
                Box::new(|| fs::remove_file(book.join("Part/b.md")).unwrap()),
            ),
        ];
        for (what, change) in changes {
            change();
            told.recv_timeout(soon).unwrap_or_else(|_| panic!("{what}"));
            // One change can be told in two parts. The next must not be mistaken for it.
            while told.recv_timeout(QUIET * 3).is_ok() {}
        }

        // Neither reading nor what is hidden counts.
        fs::write(book.join("c.md"), "text").unwrap();
        while told.recv_timeout(QUIET * 3).is_ok() {}
        assert_eq!(fs::read_to_string(book.join("c.md")).unwrap(), "text");
        assert_eq!(fs::read_dir(&book).unwrap().count(), 2);
        fs::write(temp.0.join(".lexi/cache"), "x").unwrap();
        // Windows also tells of the folder around it, but not of the watched one.
        fs::write(temp.0.join(".hidden"), "x").unwrap();
        assert!(told.recv_timeout(QUIET * 4).is_err());

        // Without the watcher the thread ends, and the sender with it.
        drop(watcher);
        assert_eq!(told.recv_timeout(soon), Err(RecvTimeoutError::Disconnected));
    }

    #[test]
    fn a_burst_is_told_once_but_not_put_off_for_ever() {
        let (sender, receiver) = channel();
        let (say, told) = channel();
        thread::spawn(move || tell(&receiver, &|| say.send(Instant::now()).unwrap()));
        let start = Instant::now();
        while start.elapsed() < LATEST * 3 / 2 {
            sender.send(()).unwrap();
            thread::sleep(QUIET / 8);
        }
        drop(sender);
        let times: Vec<_> = told.iter().collect();
        assert_eq!(times.len(), 1, "{times:?}");
        assert!(times[0] - start < LATEST + QUIET);
    }

    #[test]
    fn a_folder_that_is_not_there_cannot_be_watched() {
        let gone = std::env::temp_dir().join("lexi-no-such-folder");
        assert!(Watcher::new(&gone, || {}).is_err());
    }
}
