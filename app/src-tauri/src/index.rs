//! The index of each open project (`lexi_project::index`). It is made and brought up to date
//! in the background each time the project's tree is read, so nothing waits for it, and
//! nothing has to say what has changed.
//!
//! Windows does not rename or move a folder while a file in it is open. So the operations and
//! the reading for the index take turns, and an operation goes first ([`Indexes::operating`]).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;

use lexi_core::metadata::NameKind;
use lexi_project::index::{Index, Listed, listed};
use lexi_project::mentions::{Mentions, Words};
use lexi_project::project::{Folder, Project};

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The indexes of the open projects: one, or two while Lexi goes from one to the other.
#[derive(Default)]
pub struct Indexes(Mutex<Vec<Arc<Shared>>>);

/// What an index has to tell.
pub enum News<'a> {
    /// Something in it is not as it was.
    Changed,
    /// Links to files that another program has renamed or moved ([`Index::left_behind`]), when
    /// they are others than before.
    Left(&'a [(String, String)]),
}

type Tell = Box<dyn Fn(News) + Send + Sync>;

struct Shared {
    root: PathBuf,
    turns: Mutex<Turns>,
    /// Told when `operations` or `is_read` goes down.
    free: Condvar,
    index: Mutex<Index>,
    /// Read only when someone asks. To be locked only by who has the turn.
    mentions: Mutex<Mentions>,
    tell: Tell,
    /// The links left behind that it was told of.
    told: Mutex<Vec<(String, String)>>,
}

#[derive(Default)]
struct Turns {
    /// How often the tree has begun to be read, and which of these trees the index has.
    begun: u64,
    done: u64,
    /// Operations that run or wait.
    operations: usize,
    /// Files are being read for the index.
    is_read: bool,
}

/// A tree that is being read.
pub struct Reading {
    project: Arc<Shared>,
    turn: u64,
}

/// One that has been read.
struct Tree {
    turn: u64,
    files: Vec<Listed>,
    compendium: String,
    name_kinds: Vec<NameKind>,
}

/// An operation on the files of a project. As long as it exists the index opens none of them.
pub struct Operating(Option<Arc<Shared>>);

/// The files are being read for the index.
struct Turn<'a>(&'a Shared);

impl Indexes {
    /// `tell` is called whenever there is something new.
    pub fn open(&self, root: &Path, tell: impl Fn(News) + Send + Sync + 'static) {
        let mut projects = lock(&self.0);
        if !projects.iter().any(|p| p.root == root) {
            projects.push(Arc::new(Shared {
                root: root.to_owned(),
                turns: Mutex::default(),
                free: Condvar::new(),
                index: Mutex::new(Index::new(root)),
                mentions: Mutex::default(),
                tell: Box::new(tell),
                told: Mutex::default(),
            }));
        }
    }

    pub fn close(&self, root: &Path) {
        lock(&self.0).retain(|p| p.root != root);
    }

    fn of(&self, root: &Path) -> Option<Arc<Shared>> {
        lock(&self.0).iter().find(|p| p.root == root).cloned()
    }

    /// Asks the index of an open project something. `None` if it is not open.
    pub fn ask<T>(&self, root: &Path, question: impl FnOnce(&Index) -> T) -> Option<T> {
        let project = self.of(root)?;
        let index = lock(&project.index);
        Some(question(&index))
    }

    /// Asks which entries the files of an open project mention. Those that have changed are read
    /// first. `words` gives the words of the entries.
    pub fn ask_mentions<T>(
        &self,
        root: &Path,
        words: impl Fn(&Index) -> Words,
        question: impl FnOnce(&Index, &Mentions) -> T,
    ) -> Option<T> {
        let project = self.of(root)?;
        loop {
            let turn = project.turn();
            let index = lock(&project.index);
            let (words, files) = (words(&index), index.versions());
            drop(index);
            let mut mentions = lock(&project.mentions);
            mentions.set_words(words);
            let goes_on = || lock(&project.turns).operations == 0;
            if mentions.read(&project.root, &files, &goes_on) {
                let index = lock(&project.index);
                return Some(question(&index, &mentions));
            }
            drop(mentions);
            drop(turn);
        }
    }

    /// Waits until the index knows what is in the files now, for a question whose answer
    /// decides what is changed.
    pub fn catch_up(&self, root: &Path) {
        if let Some(project) = self.of(root) {
            project.follow(None);
        }
    }

    /// To call before the tree of an open project is read; `None` if it is not open.
    pub fn reading(&self, root: &Path) -> Option<Reading> {
        let project = self.of(root)?;
        let mut turns = lock(&project.turns);
        turns.begun += 1;
        let turn = turns.begun;
        drop(turns);
        Some(Reading { project, turn })
    }

