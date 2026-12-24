use std::cell::Cell;
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::atomic::{AtomicU32, Ordering};

use proptest::prelude::*;

use super::*;
use crate::project::Content;

thread_local! {
    /// How many more changes to the disk are let through.
    static LEFT: Cell<Option<u32>> = const { Cell::new(None) };
}

struct Stopped;

pub(super) fn before_change() {
    match LEFT.get() {
        Some(0) => resume_unwind(Box::new(Stopped)),
        Some(n) => LEFT.set(Some(n - 1)),
        None => {}
    }
}

/// Runs an operation that is stopped, as if Lexi was killed, before change number
/// `after`. Returns `None` if it was.
fn stopped<T>(after: Option<u32>, operation: impl FnOnce() -> T) -> Option<T> {
    LEFT.set(after);
    let result = catch_unwind(AssertUnwindSafe(operation));
    LEFT.set(None);
    match result {
        Ok(value) => Some(value),
        Err(e) if e.is::<Stopped>() => None,
        Err(e) => resume_unwind(e),
    }
}

/// A folder for one test, removed when it ends.
struct Temp(PathBuf);

impl Temp {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("lexi-ops-{}-{n}", std::process::id()));
        fs::create_dir_all(path.join("bin")).unwrap();
        Self(path)
    }

    /// A project with these files in it, in this order where the user decides it.
    fn project(&self, files: &[&str]) -> Project {
        let (project, _) = Project::create(&self.0, "P", None).unwrap();
        for file in files {
            put_file(&project, file, &format!("text of {file}\n"));
            let mut path = String::new();
            for name in file.split('/') {
                if in_publications(&path) {
                    let edit = |list: &mut Vec<String>| {
                        if !list.iter().any(|n| n == name) || path.is_empty() {
                            put(list, &[name], &Place::Last);
                        }
                    };
                    project.edit_order(&path, true, edit).unwrap();
                }
                path = inside(&path, name);
            }
        }
        project
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn put_file(project: &Project, path: &str, text: &str) {
    let path = project.root().join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn text(project: &Project, path: &str) -> String {
    fs::read_to_string(project.root().join(path)).unwrap()
}

fn shown(project: &Project, folder: &str) -> Vec<String> {
    let items = project.list(folder).items;
    items.iter().map(|i| i.shown_name().to_owned()).collect()
}

/// The new paths of an operation that worked without anything to report.
fn new_paths(done: Done) -> Vec<String> {
    assert!(done.failed.is_none(), "{done:?}");
    assert_eq!(done.notices, []);
    done.moved.into_iter().map(|(_, new)| new).collect()
}

const BOOK: &str = "Publications/Book";

fn book(temp: &Temp) -> Project {
    temp.project(&[
        "Publications/Book/c.md",
        "Publications/Book/a.md",
        "Publications/Book/Part/x.md",
        "Publications/Book/b.md",
        "Research/2.md",
        "Research/1.md",
    ])
}

#[test]
fn creates_files_and_folders_in_their_place() {
    let temp = Temp::new();
    let project = book(&temp);
    let after = Place::After("c.md".to_owned());
    let made = project.create_file(BOOK, "Who is there?", Some(&after));
    assert_eq!(
        new_paths(made.unwrap()),
        ["Publications/Book/Who is there.md"]
    );
    let made = project.create_folder(BOOK, "Part 2: War", None);
    assert_eq!(new_paths(made.unwrap()), ["Publications/Book/Part 2 - War"]);
    assert_eq!(
        shown(&project, BOOK),
        ["c", "Who is there?", "a", "Part", "b", "Part 2: War"]
    );
    assert_eq!(
        text(&project, "Publications/Book/Who is there.md"),
        "---\ntitle: \"Who is there?\"\n---\n"
    );
    for name in ["A", "a.md", "who is there"] {
        let again = project.create_file(BOOK, name, None);
        assert!(matches!(again, Err(OperationError::Exists)), "{name}");
    }
    // Where names decide, there is no order to write.
    new_paths(project.create_file("Research", "1a", Some(&after)).unwrap());
    assert_eq!(shown(&project, "Research"), ["1", "1a", "2"]);
    assert!(!project.root().join("Research/folder.yaml").exists());
    // A fixed folder that is gone is made again.
    fs::remove_dir_all(project.root().join("Compendium")).unwrap();
    let major = "Compendium/Characters/Major";
    new_paths(project.create_file(major, "Mira", None).unwrap());
    assert_eq!(shown(&project, major), ["Mira"]);
}

#[test]
fn renames_in_place() {
    let temp = Temp::new();
    let project = book(&temp);
    let a = "Publications/Book/a.md";
    let new = new_paths(project.rename(a, "Landfall: 1").unwrap());
    assert_eq!(new, ["Publications/Book/Landfall - 1.md"]);
    assert_eq!(shown(&project, BOOK), ["c", "Landfall: 1", "Part", "b"]);
    assert_eq!(
        text(&project, &new[0]),
        "---\ntitle: \"Landfall: 1\"\n---\n\ntext of Publications/Book/a.md\n"
    );
    // The same name on disk, but not the same name.
    let new = new_paths(project.rename(&new[0], "Landfall - 1").unwrap());
    assert_eq!(shown(&project, BOOK), ["c", "Landfall - 1", "Part", "b"]);
    // Only the case.
    let new = new_paths(project.rename(&new[0], "LANDFALL - 1.md").unwrap());
    assert_eq!(shown(&project, BOOK), ["c", "LANDFALL - 1", "Part", "b"]);
    let new = new_paths(project.rename(&new[0], "a").unwrap());
    assert_eq!(new, [a]);
    assert_eq!(text(&project, a), "text of Publications/Book/a.md\n");
    assert_eq!(
        text(&project, "Publications/Book/folder.yaml"),
        "order:\n  - c.md\n  - a.md\n  - Part\n  - b.md\n"
    );
    assert!(matches!(
        project.rename(a, "B"),
        Err(OperationError::Exists)
    ));

    let part = "Publications/Book/Part";
    let new = new_paths(project.rename(part, "Part?").unwrap());
    assert_eq!(new, [part]);
    assert_eq!(shown(&project, BOOK), ["c", "a", "Part?", "b"]);
    new_paths(project.rename(part, "One").unwrap());
    assert_eq!(shown(&project, BOOK), ["c", "a", "One", "b"]);
    assert_eq!(
        text(&project, "Publications/Book/One/folder.yaml"),
        "order:\n  - x.md\n"
    );
}

#[test]
fn leaves_the_titles_of_other_programs_alone() {
    let temp = Temp::new();
    let project = book(&temp);
    let old = "---\ntitle: \"The lighthouse: 1\"\n---\ntext\n";
    put_file(&project, "Research/1.md", old);
    let new = new_paths(project.rename("Research/1.md", "3").unwrap());
    assert_eq!(text(&project, &new[0]), old);
    assert_eq!(shown(&project, "Research"), ["2", "3"]);
    // Here it would become the name.
    new_paths(project.rename(&new[0], "The lighthouse - 1").unwrap());
    assert_eq!(shown(&project, "Research"), ["2", "The lighthouse - 1"]);
}

#[test]
fn moves_items_together() {
    let temp = Temp::new();
    let project = book(&temp);
    let at = |name: &str| Place::After(name.to_owned());
    let (a, b, c) = (
        "Publications/Book/a.md",
        "Publications/Book/b.md",
        "Publications/Book/c.md",
    );
    new_paths(
        project
            .move_items(&[a, c], BOOK, Some(&at("b.md")))
            .unwrap(),
    );
    assert_eq!(shown(&project, BOOK), ["Part", "b", "a", "c"]);
    // Behind one of themselves.
    new_paths(
        project
            .move_items(&[c, a], BOOK, Some(&at("a.md")))
            .unwrap(),
    );
    assert_eq!(shown(&project, BOOK), ["Part", "b", "c", "a"]);
    let part = "Publications/Book/Part";
    let inner = "Publications/Book/Part/x.md";
    let new = project.move_items(&[part, inner, b], "Research", None);
    assert_eq!(new_paths(new.unwrap()), ["Research/Part", "Research/b.md"]);
    assert_eq!(shown(&project, "Research"), ["Part", "1", "2", "b"]);
    assert_eq!(shown(&project, BOOK), ["c", "a"]);
    // A place where names decide makes the order the user's own.
    let two = "Research/2.md";
    new_paths(
        project
            .move_items(&[two], "Research", Some(&Place::First))
            .unwrap(),
    );
    assert_eq!(shown(&project, "Research"), ["2", "Part", "1", "b"]);
    project.sort_by_name("Research").unwrap();
    assert_eq!(shown(&project, "Research"), ["Part", "1", "2", "b"]);
    assert!(!project.root().join("Research/folder.yaml").exists());
    project.sort_by_name(BOOK).unwrap();
    assert_eq!(shown(&project, BOOK), ["a", "c"]);
}

#[test]
fn a_taken_name_gets_a_number() {
    let temp = Temp::new();
    let files = [
        "Research/x/map.png",
        "Research/y/map.png",
        "Research/map.png",
    ];
    let project = temp.project(&files);
    for folder in ["Research/x", "Research/y"] {
        put_file(
            &project,
            &format!("{folder}/Who.md"),
            "---\ntitle: Who?\n---\n",
        );
    }
    let moved = project.move_items(
        &[files[0], files[1], "Research/x/Who.md", "Research/y/Who.md"],
        "Research",
        None,
    );
    assert_eq!(
        new_paths(moved.unwrap()),
        [
            "Research/map 2.png",
            "Research/map 3.png",
            "Research/Who.md",
            "Research/Who 2.md"
        ]
    );
    assert_eq!(
        text(&project, "Research/map.png"),
        "text of Research/map.png\n"
    );
    assert_eq!(
        shown(&project, "Research"),
        [
            "x",
            "y",
            "map 2.png",
            "map 3.png",
            "map.png",
            "Who?",
            "Who? 2"
        ]
    );
}

#[test]
fn the_archive_gives_back() {
    let temp = Temp::new();
    let project = book(&temp);
    let (a, c) = ("Publications/Book/a.md", "Publications/Book/c.md");
    let part = "Publications/Book/Part";
    new_paths(project.archive(&[c, a, part]).unwrap());
    assert_eq!(shown(&project, BOOK), ["b"]);
    assert_eq!(shown(&project, "Archive"), ["Part", "a", "c"]);
    assert_eq!(
        text(&project, "Archive/folder.yaml"),
        "archived:\n  - name: c.md\n    from: \"Publications/Book\"\n  \
         - name: a.md\n    from: \"Publications/Book\"\n    after: c.md\n  \
         - name: Part\n    from: \"Publications/Book\"\n    after: a.md\n"
    );
    // Names may change on either side.
    new_paths(project.rename("Archive/a.md", "A2").unwrap());
    new_paths(project.rename(BOOK, "Novel").unwrap());
    let done = project.restore(&["Archive/Part"]);
    assert_eq!(new_paths(done), ["Publications/Novel/Part"]);
    let done = project.restore(&["Archive/A2.md", "Archive/c.md"]);
    new_paths(done);
    assert_eq!(
        shown(&project, "Publications/Novel"),
        ["c", "A2", "Part", "b"]
    );
    assert_eq!(shown(&project, "Archive"), Vec::<String>::new());
    assert!(!project.root().join("Archive/folder.yaml").exists());

    put_file(&project, "Archive/own.md", "");
    let failed = project.restore(&["Archive/own.md"]).failed.unwrap();
    assert!(matches!(failed.1, OperationError::NoOrigin));
    new_paths(project.archive(&["Research/1.md"]).unwrap());
    fs::remove_dir_all(project.root().join("Research")).unwrap();
    new_paths(project.restore(&["Archive/1.md"]));
    assert_eq!(shown(&project, "Research"), ["1"]);
}

#[test]
fn refuses_what_would_do_harm() {
    let temp = Temp::new();
    let project = book(&temp);
    let refused = |path: &str| project.item(path).unwrap_err();
    for path in ["", "Publications", "Compendium/characters/Major"] {
        assert!(matches!(refused(path), OperationError::Fixed), "{path}");
    }
    for path in [
        "../P/lexi.yaml",
        "Research/../lexi.yaml",
        "/etc",
        "Research//1.md",
        "Research/./1.md",
        ".lexi",
        "lexi.yaml",
        "Publications/Book/folder.yaml",
    ] {
        assert!(
            matches!(refused(path), OperationError::NotInProject),
            "{path}"
        );
    }
    let part = "Publications/Book/Part";
    assert!(matches!(
        project.move_items(&["Publications/Book"], part, None),
        Err(OperationError::IntoItself)
    ));
    assert!(matches!(
        project.move_items(&[part], "Research/1.md", None),
        Err(OperationError::NotAFolder)
    ));
    // One that is not there: nothing is moved.
    assert!(matches!(
        project.move_items(&["Research/1.md", "Research/no.md"], BOOK, None),
        Err(OperationError::File(FileError::Missing))
    ));
    assert_eq!(shown(&project, "Research"), ["1", "2"]);
}

#[test]
fn works_around_a_damaged_order() {
    let temp = Temp::new();
    let project = book(&temp);
    let damaged = "order: c.md\n";
    put_file(&project, "Publications/Book/folder.yaml", damaged);
    let a = "Publications/Book/a.md";
    let done = project.rename(a, "z").unwrap();
    assert_eq!(done.notices, [Notice::Order(BOOK.to_owned())]);
    assert_eq!(shown(&project, BOOK), ["Part", "b", "c", "z"]);
    let c = "Publications/Book/c.md";
    let reordered = project.move_items(&[c], BOOK, Some(&Place::First));
    assert!(matches!(reordered, Err(OperationError::Damaged)));
    assert_eq!(text(&project, "Publications/Book/folder.yaml"), damaged);
    // Without a record the Archive could not give it back.
    put_file(&project, "Archive/folder.yaml", "archived: x\n");
    assert!(matches!(
        project.archive(&[c]),
        Err(OperationError::Damaged)
    ));
    assert_eq!(shown(&project, "Archive"), Vec::<String>::new());
}

#[cfg(unix)]
#[test]
fn does_not_go_through_links() {
    let temp = Temp::new();
    let project = book(&temp);
    let outside = temp.0.join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("o.md"), "o").unwrap();
    std::os::unix::fs::symlink(&outside, project.root().join("Research/link")).unwrap();
    assert!(matches!(
        project.item("Research/link/o.md"),
        Err(OperationError::NotInProject)
    ));
    let into = project.move_items(&["Research/1.md"], "Research/link", None);
    assert!(matches!(into, Err(OperationError::NotAFolder)));
    // The link itself can be moved.
    new_paths(project.move_items(&["Research/link"], BOOK, None).unwrap());
    assert_eq!(fs::read_to_string(outside.join("o.md")).unwrap(), "o");
    assert!(project.root().join(BOOK).join("link").is_symlink());
}

/// The real recycle bin. The test takes its file out again.
#[test]
fn deletes_into_the_recycle_bin() {
    let temp = Temp::new();
    let name = format!("lexi-test-{}.md", std::process::id());
    let path = format!("Research/{name}");
    let project = temp.project(&[&path]);
    let done = project.delete(&[&path]).unwrap();
    assert!(done.failed.is_none(), "{done:?}");
    assert!(!project.root().join(&path).exists());
    let is_ours = |i: &trash::TrashItem| i.name.to_string_lossy().starts_with("lexi-test-");
    let items = trash::os_limited::list().unwrap();
    let ours: Vec<_> = items
        .into_iter()
        .filter(|i| is_ours(i) && name.starts_with(&*i.name.to_string_lossy().replace(".md", "")))
        .collect();
    assert_eq!(ours.len(), 1);
    trash::os_limited::purge_all(ours).unwrap();
}

// Any series of operations, stopped anywhere

#[derive(Clone, Debug)]
enum Op {
    File(usize, &'static str, usize),
    Folder(usize, &'static str, usize),
    Rename(usize, &'static str),
    Move(Vec<usize>, usize, Option<usize>),
    Archive(Vec<usize>),
    Restore(Vec<usize>),
    Delete(Vec<usize>),
    Sort(usize),
}

fn op() -> impl Strategy<Value = Op> {
    let name = || {
        prop::sample::select(vec![
            "a",
            "B",
            "b",
            "Who?",
            "Who",
            "n: 1",
            "x.md",
            "folder.yaml",
        ])
    };
    let some = || prop::collection::vec(any::<usize>(), 1..4);
    let any = any::<usize>;
    prop_oneof![
        1 => (any(), name(), any()).prop_map(|(f, n, p)| Op::File(f, n, p)),
        1 => (any(), name(), any()).prop_map(|(f, n, p)| Op::Folder(f, n, p)),
        3 => (any(), name()).prop_map(|(i, n)| Op::Rename(i, n)),
        5 => (some(), any(), prop::option::of(any())).prop_map(|(i, f, p)| Op::Move(i, f, p)),
        2 => some().prop_map(Op::Archive),
        2 => some().prop_map(Op::Restore),
        1 => some().prop_map(Op::Delete),
        1 => any().prop_map(Op::Sort),
    ]
}

/// The tree, as the names shown in each folder and the text of each file.
#[derive(Default)]
struct Seen {
    items: Vec<String>,
    folders: BTreeMap<String, Vec<String>>,
    texts: Vec<String>,
}

impl Seen {
    fn new(project: &Project) -> Self {
        let mut seen = Self::default();
        seen.add(project, "", &project.tree());
        seen.texts.sort();
        seen
    }

    fn add(&mut self, project: &Project, path: &str, folder: &Folder) {
        let names = folder.items.iter().map(|i| i.name.clone()).collect();
        self.folders.insert(path.to_owned(), names);
        assert_eq!(folder.problems, [], "{path}");
        for item in &folder.items {
            if !item.fixed {
                self.items.push(item.path.clone());
            }
            match &item.content {
                Content::Folder(inside) => self.add(project, &item.path, inside),
                _ => self.texts.extend(body(&text(project, &item.path))),
            }
        }
    }

    fn folder(&self, i: usize) -> &str {
        self.folders.keys().nth(i % self.folders.len()).unwrap()
    }

    fn pick(&self, indices: &[usize]) -> Vec<&str> {
        let count = self.items.len().max(1);
        let picked = indices.iter().filter_map(|i| self.items.get(i % count));
        picked.map(String::as_str).collect()
    }

    fn place(&self, folder: &str, i: usize) -> Place {
        let names = &self.folders[folder];
        match i % (names.len() + 1) {
            0 => Place::First,
            i => Place::After(names[i - 1].clone()),
        }
    }
}

/// The text that tells a file from the others.
fn body(text: &str) -> Option<String> {
    let line = text.lines().find(|l| l.starts_with("text of "));
    line.map(str::to_owned)
}

/// What the operation works on: the paths, before it starts.
fn picked(seen: &Seen, op: &Op) -> Vec<String> {
    let picked = match op {
        Op::Rename(i, _) => seen.pick(&[*i]),
        Op::Move(items, ..) | Op::Archive(items) | Op::Delete(items) => seen.pick(items),
        Op::Restore(items) => {
            let archived = &seen.folders["Archive"];
            let count = archived.len().max(1);
            let names = items.iter().filter_map(|i| archived.get(i % count));
            return names.map(|n| format!("Archive/{n}")).collect();
        }
        Op::File(..) | Op::Folder(..) | Op::Sort(_) => Vec::new(),
    };
    picked.into_iter().map(str::to_owned).collect()
}

fn run(project: &Project, seen: &Seen, op: &Op, picked: &[String], bin: &Path) -> Result<Done> {
    let picked: Vec<&str> = picked.iter().map(String::as_str).collect();
    match op {
        Op::File(f, name, p) => {
            let folder = seen.folder(*f);
            project.create_file(folder, name, Some(&seen.place(folder, *p)))
        }
        Op::Folder(f, name, p) => {
            let folder = seen.folder(*f);
            project.create_folder(folder, name, Some(&seen.place(folder, *p)))
        }
        Op::Rename(_, name) => match picked.first() {
            Some(path) => project.rename(path, name),
            None => Ok(Done::default()),
        },
        Op::Move(_, f, p) => {
            let folder = seen.folder(*f);
            let place = p.map(|p| seen.place(folder, p));
            project.move_items(&picked, folder, place.as_ref())
        }
        Op::Archive(_) => project.archive(&picked),
        Op::Restore(_) => Ok(project.restore(&picked)),
        Op::Delete(_) => project.delete_with(&picked, |path| {
            let count = fs::read_dir(bin)?.count();
            Ok(file::rename(path, &bin.join(count.to_string()))?)
        }),
        Op::Sort(f) => {
            project.sort_by_name(seen.folder(*f))?;
            Ok(Done::default())
        }
    }
}

/// The texts of all files under a folder, wherever they are.
fn texts_in(folder: &Path, out: &mut Vec<String>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            texts_in(&path, out);
        } else {
            out.extend(body(&fs::read_to_string(&path).unwrap()));
        }
    }
}

fn check(ops: &[(Op, Option<u32>)]) -> Result<(), TestCaseError> {
    let temp = Temp::new();
    let project = book(&temp);
    let bin = temp.0.join("bin");
    let all = Seen::new(&project).texts;
    for (op, stop) in ops {
        let before = Seen::new(&project);
        let picked = picked(&before, op);
        let result = stopped(*stop, || run(&project, &before, op, &picked, &bin));
        if let Some(Ok(done)) = result {
            prop_assert_eq!(&done.notices, &[], "{:?}", op);
            if let Some((_, e)) = &done.failed {
                prop_assert!(matches!(e, OperationError::NoOrigin), "{:?}: {}", op, e);
            }
        }
        let after = Seen::new(&project);

        // Every file is there once, with its text, and is shown.
        let mut there = after.texts.clone();
        texts_in(&bin, &mut there);
        there.sort();
        prop_assert_eq!(&there, &all, "{:?} {:?}", op, stop);

        // Whatever was not picked is in the same order as before.
        if matches!(op, Op::Sort(_)) {
            continue;
        }
        for (folder, names) in &before.folders {
            let Some(now) = after.folders.get(folder) else {
                continue;
            };
            let others: Vec<_> = names
                .iter()
                .filter(|n| now.contains(n))
                .filter(|n| !picked.contains(&inside(folder, n)))
                .collect();
            let now: Vec<_> = now.iter().filter(|n| others.contains(n)).collect();
            prop_assert_eq!(now, others, "{:?} in {}", op, folder);
        }
    }
    Ok(())
}

fn ops() -> impl Strategy<Value = Vec<(Op, Option<u32>)>> {
    prop::collection::vec((op(), prop::option::of(0u32..7)), 1..12)
}

// No file is lost and the others keep their order. In three parts, which run at the
// same time.
proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    #[test]
    fn no_file_is_lost_1(ops in ops()) { check(&ops)?; }

    #[test]
    fn no_file_is_lost_2(ops in ops()) { check(&ops)?; }

    #[test]
    fn no_file_is_lost_3(ops in ops()) { check(&ops)?; }
}
