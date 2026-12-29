//! The index of each open project (`lexi_project::index`). It is made and brought up to date
//! in the background each time the project's tree is read, so nothing waits for it, and
//! nothing has to say what has changed.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use lexi_project::index::{Index, listed};
use lexi_project::project::Folder;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The indexes of the open projects: one, or two while Lexi goes from one to the other.
#[derive(Default)]
pub struct Indexes(Mutex<Vec<Arc<Shared>>>);

struct Shared {
    root: PathBuf,
    /// How often its tree has begun to be read.
    begun: AtomicU64,
    /// The index, and which of these trees it has.
    index: Mutex<(u64, Index)>,
}

/// A tree that is being read.
pub struct Reading {
    project: Arc<Shared>,
    turn: u64,
}

impl Indexes {
    pub fn open(&self, root: &Path) {
        let mut projects = lock(&self.0);
        if !projects.iter().any(|p| p.root == root) {
            projects.push(Arc::new(Shared {
                root: root.to_owned(),
                begun: AtomicU64::new(0),
                index: Mutex::new((0, Index::new(root))),
            }));
        }
    }

    pub fn close(&self, root: &Path) {
        lock(&self.0).retain(|p| p.root != root);
    }

    /// To call before the tree of an open project is read; `None` if it is not open.
    pub fn reading(&self, root: &Path) -> Option<Reading> {
        let project = lock(&self.0).iter().find(|p| p.root == root)?.clone();
        let turn = project.begun.fetch_add(1, Ordering::Relaxed) + 1;
        Some(Reading { project, turn })
    }

    /// To call when Lexi has written a file.
    pub fn written(&self, path: &Path) {
        let project = lock(&self.0)
            .iter()
            .find(|p| path.starts_with(&p.root))
            .cloned();
        if let Some(project) = project {
            in_background(move || {
                lock(&project.index).1.look_again();
            });
        }
    }
}

impl Reading {
    /// Brings the index up to date with the tree.
    pub fn done(self, tree: &Folder) {
        let files = listed(tree);
        in_background(move || {
            let mut index = lock(&self.project.index);
            // A tree that was read faster may be there already.
            if index.0 < self.turn {
                index.1.update(files);
                index.0 = self.turn;
            }
        });
    }
}

fn in_background(work: impl FnOnce() + Send + 'static) {
    // Without a thread the next change brings it up to date.
    if let Err(e) = thread::Builder::new().name("index".into()).spawn(work) {
        eprintln!("lexi: the index could not be brought up to date: {e}");
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::Duration;

    use lexi_project::project::Project;

    use super::*;

    fn wait_for(indexes: &Indexes, what: &str, is_so: impl Fn(&Index) -> bool) {
        for _ in 0..500 {
            let project = lock(&indexes.0)[0].clone();
            if is_so(&lock(&project.index).1) {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("{what}");
    }

    #[test]
    fn follows_the_tree_and_what_lexi_writes() {
        let base = std::env::temp_dir().join(format!("lexi-indexes-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let (project, first) = Project::create(&base, "Mine", Some("One")).unwrap();
        let (root, first) = (project.root(), first.unwrap());
        let indexes = Indexes::default();
        assert!(indexes.reading(root).is_none());
        indexes.open(root);
        indexes.open(root);

        // The one that began first is done last.
        let early = indexes.reading(root).unwrap();
        let old = project.tree();
        fs::write(root.join("Research/a.md"), "[[Chapter 1]]").unwrap();
        indexes.reading(root).unwrap().done(&project.tree());
        let links = |index: &Index| index.links_to(&first).count();
        wait_for(&indexes, "the tree is not there", |i| links(i) == 1);
        early.done(&old);
        thread::sleep(Duration::from_millis(100));
        wait_for(&indexes, "an old tree came back", |i| links(i) == 1);

        let path = root.join("Research/a.md");
        fs::write(&path, "[[Chapter 1]] [[Chapter 1]]").unwrap();
        indexes.written(&path);
        wait_for(&indexes, "a written file is not there", |i| links(i) == 2);
        indexes.close(root);
        assert!(lock(&indexes.0).is_empty());
        fs::remove_dir_all(&base).unwrap();
    }
}