    /// To call before an operation on the files of a project. It waits until the index has
    /// closed the files that it has open just now.
    pub fn operating(&self, root: &Path) -> Operating {
        let project = self.of(root);
        if let Some(project) = &project {
            let mut turns = lock(&project.turns);
            turns.operations += 1;
            while turns.is_read {
                turns = project.wait(turns);
            }
        }
        Operating(project)
    }

    /// To call when Lexi has written a file, whatever it is: a path can be spelled in many ways,
    /// or lead into a project through a link, and to look at all files takes little.
    pub fn written(&self) {
        for project in lock(&self.0).iter() {
            let project = Arc::clone(project);
            in_background(move || project.follow(None));
        }
    }
}

impl Reading {
    /// Brings the index up to date with the tree.
    pub fn done(self, tree: &Folder, project: &Project) {
        let tree = Tree {
            turn: self.turn,
            files: listed(tree),
            compendium: project.compendium().to_owned(),
            name_kinds: project.own_name_kinds(),
        };
        in_background(move || self.project.follow(Some(tree)));
    }
}

impl Shared {
    fn wait<'a>(&self, turns: MutexGuard<'a, Turns>) -> MutexGuard<'a, Turns> {
        self.free
            .wait(turns)
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits until files can be read: not while an operation runs or others are read.
    fn turn(&self) -> Turn<'_> {
        let mut turns = lock(&self.turns);
        while turns.operations > 0 || turns.is_read {
            turns = self.wait(turns);
        }
        turns.is_read = true;
        Turn(self)
    }

    /// Reads what has changed: with the files of a tree, or of those that are known. If an
    /// operation comes, it begins again after that.
    fn follow(&self, tree: Option<Tree>) {
        loop {
            let turn = self.turn();
            // A tree that was read faster may be there already.
            let done = lock(&self.turns).done;
            if tree.as_ref().is_some_and(|tree| tree.turn <= done) {
                return;
            }
            let mut index = lock(&self.index);
            let files = match &tree {
                Some(tree) => tree.files.clone(),
                None => index.files().cloned().collect(),
            };
            if let Some(tree) = &tree {
                index.set_compendium(&tree.compendium);
                index.set_name_kinds(tree.name_kinds.clone());
            }
            let goes_on = || lock(&self.turns).operations == 0;
            let is_done = index.update_while(files, &goes_on).is_some();
            // Also what an operation has brought up to date before.
            let changed = is_done && index.take_changed();
            if is_done && let Some(tree) = &tree {
                lock(&self.turns).done = tree.turn;
            }
            let left = index.left_behind().to_vec();
            drop(index);
            drop(turn);
            if changed {
                (self.tell)(News::Changed);
            }
            if is_done {
                let mut told = lock(&self.told);
                if *told != left {
                    (self.tell)(News::Left(&left));
                    *told = left;
                }
                return;
            }
        }
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        lock(&self.0.turns).is_read = false;
        self.0.free.notify_all();
    }
}

impl Operating {
    /// Gives the index of the project to an operation that has to change links.
    pub fn with_index<T>(&self, root: &Path, work: impl FnOnce(&mut Index) -> T) -> T {
        match &self.0 {
            Some(project) => work(&mut lock(&project.index)),
            // It is not open.
            None => work(&mut Index::new(root)),
        }
    }
}

