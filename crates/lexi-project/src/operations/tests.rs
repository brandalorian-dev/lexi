use std::cell::Cell;
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::atomic::{AtomicU32, Ordering};

use lexi_core::Metadata;
use lexi_core::metadata::Bond;
use proptest::prelude::*;

use super::*;
use crate::index::{Index, listed};
use crate::project::{Content, ProjectError};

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
pub(super) fn stopped<T>(after: Option<u32>, operation: impl FnOnce() -> T) -> Option<T> {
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
pub(super) struct Temp(PathBuf);

impl Temp {
    pub(super) fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("lexi-ops-{}-{n}", std::process::id()));
        fs::create_dir_all(path.join("bin")).unwrap();
        Self(path)
    }

    /// A project with these files in it, in this order where the user decides it.
    pub(super) fn project(&self, files: &[&str]) -> Project {
        let (project, _) = Project::create(&self.0, "P", None).unwrap();
        for file in files {
            put_file(&project, file, &format!("text of {file}\n"));
            let mut path = String::new();
            for name in file.split('/') {
                if project.in_publications(&path) {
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

pub(super) fn put_file(project: &Project, path: &str, text: &str) {
    let path = project.root().join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

pub(super) fn text(project: &Project, path: &str) -> String {
    fs::read_to_string(project.root().join(path)).unwrap()
}

fn shown(project: &Project, folder: &str) -> Vec<String> {
    let items = project.list(folder).items;
    items.iter().map(|i| i.shown_name().to_owned()).collect()
}

/// The new paths of an operation that worked without anything to report.
pub(super) fn new_paths(done: Done) -> Vec<String> {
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

/// Whatever is damaged in it, and whatever would be written.
#[test]
fn writes_nothing_to_a_damaged_folder_file() {
    let temp = Temp::new();
    let project = book(&temp);
    let c = "Publications/Book/c.md";
    for damaged in ["order:\n from: ", "order: c.md\n", "title: a\ntitle: b\n"] {
        // The record of where an item came from.
        put_file(&project, "Archive/folder.yaml", damaged);
        let archived = project.archive(&[c]);
        assert!(
            matches!(archived, Err(OperationError::Damaged)),
            "{damaged}"
        );
        assert_eq!(shown(&project, "Archive"), Vec::<String>::new());
        assert_eq!(text(&project, "Archive/folder.yaml"), damaged);

        // Whether the order is the user's. Without an order there is nothing to change.
        put_file(&project, "Research/folder.yaml", damaged);
        let sorted = project.sort_by_name("Research");
        assert_eq!(sorted.is_err(), damaged.starts_with("order"), "{damaged}");
        assert_eq!(text(&project, "Research/folder.yaml"), damaged);

        // The full name of a folder. It is renamed, and Lexi says what is not kept.
        put_file(&project, "Research/Old/folder.yaml", damaged);
        let renamed = project.rename("Research/Old", "Who?").unwrap();
        let title = Notice::Title("Research/Who".to_owned());
        assert!(renamed.notices.contains(&title), "{damaged}");
        assert_eq!(text(&project, "Research/Who/folder.yaml"), damaged);
        // Without one there is nothing to say.
        let renamed = project.rename("Research/Who", "Old").unwrap();
        let is_title = |n: &Notice| matches!(n, Notice::Title(_));
        assert!(!renamed.notices.iter().any(is_title), "{damaged}");
    }
}

/// The Archive's file is damaged, but says where its items came from.
#[test]
fn says_when_the_records_of_the_archive_cannot_be_kept() {
    let temp = Temp::new();
    let project = book(&temp);
    let c = "Publications/Book/c.md";
    new_paths(project.archive(&[c]).unwrap());
    let good = text(&project, "Archive/folder.yaml");
    let bad = format!("order: x\n{good}");
    let damage = || put_file(&project, "Archive/folder.yaml", &bad);
    let unchanged = || assert_eq!(text(&project, "Archive/folder.yaml"), bad);

    // Where it came from has another name, and undoing that is not held up.
    damage();
    let renamed = project.rename(BOOK, "Novel").unwrap();
    assert_eq!(renamed.notices, [Notice::Records]);
    let back = project.undo(&renamed.undo.unwrap()).unwrap();
    assert_eq!(back.notices, []);
    unchanged();
    // The same if it is damaged only after that.
    put_file(&project, "Archive/folder.yaml", &good);
    let renamed = project.rename(BOOK, "Novel").unwrap();
    assert_eq!(renamed.notices, []);
    let now = format!("order: x\n{}", text(&project, "Archive/folder.yaml"));
    put_file(&project, "Archive/folder.yaml", &now);
    let back = project.undo(&renamed.undo.unwrap()).unwrap();
    assert_eq!(back.notices, [Notice::Records]);
    assert!(project.root().join(BOOK).is_dir());
    assert_eq!(text(&project, "Archive/folder.yaml"), now);
    damage();
    let renamed = project.rename("Archive/c.md", "d").unwrap();
    assert!(renamed.notices.contains(&Notice::Records));
    project.undo(&renamed.undo.unwrap()).unwrap();
    // What has nothing to do with the records says nothing.
    assert_eq!(project.rename("Research/1.md", "3").unwrap().notices, []);

    // Restored, but still in the records: a new item of that name would come from there.
    let restored = project.restore(&["Archive/c.md"]);
    assert_eq!(restored.moved, [("Archive/c.md".to_owned(), c.to_owned())]);
    assert!(restored.notices.contains(&Notice::Records));
    let made = project.create_file("Archive", "c", None).unwrap();
    assert!(made.notices.contains(&Notice::Records));
    unchanged();
    fs::remove_file(project.root().join("Archive/c.md")).unwrap();

    // Undoing a restore would put it into the Archive without a record.
    put_file(&project, "Archive/folder.yaml", "");
    new_paths(project.archive(&[c]).unwrap());
    let restored = project.restore(&["Archive/c.md"]);
    put_file(&project, "Archive/folder.yaml", "order: x\n");
    let undone = project.undo(&restored.undo.unwrap());
    assert!(matches!(undone, Err(OperationError::Damaged)));
    assert!(project.root().join(c).is_file());

    // Records that cannot be read are not worth a notice each time.
    put_file(&project, "Archive/folder.yaml", "archived: x\n");
    assert_eq!(project.rename(BOOK, "Novel").unwrap().notices, []);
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

// Found by the code review of step 2

fn titled(title: &str) -> String {
    format!("---\ntitle: \"{title}\"\n---\n")
}

#[test]
fn restores_the_name_and_place_from_before_the_number() {
    let temp = Temp::new();
    let project = temp.project(&[
        "Publications/A/1.md",
        "Publications/A/Who.md",
        "Publications/A/Wait.md",
        "Publications/B/1.md",
        "Publications/B/Who.md",
        "Publications/B/Wait.md",
        "Publications/B/4.md",
    ]);
    for book in ["A", "B"] {
        for (file, title) in [("Who", "Who?"), ("Wait", "Wait...")] {
            let path = format!("Publications/{book}/{file}.md");
            put_file(&project, &path, &titled(title));
        }
    }
    let b = "Publications/B";
    let all = |book: &str| ["1", "Who", "Wait"].map(|n| format!("Publications/{book}/{n}.md"));
    for book in ["A", "B"] {
        let paths = all(book);
        let paths = paths.each_ref().map(String::as_str);
        new_paths(project.archive(&paths).unwrap());
    }
    // A full name gets the number too, also where its last dots were not on disk.
    assert_eq!(
        shown(&project, "Archive"),
        ["1", "1 2", "Wait...", "Wait... 2", "Who?", "Who? 2"]
    );
    let numbered = ["Archive/1 2.md", "Archive/Who 2.md", "Archive/Wait... 2.md"];
    assert_eq!(new_paths(project.restore(&numbered)), all("B"));
    assert_eq!(shown(&project, b), ["1", "Who?", "Wait...", "4"]);
    assert_eq!(text(&project, "Publications/B/Who.md"), titled("Who?"));

    // The name is taken there by now, and those behind it still find it.
    let paths = all("B");
    new_paths(
        project
            .archive(&paths.each_ref().map(String::as_str))
            .unwrap(),
    );
    new_paths(project.create_file(b, "1", Some(&Place::Last)).unwrap());
    new_paths(project.restore(&["Archive/1 2.md"]));
    new_paths(project.restore(&["Archive/Who 2.md"]));
    new_paths(project.rename("Archive/Wait... 2.md", "Hush 7").unwrap());
    new_paths(project.restore(&["Archive/Hush 7.md"]));
    assert_eq!(shown(&project, b), ["1 2", "Who?", "Hush 7", "4", "1"]);
}

#[test]
fn the_archive_does_not_mix_up_items() {
    let temp = Temp::new();
    let project = book(&temp);
    let (a, b) = ("Publications/Book/a.md", "Research/1.md");
    new_paths(project.archive(&[a, b]).unwrap());
    fs::remove_file(project.root().join("Archive/a.md")).unwrap();
    new_paths(project.rename("Archive/1.md", "A").unwrap());
    let done = project.restore(&["Archive/A.md"]);
    assert_eq!(new_paths(done), ["Research/A.md"]);

    new_paths(project.archive(&["Publications/Book/b.md"]).unwrap());
    fs::remove_file(project.root().join("Archive/b.md")).unwrap();
    new_paths(project.create_file("Archive", "b", None).unwrap());
    let failed = project.restore(&["Archive/b.md"]).failed.unwrap();
    assert!(matches!(failed.1, OperationError::NoOrigin));

    // The folder it came from is in the item itself by now.
    let part = "Publications/Book/Part";
    new_paths(project.archive(&[part]).unwrap());
    let moved = project.move_items(&[BOOK], "Archive/Part", None);
    new_paths(moved.unwrap());
    let failed = project.restore(&["Archive/Part"]).failed.unwrap();
    assert!(matches!(failed.1, OperationError::NoOrigin));

    // A record that was changed by hand leads nowhere else.
    put_file(&project, "Archive/x.md", "x");
    let record = "archived:\n  - name: x.md\n    from: Research\n    was: ../../x.md\n";
    put_file(&project, "Archive/folder.yaml", record);
    assert_eq!(
        new_paths(project.restore(&["Archive/x.md"])),
        ["Research/x.md"]
    );
}

/// A record of the Archive can hold any text, and restoring one item reads them all.
/// Where a project could name another computer, Windows would sign the user in there.
#[test]
fn does_not_look_outside_the_project() {
    let temp = Temp::new();
    let project = book(&temp);
    let outside = Temp::new();
    fs::create_dir_all(outside.0.join("folder")).unwrap();
    let outside = outside.0.join("folder");
    for folder in [
        outside.to_str().unwrap(),
        "..",
        "Research/../..",
        r"\\localhost\none\x",
        "//localhost/none/x",
        "C:/",
    ] {
        assert!(project.order_of(folder).is_none(), "{folder}");
    }
    // A fixed folder counts as there, also when it is missing.
    fs::remove_dir_all(project.root().join("Archive")).unwrap();
    for folder in ["Archive", "Research", BOOK, ""] {
        assert!(project.order_of(folder).is_some(), "{folder}");
    }
}

#[test]
fn works_with_long_paths() {
    let temp = Temp::new();
    let part = "A part with a name that is quite long, as some are ".repeat(3);
    let folder = format!("Publications/{0}/{0}", part.trim());
    let path = format!("{folder}/a.md");
    let project = temp.project(&[&path]);
    assert!(project.root().join(&path).as_os_str().len() > 300);
    let new = new_paths(project.rename(&path, "b").unwrap());
    let new = new_paths(project.archive(&[&new[0]]).unwrap());
    let new = new_paths(project.restore(&[&new[0]]));
    assert_eq!(new, [format!("{folder}/b.md")]);
    assert_eq!(text(&project, &new[0]), format!("text of {path}\n"));
}

#[cfg(unix)]
#[test]
fn a_link_does_not_change_what_it_leads_to() {
    let temp = Temp::new();
    let project = temp.project(&["Research/x/y.md", "Publications/Book/Who.md"]);
    let chapter = "Publications/Book/Who.md";
    put_file(&project, chapter, &titled("Who?"));
    let link = project.root().join("Research/x/Who.md");
    std::os::unix::fs::symlink(project.root().join(chapter), &link).unwrap();
    put_file(&project, "Research/Who.md", "");
    let done = project.move_items(&["Research/x/Who.md"], "Research", None);
    let done = done.unwrap();
    assert_eq!(done.moved[0].1, "Research/Who 2.md");
    let notice = |path: &str| [Notice::Title(path.to_owned())];
    assert_eq!(done.notices, notice("Research/Who 2.md"));
    let done = project.rename("Research/Who 2.md", "What?").unwrap();
    assert_eq!(done.notices, notice("Research/What.md"));
    new_paths(project.rename("Research/What.md", "Plain").unwrap());
    assert_eq!(text(&project, chapter), titled("Who?"));
}

#[test]
fn a_deleted_name_in_other_case_moves_nothing() {
    let temp = Temp::new();
    let files = ["Storm.md", "b.md", "c.md"].map(|n| format!("Publications/Book/{n}"));
    let project = temp.project(&files.each_ref().map(String::as_str));
    fs::remove_file(project.root().join(&files[0])).unwrap();
    new_paths(project.create_file(BOOK, "storm", None).unwrap());
    new_paths(project.create_file(BOOK, "d", None).unwrap());
    assert_eq!(shown(&project, BOOK), ["b", "c", "storm", "d"]);
}

#[test]
fn places_next_to_fixed_folders_and_what_is_there() {
    let temp = Temp::new();
    let project = temp.project(&["a.md", "b.md", "c.md", "Research/x/1.md"]);
    let behind = Place::After("Archive".to_owned());
    new_paths(project.move_items(&["c.md"], "", Some(&behind)).unwrap());
    assert_eq!(shown(&project, "")[4..], ["c", "a", "b"]);
    // Without a place, only what comes from elsewhere is put last.
    let moved = project.move_items(&["c.md", "Research/x/1.md"], "", None);
    new_paths(moved.unwrap());
    assert_eq!(shown(&project, "")[4..], ["c", "a", "b", "1"]);
}

#[test]
fn only_the_fixed_folders_are_fixed() {
    let temp = Temp::new();
    let project = temp.project(&["Old/a.md"]);
    let root = project.root().to_owned();
    // Missing on disk, but shown.
    fs::remove_dir(root.join("Archive")).unwrap();
    for name in ["Archive", "archive"] {
        let renamed = project.rename("Old", name);
        assert!(matches!(renamed, Err(OperationError::Exists)));
        let made = project.create_folder("", name, None);
        assert!(matches!(made, Err(OperationError::Exists)));
    }
    put_file(&project, "Old/Archive", "");
    let moved = project.move_items(&["Old/Archive"], "", None);
    assert_eq!(new_paths(moved.unwrap()), ["Archive 2"]);
    // A file has taken the name.
    fs::remove_dir_all(root.join("Research")).unwrap();
    put_file(&project, "Research", "");
    new_paths(project.rename("Research", "Old notes").unwrap());
    assert!(matches!(
        project.item("Research"),
        Err(OperationError::Fixed)
    ));
    // A second folder, where the drive tells them apart.
    if fs::create_dir(root.join("compendium")).is_ok() {
        new_paths(project.rename("compendium", "Mine").unwrap());
        assert!(root.join("Compendium").is_dir());
    }
}

#[test]
fn a_long_name_keeps_its_ending() {
    let temp = Temp::new();
    let project = temp.project(&["Research/map.png", "Research/x/y.md"]);
    let caption = "\u{5d50}".repeat(70);
    let done = project.rename("Research/map.png", &format!("{caption}.png"));
    let done = done.unwrap();
    let new = &done.moved[0].1;
    assert_eq!(*new, format!("Research/{}.png", "\u{5d50}".repeat(66)));
    assert_eq!(done.notices, [Notice::Title(new.clone())]);
    let new = new_paths(project.rename(new, "Mr. Smith's map.jpg").unwrap());
    assert_eq!(new, ["Research/Mr. Smith's map.jpg"]);
    // Lexi's own name is not given away, and the user hears that it is another.
    let done = project.rename(&new[0], "folder.yaml").unwrap();
    let new = "Research/_folder.yaml".to_owned();
    assert_eq!(done.moved[0].1, new);
    assert_eq!(done.notices, [Notice::Title(new)]);

    // A full name that is too long for a number.
    let long = format!("{}?", "word ".repeat(50));
    for folder in ["Research", "Research/x"] {
        project.create_file(folder, &long, None).unwrap();
    }
    let name = disk_name(&long);
    let moved = project.move_items(&[&format!("Research/x/{name}.md")], "Research", None);
    let moved = moved.unwrap();
    assert_eq!(moved.moved[0].1, format!("Research/{name} 2.md"));
    assert_eq!(moved.notices, [Notice::Title(moved.moved[0].1.clone())]);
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

// Undoing

/// Does something, undoes it and finds everything as it was, to the letter.
fn undone(project: &Project, operation: impl FnOnce() -> Done) -> Vec<(String, String)> {
    let before = contents(project.root());
    let done = operation();
    assert_ne!(contents(project.root()), before);
    let undo = done.undo.expect("something to undo");
    let done = project.undo(&undo).unwrap();
    assert!(done.failed.is_none() && done.undo.is_none(), "{done:?}");
    assert_eq!(done.notices, []);
    assert_eq!(contents(project.root()), before);
    done.moved
}

#[test]
fn undoes_the_last_operation() {
    let temp = Temp::new();
    let project = book(&temp);
    let [a, b, c] = ["a", "b", "c"].map(|n| format!("{BOOK}/{n}.md"));
    let part = "Publications/Book/Part";
    let back = undone(&project, || project.rename(&a, "Who?").unwrap());
    assert_eq!(back, [(format!("{BOOK}/Who.md"), a.clone())]);
    undone(&project, || project.rename(part, "Part 1: War").unwrap());
    let to_top = Some(&Place::First);
    undone(&project, || {
        project.move_items(&[&b], BOOK, to_top).unwrap()
    });
    undone(&project, || project.sort_by_name(BOOK).unwrap());
    undone(&project, || project.archive(&[&c, part]).unwrap());
    // Names decide the order there, until something gets a place.
    let into = undone(&project, || {
        let items = [c.as_str(), "Research/2.md"];
        project.move_items(&items, "Research", to_top).unwrap()
    });
    assert_eq!(into[0], ("Research/c.md".to_owned(), c.clone()));
    // Nothing has changed, so there is nothing to undo.
    assert_eq!(project.rename(&a, "a").unwrap().undo, None);
    assert_eq!(project.move_items(&[&a], BOOK, None).unwrap().undo, None);
    assert_eq!(project.sort_by_name("Research").unwrap().undo, None);
}

#[test]
fn a_project_has_kinds_of_relationships() {
    let temp = Temp::new();
    let project = temp.project(&[]);
    let before = text(&project, "lexi.yaml");
    let ready_made = project.relationships().len();
    project
        .add_relationship(" guards ", Some("guarded by"))
        .unwrap();
    project
        .add_relationship("watches over", Some("Watches over"))
        .unwrap();
    let kinds = project.relationships();
    let shown = kinds
        .iter()
        .filter(|k| k.heading.is_none() && k.between.is_empty());
    let shown = shown.filter(|k| k.name != "related to");
    let shown: Vec<_> = shown.map(|k| (&*k.name, k.other.as_deref())).collect();
    assert_eq!(
        shown,
        [("guards", Some("guarded by")), ("watches over", None)]
    );
    assert!(text(&project, "lexi.yaml").starts_with(&before));
    let exists = |name, other| {
        let added = project.add_relationship(name, other);
        matches!(added, Err(ProjectError::Exists))
    };
    assert!(
        exists("Child of", None) && exists("Guarded by", None) && exists("watches", Some("guards"))
    );
    assert!(project.add_relationship(" ", None).is_err());
    put_file(&project, "lexi.yaml", "relationships: a\n");
    let added = project.add_relationship("watches", None);
    assert!(matches!(added, Err(ProjectError::Damaged)));
    assert_eq!(project.relationships().len(), ready_made);
}

#[test]
fn knows_what_entries_use() {
    let temp = Temp::new();
    let files = ["Characters/a", "Characters/b", "Settings/c"];
    let files = files.map(|f| format!("Compendium/{f}.md"));
    let project = temp.project(&files.each_ref().map(|f| &**f));
    let header = |names: &str, fields: &str| format!("---\nnames:\n{names}fields:\n{fields}---\n");
    let name = |kind: &str| format!("  - name: x\n    kind: {kind}\n");
    put_file(
        &project,
        &files[0],
        &header(&name("alias"), "  Age: 1\n  Role: a\n"),
    );
    put_file(&project, &files[1], &header(&name("title"), "  Role: b\n"));
    put_file(&project, &files[2], &header(&name("title"), "  Mood: b\n"));
    let mut index = Index::new(project.root());
    index.update(listed(&project.tree()));
    let used = index.used_for("Compendium/Characters/Minor/new.md");
    assert_eq!(used.name_kinds, ["title", "alias"]);
    assert_eq!(used.fields, ["Role", "Age"]);
    let values = |name: &str| used.values.iter().find(|(n, _)| n == name).unwrap();
    assert_eq!(values("Role").1, ["a", "b"]);
    assert_eq!(values("Age").1, ["1"]);
    assert!(!used.family_first);
    // Its own do not count.
    assert_eq!(index.used_for(&files[0]).fields, ["Role"]);
}

#[test]
fn a_new_character_has_the_parts_of_its_name() {
    use lexi_core::metadata::Name;

    let temp = Temp::new();
    let project = temp.project(&[]);
    let part = |name: Option<&str>, kind: &str| Name {
        name: name.map(str::to_owned),
        kind: Some(kind.to_owned()),
        ..Name::default()
    };
    let parts = [
        part(None, "full name"),
        part(Some("Mara"), "given name"),
        part(Some("Voss?"), "family name"),
    ];
    let made = |folder: &str, name: &str| {
        let done = project.create_named(folder, name, None, &parts).unwrap();
        text(&project, &new_paths(done)[0])
    };
    let names = "names:\n  - kind: full name\n  - name: Mara\n    kind: given name\n  - name: \"Voss?\"\n    kind: family name\n";
    let major = made("Compendium/Characters/Major", "Mara Voss?");
    assert_eq!(major, format!("---\n{names}title: \"Mara Voss?\"\n---\n"));
    assert_eq!(
        made("Compendium/Characters/Minor", "Mara Voss"),
        format!("---\n{names}---\n")
    );
    // No other file has such parts, and no page starts with anything.
    for folder in [
        "Compendium/Settings/Places",
        "Compendium/Systems",
        "Research",
    ] {
        assert_eq!(made(folder, "Port Merrow"), "");
    }
    let done = project.create_file("Compendium/Characters/Major", "Tom", None);
    assert_eq!(text(&project, &new_paths(done.unwrap())[0]), "");
}

#[test]
fn a_project_has_kinds_of_names() {
    use crate::details::Group;
    use crate::name_kinds::Usage;

    let temp = Temp::new();
    let project = temp.project(&[]);
    let add = |name: &str, usage: Option<&str>, pattern: Option<&str>| {
        project.add_name_kind(Group::Characters, name, usage, pattern)
    };
    add("guild rank", Some("in front"), None).unwrap();
    let house = "{given name} of House {family name}";
    add("house name", None, Some(house)).unwrap();
    add("street name", None, None).unwrap();
    let own = |group| {
        let kinds = project.name_kinds(group).into_iter();
        let own = kinds.filter(|k| k.heading.is_none());
        own.map(|k| (k.name, k.usage, k.patterns))
            .collect::<Vec<_>>()
    };
    let expected = [
        ("guild rank".to_owned(), Usage::InFront, vec![]),
        (
            "house name".to_owned(),
            Usage::Built,
            vec![house.to_owned()],
        ),
        ("street name".to_owned(), Usage::Alone, vec![]),
    ];
    assert_eq!(own(Group::Characters), expected);
    assert_eq!(own(Group::Systems), []);
    for taken in ["Given Name", "GUILD rank"] {
        assert!(matches!(add(taken, None, None), Err(ProjectError::Exists)));
    }
    // A built one within another could go round in a circle.
    for pattern in [
        "{full name} II",
        "{house name}",
        "plain",
        "{given name",
        "{nobody}",
        "a}{b",
    ] {
        let added = add("x", None, Some(pattern));
        assert!(matches!(added, Err(ProjectError::BadValue)), "{pattern}");
    }
    assert!(add("x", Some("above"), None).is_err() && add(" ", None, None).is_err());
    let kingdom = Some("Kingdom of {name}");
    project
        .add_name_kind(Group::Settings, "kingdom", None, kingdom)
        .unwrap();
    assert_eq!(own(Group::Settings).len(), 1);
    // What entries have is offered for all types only if no type has it.
    let used = ["title", "Given name", "house name", "local name", "epithet"];
    let used = used.map(str::to_owned).to_vec();
    let unlisted = |p: &Project| p.unlisted_name_kinds(used.clone());
    assert_eq!(unlisted(&project), ["title", "epithet"]);

    // The ready-made ones are there even if the settings cannot be read.
    fs::remove_file(project.root().join("lexi.yaml")).unwrap();
    assert!(Project::open(project.root()).is_err());
    let unread = Project::unread(project.root(), "Lore");
    assert_eq!(unread.compendium(), "Lore");
    assert!(!unread.name_kinds(Group::Characters).is_empty());
    assert!(!unread.relationships().is_empty());
    assert_eq!(unlisted(&unread), ["title", "house name", "epithet"]);
}

#[test]
fn a_character_gets_the_ranks_of_its_organizations() {
    let temp = Temp::new();
    let project = temp.project(&[]);
    let at = |name: &str| format!("Compendium/{name}.md");
    let ranks = |name: &str| {
        format!(
            "fields:\n  Ranks and positions:\n    - Name: {name}\n      Abbreviation: X\n    - Duties: none\n"
        )
    };
    let put = |name: &str, links: &str, rest: &str| {
        let text = format!("---\nlinks:\n{links}{rest}---\n");
        put_file(&project, &at(name), &text);
    };
    let link = |to: &str, kind: &str| format!("  - to: '[[{to}]]'\n    kind: {kind}\n");
    put("Characters/Mara", &link("Watch", "member of"), "");
    // From the other side, and round in a circle.
    put(
        "Organizations/Guard",
        &(link("Watch", "has part") + &link("Watch", "part of")),
        &ranks("Lantern Captain"),
    );
    put(
        "Organizations/Watch",
        "  - to: '[[Tom]]'\n    kind: Has member\n",
        &ranks("Warden"),
    );
    put(
        "Organizations/Other",
        &link("Mara", "enemy of"),
        &ranks("Boss"),
    );
    put("Characters/Tom", &link("Mara", "friend of"), "");
    let mut index = Index::new(project.root());
    index.update(listed(&project.tree()));
    for name in ["Characters/Mara", "Characters/Tom"] {
        let ranks = index.ranks_for(&at(name));
        let ranks: Vec<_> = ranks.iter().map(|r| (&*r.name, &*r.organization)).collect();
        assert_eq!(
            ranks,
            [("Warden", "Watch"), ("Lantern Captain", "Guard")],
            "{name}"
        );
    }
}

#[test]
fn changes_the_header_of_a_file() {
    let temp = Temp::new();
    let project = temp.project(&["Research/a.md", "Research/b.md", "Research/c.png"]);
    let before = "---\nx: 1 # mine\nlinks:\n  - to: '[[b]]'\n  - to: '[[B.md]]'\n  - to: '[[b]]'\n    kind: near\n  - to: '[[c.png]]'\n---\n\n[[b]]\n";
    put_file(&project, "Research/a.md", before);
    let mut index = Index::new(project.root());
    index.update(listed(&project.tree()));

    // Stopped before the write, nothing has changed.
    let remove = || {
        project.change_header_links(
            &index,
            "Research/a.md",
            "Research/b.md",
            &Bond::default(),
            &LinkChange::Into(None),
        )
    };
    assert!(stopped(Some(0), remove).is_none());
    assert_eq!(text(&project, "Research/a.md"), before);
    let done = remove().unwrap();
    let after = "---\nx: 1 # mine\nlinks:\n  - to: '[[b]]'\n    kind: near\n  - to: '[[c.png]]'\n---\n\n[[b]]\n";
    assert_eq!(text(&project, "Research/a.md"), after);
    let here = || ("Research/a.md".to_owned(), "Research/a.md".to_owned());
    assert_eq!(done.moved, [here()]);
    let again = remove().unwrap();
    assert!(again.moved.is_empty() && again.undo.is_none());

    let undo = done.undo.unwrap();
    assert!(project.undo(&undo).unwrap().failed.is_none());
    assert_eq!(text(&project, "Research/a.md"), before);
    let change = project.change_header_links(
        &index,
        "Research/a.md",
        "Research/b.md",
        &Bond::of(Some("near")),
        &LinkChange::Into(Some(Bond::of(Some("far")))),
    );
    assert_eq!(
        text(&project, "Research/a.md"),
        before.replace("near", "far")
    );
    project.undo(&change.unwrap().undo.unwrap()).unwrap();
    // Only while nobody else has changed the file.
    let undo = remove().unwrap().undo.unwrap();
    put_file(&project, "Research/a.md", "other");
    assert!(matches!(
        project.undo(&undo),
        Err(OperationError::File(FileError::Changed))
    ));
    assert_eq!(text(&project, "Research/a.md"), "other");

    let tag = |m: &mut Metadata| m.tags.push("new".to_owned());
    project.change_metadata("Research/b.md", tag).unwrap();
    assert!(text(&project, "Research/b.md").starts_with("---\ntags:\n  - new\n---\n"));
    put_file(&project, "Research/b.md", "---\na: b: c\n---\n");
    let refused = project.change_metadata("Research/b.md", tag);
    assert!(matches!(refused, Err(OperationError::Header)));
    assert!(project.change_metadata("Research/c.png", tag).is_err());
    assert!(project.change_metadata("lexi.yaml", tag).is_err());
    assert!(project.change_metadata("../a.md", tag).is_err());
}

#[test]
fn undoes_restoring_a_folder_with_what_was_in_it() {
    let temp = Temp::new();
    let project = book(&temp);
    new_paths(project.archive(&["Publications/Book/Part/x.md"]).unwrap());
    new_paths(project.archive(&["Publications/Book/Part"]).unwrap());
    for paths in [
        ["Archive/x.md", "Archive/Part"],
        ["Archive/Part", "Archive/x.md"],
    ] {
        let mut restored = Vec::new();
        undone(&project, || {
            let done = project.restore(&paths);
            restored = done.moved.iter().map(|(_, to)| to.clone()).collect();
            done
        });
        restored.sort();
        assert_eq!(
            restored,
            [format!("{BOOK}/Part"), format!("{BOOK}/Part/x.md")]
        );
    }
}

#[test]
fn undoing_replaces_nothing() {
    let temp = Temp::new();
    let project = book(&temp);
    let [a, b, c] = ["a", "b", "c"].map(|n| format!("{BOOK}/{n}.md"));
    let done = project.move_items(&[&a, &b, &c], "Research", None).unwrap();
    // Another program has made a file with the old name of one, and others besides.
    put_file(&project, &b, "new\n");
    put_file(&project, &format!("{BOOK}/d.md"), "new\n");
    let undo = done.undo.unwrap();
    let before = contents(project.root());
    let done = project.undo(&undo).unwrap();
    let (path, e) = done.failed.unwrap();
    assert_eq!(path, "Research/b.md");
    assert!(matches!(e, OperationError::Exists));
    // Nor is anything half undone, and it can be tried again.
    assert_eq!(done.moved, []);
    assert_eq!(contents(project.root()), before);
    fs::remove_file(project.root().join(&b)).unwrap();
    let done = project.undo(&undo).unwrap();
    assert!(done.failed.is_none());
    assert_eq!(done.moved.len(), 3);
    assert_eq!(shown(&project, BOOK), ["c", "a", "Part", "d", "b"]);
    new_paths(project.move_items(&[&b], "Research", None).unwrap());
    // Paths that lead out of the project come to nothing.
    let done = project.rename("Research/b.md", "e").unwrap();
    let undo = done.undo.unwrap().with_first_path("Research/../../e.md");
    let failed = project.undo(&undo).unwrap().failed.unwrap();
    assert!(matches!(failed.1, OperationError::NotInProject));
}

#[test]
fn a_failed_undo_leaves_the_archive_usable() {
    let temp = Temp::new();
    let project = book(&temp);
    let part = "Publications/Book/Part";
    new_paths(project.archive(&[&format!("{part}/x.md")]).unwrap());
    let done = project.rename(part, "Part Two").unwrap();
    // Something has the old name again, so the folder cannot have it back.
    fs::create_dir(project.root().join(part)).unwrap();
    let done = project.undo(&done.undo.unwrap()).unwrap();
    assert_eq!(done.failed.unwrap().0, format!("{part} Two"));
    let restored = project.restore(&["Archive/x.md"]);
    assert_eq!(new_paths(restored), [format!("{part} Two/x.md")]);
}

#[test]
fn a_failed_undo_of_nested_items_changes_nothing() {
    let temp = Temp::new();
    let project = book(&temp);
    let part = "Publications/Book/Part";
    put_file(&project, &format!("{part}/y.md"), "text of y\n");
    new_paths(project.rename(&format!("{part}/x.md"), "Who?").unwrap());
    new_paths(project.archive(&[&format!("{part}/Who.md")]).unwrap());
    new_paths(project.archive(&[part]).unwrap());
    let done = project.restore(&["Archive/Who.md", "Archive/Part"]);
    assert!(done.failed.is_none());
    put_file(&project, "Archive/Who.md", "new\n");
    let before = contents(project.root());
    let undone = project.undo(&done.undo.unwrap()).unwrap();
    assert_eq!(undone.failed.unwrap().0, format!("{part}/Who.md"));
    assert_eq!(undone.moved, []);
    assert_eq!(contents(project.root()), before);
}

#[cfg(unix)]
#[test]
fn a_move_that_fails_at_once_changes_nothing() {
    use std::os::unix::fs::PermissionsExt;
    let temp = Temp::new();
    let project = book(&temp);
    let part = project.root().join("Publications/Book/Part");
    let allow = |mode| fs::set_permissions(&part, fs::Permissions::from_mode(mode)).unwrap();
    let before = contents(project.root());
    // Nothing can be taken out of this folder.
    allow(0o555);
    let x = "Publications/Book/Part/x.md";
    let done = project.move_items(&[x], "Research", Some(&Place::First));
    allow(0o755);
    let done = done.unwrap();
    // Unless the tests run as root.
    if done.failed.is_some() {
        assert_eq!(done.undo, None);
        assert_eq!(contents(project.root()), before);
    }
}

/// Another archived item still names the archived folder's old place, as after a crash
/// while that was archived.
#[test]
fn undoes_restoring_a_folder_that_a_record_names() {
    for parent in ["Research", "Publications"] {
        let temp = Temp::new();
        let project = temp.project(&["Archive/Book/b.md", "Archive/Book/a.md", "Archive/x.md"]);
        let archive = project.root().join("Archive");
        let order = "order:\n  - b.md\n  - a.md\n";
        fs::write(archive.join("Book/folder.yaml"), order).unwrap();
        let records = format!(
            "archived:\n  - name: x.md\n    from: \"{parent}/Book\"\n  - name: Book\n    from: {parent}\n"
        );
        fs::write(archive.join("folder.yaml"), records).unwrap();
        let before = contents(project.root());

        // Alone, and with the other one, which goes into it again.
        for (paths, now) in [
            (&["Archive/Book"][..], &["b", "a"][..]),
            (&["Archive/Book", "Archive/x.md"], &["x", "b", "a"]),
        ] {
            let done = project.restore(paths);
            assert!(done.failed.is_none(), "{done:?}");
            assert_eq!(shown(&project, &format!("{parent}/Book")), now);
            let undone = project.undo(&done.undo.unwrap()).unwrap();
            assert!(undone.failed.is_none(), "{undone:?}");
            assert_eq!(undone.notices, []);
            assert_eq!(shown(&project, "Archive/Book"), ["b", "a"]);
            let mut after = contents(project.root());
            after.retain(|path, _| before.contains_key(path));
            assert_eq!(after, before);
        }
    }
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
            "Archive",
            "Wait...",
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
        Op::Sort(f) => project.sort_by_name(seen.folder(*f)),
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

/// Every file of the project with what is in it. The entries of a `folder.yaml` are
/// sorted: which one is first makes no difference.
pub(super) fn contents(folder: &Path) -> BTreeMap<PathBuf, String> {
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(contents(&path));
        } else {
            let mut text = fs::read_to_string(&path).unwrap();
            if path.ends_with(FOLDER_FILE) {
                let mut entries: Vec<String> = Vec::new();
                for line in text.lines() {
                    match entries.last_mut() {
                        Some(entry) if line.starts_with(' ') => entry.push_str(line),
                        _ => entries.push(line.to_owned()),
                    }
                }
                entries.sort();
                text = entries.join("\n");
            }
            files.insert(path, text);
        }
    }
    files
}

/// An operation, the change to the disk it is stopped at, and whether it is undone, and
/// at which change that is stopped.
type Tried = (Op, Option<u32>, Option<Option<u32>>);

fn check(ops: &[Tried]) -> Result<(), TestCaseError> {
    let temp = Temp::new();
    let project = book(&temp);
    let bin = temp.0.join("bin");
    let all = Seen::new(&project).texts;
    for (op, stop, undone) in ops {
        let before = Seen::new(&project);
        let picked = picked(&before, op);
        let files = contents(project.root());
        let result = stopped(*stop, || run(&project, &before, op, &picked, &bin));
        let mut undo = None;
        if let Some(Ok(done)) = result {
            undo = done.undo;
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
        let sorted = matches!(op, Op::Sort(_));
        for (folder, names) in before.folders.iter().filter(|_| !sorted) {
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
        let (Some(undo), Some(stop)) = (undo, undone) else {
            continue;
        };
        let result = stopped(*stop, || project.undo(&undo));
        let now = Seen::new(&project);
        prop_assert_eq!(&now.texts, &after.texts, "undo of {:?} {:?}", op, stop);
        if let Some(done) = result {
            let done = done.unwrap();
            prop_assert!(done.failed.is_none(), "undo of {:?}: {:?}", op, done);
            prop_assert_eq!(&done.notices, &[], "undo of {:?}", op);
            prop_assert_eq!(&now.folders, &before.folders, "undo of {:?}", op);
            prop_assert_eq!(contents(project.root()), files, "undo of {:?}", op);
        }
    }
    Ok(())
}

fn ops() -> impl Strategy<Value = Vec<Tried>> {
    let stop = || prop::option::of(0u32..7);
    prop::collection::vec((op(), stop(), prop::option::of(stop())), 1..12)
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