impl Drop for Operating {
    fn drop(&mut self) {
        if let Some(project) = &self.0 {
            lock(&project.turns).operations -= 1;
            project.free.notify_all();
        }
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

    use super::*;

    fn wait_for(indexes: &Indexes, what: &str, is_so: impl Fn(&Index) -> bool) {
        for _ in 0..500 {
            let project = lock(&indexes.0)[0].clone();
            if is_so(&lock(&project.index)) {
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
        indexes.open(root, |_| {});
        indexes.open(root, |_| {});

        // The one that began first is done last.
        let early = indexes.reading(root).unwrap();
        let old = project.tree();
        fs::write(root.join("Research/a.md"), "[[Chapter 1]]").unwrap();
        indexes
            .reading(root)
            .unwrap()
            .done(&project.tree(), &project);
        let links = |index: &Index| index.links_to(&first).count();
        wait_for(&indexes, "the tree is not there", |i| links(i) == 1);
        early.done(&old, &project);
        thread::sleep(Duration::from_millis(100));
        wait_for(&indexes, "an old tree came back", |i| links(i) == 1);

        let path = root.join("Research/a.md");
        fs::write(&path, "[[Chapter 1]] [[Chapter 1]]").unwrap();
        indexes.written();
        wait_for(&indexes, "a written file is not there", |i| links(i) == 2);

        fs::write(&path, "[[Chapter 1]]").unwrap();
        indexes.catch_up(root);
        assert_eq!(indexes.ask(root, links), Some(1), "it did not wait");
        fs::write(&path, "[[Chapter 1]] [[Chapter 1]]").unwrap();
        indexes.catch_up(root);
        assert_eq!(indexes.ask(root, links), Some(2));

        // While an operation runs, nothing is read.
        let operating = indexes.operating(root);
        fs::write(&path, "[[Chapter 1]]").unwrap();
        indexes.written();
        indexes
            .reading(root)
            .unwrap()
            .done(&project.tree(), &project);
        thread::sleep(Duration::from_millis(100));
        wait_for(&indexes, "a file was read", |i| links(i) == 2);
        // One at the same time does not end that.
        drop(indexes.operating(root));
        thread::sleep(Duration::from_millis(100));
        wait_for(&indexes, "a file was read", |i| links(i) == 2);
        drop(operating);
        wait_for(&indexes, "it did not go on", |i| links(i) == 1);
        indexes.close(root);
        drop(indexes.operating(root));
        assert!(lock(&indexes.0).is_empty());
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn tells_that_a_folder_has_another_name() {
        use std::sync::atomic::{AtomicU32, Ordering};

        let base = std::env::temp_dir().join(format!("lexi-told-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let (project, _) = Project::create(&base, "Mine", None).unwrap();
        let root = project.root();
        fs::create_dir(root.join("Research/Old")).unwrap();
        fs::write(root.join("Research/Old/a.md"), "").unwrap();
        fs::write(root.join("Research/x.md"), "[[a]]").unwrap();
        let indexes = Indexes::default();
        let told = Arc::new(AtomicU32::new(0));
        let count = Arc::clone(&told);
        indexes.open(root, move |news| {
            if matches!(news, News::Changed) {
                count.fetch_add(1, Ordering::SeqCst);
            }
        });
        let read = || {
            indexes
                .reading(root)
                .unwrap()
                .done(&project.tree(), &project)
        };
        let wait = |n: u32| {
            for _ in 0..500 {
                if told.load(Ordering::SeqCst) >= n {
                    return;
                }
                thread::sleep(Duration::from_millis(10));
            }
            panic!("not told {n} times");
        };
        read();
        wait(1);
        // No file has other contents after that, and they stay in their order.
        {
            let operating = indexes.operating(root);
            operating.with_index(root, |index| {
                let rename = |p: &Project| p.rename("Research/Old", "New");
                project.following(index, &[], rename).unwrap();
            });
        }
        read();
        wait(2);
        let to = |index: &Index| index.links_to("Research/New/a.md").count();
        wait_for(&indexes, "the link does not lead there", |i| to(i) == 1);
        // Nothing new.
        read();
        thread::sleep(Duration::from_millis(100));
        assert_eq!(told.load(Ordering::SeqCst), 2);
        // The words in texts depend on the kinds of names, which are in no file of the index.
        let group = lexi_project::details::Group::Characters;
        project
            .add_name_kind(group, "harbor title", Some("in front"), None)
            .unwrap();
        read();
        wait(3);
        fs::remove_dir_all(&base).unwrap();
    }

    /// Windows refuses it while a file in the folder is open.
    #[test]
    fn a_folder_can_be_renamed_while_the_index_is_made() {
        let base = std::env::temp_dir().join(format!("lexi-turns-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let (project, _) = Project::create(&base, "Mine", None).unwrap();
        let folder = project.root().join("Research/0");
        fs::create_dir(&folder).unwrap();
        for i in 0..200 {
            fs::write(folder.join(format!("{i}.md")), "[[0]] ".repeat(2_000)).unwrap();
        }
        let indexes = Indexes::default();
        indexes.open(project.root(), |_| {});
        for i in 0..20 {
            let reading = indexes.reading(project.root()).unwrap();
            reading.done(&project.tree(), &project);
            thread::sleep(Duration::from_millis(i));
            let _operating = indexes.operating(project.root());
            let done = project.rename(&format!("Research/{i}"), &(i + 1).to_string());
            assert!(done.is_ok_and(|d| d.failed.is_none()), "{i}");
        }
        indexes
            .reading(project.root())
            .unwrap()
            .done(&project.tree(), &project);
        let linked = |i: &Index| i.links_to("Research/20/0.md").count();
        wait_for(&indexes, "the last tree is not there", |i| {
            linked(i) == 400_000
        });
        fs::remove_dir_all(&base).unwrap();
    }
}
