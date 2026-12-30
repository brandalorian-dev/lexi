//! Tests for links that follow the files that an operation moves.

use std::collections::BTreeMap;

use proptest::prelude::*;

use super::tests::{Temp, new_paths, put_file, stopped, text};
use super::*;
use crate::index::{Index, LinkPlace, Target, listed};

fn index(project: &Project) -> Index {
    let mut index = Index::new(project.root());
    index.update(listed(&project.tree()));
    index
}

fn following(project: &Project, run: impl FnOnce(&Project) -> Result<Done>) -> Done {
    let mut index = Index::new(project.root());
    project.following(&mut index, &[], run).unwrap()
}

const MARA: &str = "Compendium/Characters/Major/Mara.md";

fn story(temp: &Temp) -> Project {
    let project = temp.project(&["Publications/Book/a.md", MARA, "Research/map.png"]);
    let mara = "---\nlinks:\n  - to: '[[a]]' # first\n---\n[[Mara]] ![[map.png]]\r\n";
    put_file(&project, MARA, mara);
    put_file(
        &project,
        "Publications/Book/a.md",
        "[[Mara]], [[mara#Youth|she]], [[Major/Mara|M]] and [[no]].\n",
    );
    project
}

#[test]
fn links_follow_a_new_name_and_come_back() {
    let temp = Temp::new();
    let project = story(&temp);
    let a = "Publications/Book/a.md";
    let before = (text(&project, a), text(&project, MARA));
    let done = following(&project, |p| p.rename(MARA, "Nora: 1"));
    let nora = "Compendium/Characters/Major/Nora - 1.md";
    assert_eq!(
        text(&project, a),
        "[[Nora - 1|Mara]], [[Nora - 1#Youth|she]], [[Nora - 1|M]] and [[no]].\n"
    );
    assert_eq!(
        text(&project, nora),
        "---\nlinks:\n  - to: '[[a]]' # first\ntitle: \"Nora: 1\"\n---\n[[Nora - 1|Mara]] ![[map.png]]\r\n"
    );
    assert_eq!(done.links.len(), 3);
    assert!(!project.has_unfinished_links());
    let undo = done.undo.clone().unwrap();
    new_paths(done);
    // The three differed, and get their own forms back.
    let undone = following(&project, |p| p.undo(&undo));
    assert_eq!((text(&project, a), text(&project, MARA)), before);
    new_paths(undone);

    // The file has been changed since: then what the links say is enough.
    let undo = following(&project, |p| p.rename(MARA, "Nora"))
        .undo
        .unwrap();
    put_file(&project, a, "More. [[Nora|she]]\n");
    new_paths(following(&project, |p| p.undo(&undo)));
    let links = index(&project).links_to(MARA).count();
    assert_eq!(links, 2, "{}", text(&project, a));
}

#[test]
fn a_name_that_two_files_have_becomes_a_path() {
    let temp = Temp::new();
    let project = story(&temp);
    let a = "Publications/Book/a.md";
    new_paths(following(&project, |p| {
        p.create_file("Research", "Mara", None)
    }));
    let path = "Compendium/Characters/Major/Mara";
    assert!(text(&project, a).starts_with(&format!(
        "[[{path}|Mara]], [[{path}#Youth|she]], [[Major/Mara|M]]"
    )));
    // The path is right for as long as the file is there.
    let done = following(&project, |p| p.rename("Research/Mara.md", "Other"));
    assert_eq!(done.links, []);
    let to = "Compendium/Characters/Minor";
    new_paths(following(&project, |p| p.move_items(&[MARA], to, None)));
    assert!(text(&project, a).starts_with("[[Mara]], [[Mara#Youth|she]], [[Mara|M]]"));
    // Pictures too, and what is in a folder. A name still leads there.
    put_file(
        &project,
        "Research/x/y.md",
        "![[Research/map.png]] [[Research/x/y]] [[y]]",
    );
    new_paths(following(&project, |p| {
        p.archive(&["Research/map.png", "Research/x"])
    }));
    assert_eq!(
        text(&project, "Archive/x/y.md"),
        "![[map.png]] [[y|Research/x/y]] [[y]]"
    );
    let paths = ["Archive/map.png", "Archive/x"];
    new_paths(following(&project, |p| Ok(p.restore(&paths))));
    assert_eq!(
        text(&project, "Research/x/y.md"),
        "![[map.png]] [[y|Research/x/y]] [[y]]"
    );
}

#[test]
fn says_which_files_could_not_follow() {
    let temp = Temp::new();
    let project = story(&temp);
    let damaged = "---\nx: a: b\nlinks:\n  - to: '[[Mara]]'\n---\n[[Mara]]\n";
    put_file(&project, "Research/1.md", damaged);
    let done = following(&project, |p| p.rename(MARA, "Nora"));
    // What is in the text follows also where the header cannot be read, and that is said.
    assert_eq!(done.notices, [Notice::Links("Research/1.md".into())]);
    assert!(text(&project, "Research/1.md").ends_with("'[[Mara]]'\n---\n[[Nora|Mara]]\n"));

    // From another program: no link can have such a path.
    put_file(&project, "Research/n#1/Only.md", "[[Only]]\n");
    let done = following(&project, |p| p.create_file("Research", "Only", None));
    let file = "Research/n#1/Only.md".to_owned();
    assert_eq!(done.notices, [Notice::Links(file)]);
    assert_eq!(done.links, []);
}

#[test]
fn open_documents_can_say_more() {
    let temp = Temp::new();
    let project = story(&temp);
    let names = ["MARA".to_owned(), "no".to_owned()];
    let mut index = Index::new(project.root());
    let done = project.following(&mut index, &names, |p| p.rename(MARA, "Nora"));
    let links = done.unwrap().links;
    assert!(links.contains(&("MARA".into(), "Nora".into())), "{links:?}");
    assert!(!links.iter().any(|(old, _)| old == "no"));
}

#[test]
fn what_another_program_moved_can_follow() {
    let temp = Temp::new();
    let project = story(&temp);
    let mut index = index(&project);
    let (from, to) = (
        project.root().join(MARA),
        project.root().join("Research/Nora.md"),
    );
    // The new one first, as when it is copied.
    fs::copy(&from, &to).unwrap();
    index.update(listed(&project.tree()));
    assert_eq!(index.left_behind(), []);
    fs::remove_file(&from).unwrap();
    index.update(listed(&project.tree()));
    let names: Vec<&str> = index
        .left_behind()
        .iter()
        .map(|(name, _)| &**name)
        .collect();
    assert_eq!(names, ["Major/Mara", "Mara", "mara"]);
    let done = project.catch_up(&mut index, &["MARA".to_owned()]);
    assert_eq!(done.links.len(), 4);
    assert_eq!(
        text(&project, "Research/Nora.md")
            .matches("[[Nora|Mara]]")
            .count(),
        1
    );
    index.update(listed(&project.tree()));
    assert_eq!(index.left_behind(), []);
    // Two with the same contents: it could be either.
    fs::copy(&to, project.root().join("Research/1.md")).unwrap();
    fs::copy(&to, project.root().join("Research/2.md")).unwrap();
    fs::remove_file(&to).unwrap();
    index.update(listed(&project.tree()));
    assert_eq!(index.left_behind(), []);
}

/// A file that cannot be written now, but perhaps later.
#[cfg(unix)]
struct Held(std::path::PathBuf);

#[cfg(unix)]
impl Held {
    /// No file can take the place of one in this folder, as when a program holds it.
    fn new(folder: std::path::PathBuf) -> Option<Self> {
        let held = Self(folder);
        held.set(0o555);
        // The system's administrator may write all the same.
        fs::write(held.0.join("try"), "").is_err().then_some(held)
    }

    fn set(&self, mode: u32) {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&self.0, fs::Permissions::from_mode(mode)).unwrap();
    }
}

#[cfg(unix)]
impl Drop for Held {
    fn drop(&mut self) {
        self.set(0o755);
    }
}

#[cfg(unix)]
#[test]
fn what_cannot_be_finished_is_done_the_next_time() {
    let temp = Temp::new();
    let project = story(&temp);
    let a = "Publications/Book/a.md";
    put_file(&project, a, "[[Mara]]\n");
    let rename = |p: &Project| p.rename(MARA, "Nora");
    // The first file is changed, and then Lexi is stopped.
    let is_done = || text(&project, a) == "[[Nora|Mara]]\n";
    for after in 0..20 {
        let mut index = Index::new(project.root());
        let _ = stopped(Some(after), || project.following(&mut index, &[], rename));
        if project.root().join(NORA).is_file() {
            break;
        }
    }
    assert!(project.has_unfinished_links() && !is_done());
    let finish = || project.finish_links(&mut Index::new(project.root()));
    let Some(held) = Held::new(project.root().join("Publications/Book")) else {
        return;
    };
    assert_eq!(finish().notices, [Notice::Links(a.into())]);
    assert!(project.has_unfinished_links());
    // Another operation does not forget it, and what it moves is followed.
    let moved = "Compendium/Characters/Minor";
    following(&project, |p| p.move_items(&[NORA], moved, None));
    following(&project, |p| p.create_file("Research", "x", None));
    assert_eq!(finish().notices, [Notice::Links(a.into())]);
    drop(held);
    assert_eq!(finish().notices, []);
    assert!(is_done() && !project.has_unfinished_links());

    // One that is marked as read-only stays so: it is said once.
    put_file(&project, a, "[[Nora]]\n");
    let file = project.root().join(a);
    let mut rights = fs::metadata(&file).unwrap().permissions();
    rights.set_readonly(true);
    fs::set_permissions(&file, rights).unwrap();
    let done = following(&project, |p| {
        p.rename("Compendium/Characters/Minor/Nora.md", "Mara")
    });
    assert_eq!(done.notices, [Notice::Links(a.into())]);
    assert!(!project.has_unfinished_links());
}

const NORA: &str = "Compendium/Characters/Major/Nora.md";

#[test]
fn catching_up_is_finished_after_a_crash() {
    for after in 0..12 {
        let temp = Temp::new();
        let project = story(&temp);
        put_file(&project, "Research/1.md", "[[Mara]]\n");
        let mut index = index(&project);
        fs::rename(project.root().join(MARA), project.root().join(NORA)).unwrap();
        index.update(listed(&project.tree()));
        let left = index.left_behind().len();
        assert_eq!(left, 3);
        let done = stopped(Some(after), || project.catch_up(&mut index, &[]));
        let changed = |file: &str| text(&project, file).contains("[[Nora|Mara]]");
        let files = ["Publications/Book/a.md", "Research/1.md", NORA];
        let count = files.iter().filter(|f| changed(f)).count();
        assert!(done.is_none() || (count == 3 && !project.has_unfinished_links()));
        // None, or what is known of the rest is on disk.
        assert!(count == 0 || count == 3 || project.has_unfinished_links());
        let is_known = project.has_unfinished_links();
        project.finish_links(&mut Index::new(project.root()));
        assert!(!is_known || files.iter().all(|f| changed(f)), "{after}");
        assert!(!project.has_unfinished_links());
    }
}

#[test]
fn what_lexi_moved_is_not_taken_for_moved_by_others() {
    let temp = Temp::new();
    let project = story(&temp);
    let mut index = index(&project);
    let a = "Publications/Book/a.md";
    let set_readonly = |is: bool| {
        let file = project.root().join(a);
        let mut rights = fs::metadata(&file).unwrap().permissions();
        rights.set_readonly(is);
        fs::set_permissions(&file, rights).unwrap();
    };
    set_readonly(true);
    let done = project.following(&mut index, &[], |p| p.rename(MARA, "Nora"));
    set_readonly(false);
    assert_eq!(done.unwrap().notices, [Notice::Links(a.into())]);
    index.update(listed(&project.tree()));
    assert_eq!(index.resolve("Mara"), Target::Nothing);
    assert_eq!(index.left_behind(), []);
    assert!(index.contents(NORA).is_some());

    // What another program has moved is still known after Lexi has moved it on.
    let b = "Publications/Book/b.md";
    put_file(&project, b, "me");
    put_file(&project, "Research/2.md", "[[b]]");
    index.update(listed(&project.tree()));
    fs::rename(project.root().join(b), project.root().join("Research/c.md")).unwrap();
    index.update(listed(&project.tree()));
    let left = |path: &str| [("b".to_owned(), path.to_owned())];
    assert_eq!(index.left_behind(), left("Research/c.md"));
    let done = project.following(&mut index, &[], |p| p.rename("Research/c.md", "d"));
    assert_eq!(done.unwrap().links, []);
    index.update(listed(&project.tree()));
    assert_eq!(index.left_behind(), left("Research/d.md"));
}

#[cfg(unix)]
#[test]
fn a_link_of_the_system_is_followed_where_it_leads() {
    use std::os::unix::fs::symlink;
    let temp = Temp::new();
    let project = story(&temp);
    let real = project.root().join("Publications/Book/a.md");
    symlink(&real, project.root().join("Research/link.md")).unwrap();
    let done = following(&project, |p| p.rename(MARA, "Nora"));
    assert_eq!(done.notices, []);
    assert!(text(&project, "Research/link.md").starts_with("[[Nora|Mara]]"));
    new_paths(following(&project, |p| p.undo(&done.undo.clone().unwrap())));

    // Lexi does not write outside the project.
    let outside = project.root().parent().unwrap().join("outside.md");
    fs::write(&outside, "[[Mara]]").unwrap();
    symlink(&outside, project.root().join("Research/far.md")).unwrap();
    let done = following(&project, |p| p.rename(MARA, "Nora"));
    assert_eq!(done.notices, [Notice::Links("Research/far.md".into())]);
    assert_eq!(fs::read_to_string(&outside).unwrap(), "[[Mara]]");
}

const FILES: [&str; 7] = [
    "Publications/Book/a.md",
    "Publications/Book/Mara.md",
    "Compendium/Themes/Mara.md",
    "Compendium/Themes/b.md",
    "Research/x/a.md",
    "Research/x/map.png",
    "Research/c.md",
];
const FOLDERS: [&str; 5] = [
    "Publications/Book",
    "Compendium/Themes",
    "Research",
    "Research/x",
    "Publications",
];
const NAMES: [&str; 8] = ["Mara", "mara", "a", "b", "map", "Who?", "x y", "c#1"];

#[derive(Clone, Debug)]
enum Op {
    Rename(usize, usize),
    Move(Vec<usize>, usize),
    Archive(Vec<usize>),
    Restore(Vec<usize>),
    Create(usize, usize),
}

#[derive(Clone, Debug)]
struct Tried {
    op: Op,
    undone: bool,
    /// Before which change to the disk it is stopped, and then what finishes it.
    stops: Option<(u32, Option<u32>)>,
}

fn tried() -> impl Strategy<Value = Tried> {
    let items = prop::collection::vec(0..20usize, 1..4);
    let op = prop_oneof![
        3 => (0..20usize, 0..NAMES.len()).prop_map(|(i, n)| Op::Rename(i, n)),
        3 => (items.clone(), 0..FOLDERS.len()).prop_map(|(i, f)| Op::Move(i, f)),
        1 => items.clone().prop_map(Op::Archive),
        2 => items.prop_map(Op::Restore),
        1 => (0..FOLDERS.len(), 0..NAMES.len()).prop_map(|(f, n)| Op::Create(f, n)),
    ];
    let stops = prop::option::of((0..14u32, prop::option::of(0..5u32)));
    (op, any::<bool>(), stops).prop_map(|(op, undone, stops)| Tried { op, undone, stops })
}

fn link() -> impl Strategy<Value = String> {
    prop_oneof![
        prop::sample::select(vec![
            "[[a]]",
            "[[Mara]]",
            "[[mara|she]]",
            "[[Themes/Mara#x]]",
            "![[map.png]]",
            "[[b]]",
            "[[Research/x/a]]",
            "[[Book/a.md|b]]",
            "[[c]]",
            "[[x/map.png|map]]",
            "[[Who]]",
        ])
        .prop_map(str::to_owned),
        Just("[[Compendium/Themes/Mara]]".to_owned()),
    ]
}

/// The items that are there.
fn items(project: &Project, folder: &str) -> Vec<String> {
    let mut all = Vec::new();
    for item in project.list(folder).items {
        if item.folder().is_some() {
            all.extend(items(project, &item.path));
        }
        if !item.fixed {
            all.push(item.path);
        }
    }
    all
}

/// The line that tells a file from the others.
fn own(project: &Project, path: &str) -> String {
    let text = text(project, path);
    let line = text.lines().find(|l| l.starts_with("text of "));
    line.unwrap_or("new").to_owned()
}

/// For each file, by its own line, the files that its links lead to.
fn ends(project: &Project) -> BTreeMap<String, Vec<(LinkPlace, Option<String>)>> {
    let index = index(project);
    let files = index.files().map(|f| {
        let links = index.links_from(&f.path).iter().map(|link| {
            let end = match &link.to {
                Target::File(path) => Some(own(project, path)),
                _ => None,
            };
            (link.place, end)
        });
        (own(project, &f.path), links.collect())
    });
    files.collect()
}

fn run(project: &Project, op: &Op) -> Result<Done> {
    let there = items(project, "");
    let archived: Vec<&String> = there.iter().filter(|p| split(p).0 == ARCHIVE).collect();
    let pick = |i: &[usize]| -> Vec<&str> { i.iter().map(|i| &*there[i % there.len()]).collect() };
    match op {
        Op::Rename(i, name) => project.rename(&there[i % there.len()], NAMES[*name]),
        Op::Move(i, folder) => project.move_items(&pick(i), FOLDERS[*folder], None),
        Op::Archive(i) => project.archive(&pick(i)),
        Op::Restore(i) if archived.is_empty() => project.archive(&pick(i)),
        Op::Restore(i) => {
            let some: Vec<&str> = i.iter().map(|i| &**archived[i % archived.len()]).collect();
            Ok(project.restore(&some))
        }
        Op::Create(folder, name) => project.create_file(FOLDERS[*folder], NAMES[*name], None),
    }
}

/// Every link that led to a file still leads there, wherever Lexi was stopped.
fn check(links: &[(usize, String)], ops: &[Tried]) -> Result<(), TestCaseError> {
    let temp = Temp::new();
    let project = temp.project(&FILES);
    for (i, file) in FILES
        .iter()
        .enumerate()
        .filter(|(_, f)| !f.ends_with(".png"))
    {
        let mine: Vec<&str> = links
            .iter()
            .filter(|(to, _)| *to == i)
            .map(|(_, l)| &**l)
            .collect();
        let header = match mine.first().filter(|l| i % 2 == 0 && l.starts_with("[[")) {
            Some(first) => format!("---\nlinks:\n  - to: \"{first}\"\n---\n"),
            None => String::new(),
        };
        put_file(
            &project,
            file,
            &format!("{header}text of {file}\n\n{}\n", mine.join(" ")),
        );
    }
    let contents = || super::tests::contents(project.root());
    for Tried { op, undone, stops } in ops {
        let (before, files) = (ends(&project), contents());
        let keeps = |what: &str| -> Result<(), TestCaseError> {
            let now = ends(&project);
            for (file, links) in &before {
                for ((place, end), (_, now)) in links.iter().zip(&now[file]) {
                    prop_assert!(
                        end.is_none() || end == now,
                        "{}: {:?} in {} led to {:?} and now to {:?}\n{:#?}",
                        what,
                        place,
                        file,
                        end,
                        now,
                        contents()
                    );
                }
                prop_assert_eq!(links.len(), now[file].len());
            }
            Ok(())
        };
        let mut index = Index::new(project.root());
        let mut stop = |after: Option<u32>, undo: Option<&Undo>| {
            stopped(after, || {
                project.following(&mut index, &[], |p| match undo {
                    Some(undo) => p.undo(undo),
                    None => run(p, op),
                })
            })
        };
        let finish = |then: Option<u32>| {
            let finish = || project.finish_links(&mut Index::new(project.root()));
            if stopped(then, finish).is_none() {
                finish();
            }
            assert!(!project.has_unfinished_links());
        };
        let impossible = |done: &Done| done.notices.iter().any(|n| matches!(n, Notice::Links(_)));
        let stops = stops.filter(|_| !matches!(op, Op::Rename(_, 7)));
        let first = stops.filter(|_| !undone);
        let done = match stop(first.map(|s| s.0), None) {
            Some(Ok(done)) => done,
            Some(Err(_)) => {
                prop_assert_eq!(contents(), files);
                continue;
            }
            None => {
                finish(first.and_then(|s| s.1));
                keeps(&format!("stopped {op:?}"))?;
                continue;
            }
        };
        if impossible(&done) {
            // A name that no link can say. Undoing makes it right again.
            let Some(undo) = done.undo else { return Ok(()) };
            stop(None, Some(&undo)).unwrap().unwrap();
            keeps("back from an impossible name")?;
            continue;
        }
        keeps(&format!("{op:?}"))?;
        let Some(undo) = done.undo.filter(|_| *undone) else {
            continue;
        };
        match stop(stops.map(|s| s.0), Some(&undo)) {
            Some(back) => {
                let back = back.unwrap();
                if back.failed.is_none() && back.notices.is_empty() {
                    let mut now = contents();
                    now.retain(|path, _| files.contains_key(path) || path.is_file());
                    prop_assert_eq!(now, files, "undo of {:?}", op);
                }
            }
            None => finish(stops.and_then(|s| s.1)),
        }
        keeps(&format!("undo of {op:?}"))?;
    }
    Ok(())
}

fn case() -> impl Strategy<Value = (Vec<(usize, String)>, Vec<Tried>)> {
    let links = prop::collection::vec((0..FILES.len(), link()), 0..14);
    (links, prop::collection::vec(tried(), 1..6))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    #[test]
    fn links_still_lead_there_1((links, ops) in case()) { check(&links, &ops)?; }

    #[test]
    fn links_still_lead_there_2((links, ops) in case()) { check(&links, &ops)?; }

    #[test]
    fn links_still_lead_there_3((links, ops) in case()) { check(&links, &ops)?; }
}

/// With links that say the path of the Compendium, and an item in the Archive from there.
fn with_paths(temp: &Temp) -> Project {
    let project = temp.project(&["Research/a.md", MARA, "Research/Mara.md", NORA]);
    new_paths(project.archive(&[NORA]).unwrap());
    let link = "[[Compendium/Characters/Major/Mara|M]]\n";
    put_file(&project, "Research/a.md", link);
    project
}

fn again(project: &Project) -> Project {
    Project::open(project.root()).unwrap()
}

#[test]
fn the_compendium_gets_another_name() {
    let temp = Temp::new();
    let project = with_paths(&temp);
    let before = super::tests::contents(project.root());
    assert_eq!(index(&project).links_with_folder("compendium"), 1);
    let done = following(&project, |p| p.rename_compendium(" Lore "));
    let undo = done.undo.clone().unwrap();
    assert_eq!(new_paths(done), ["Lore"]);
    let project = again(&project);
    assert_eq!(project.compendium(), "Lore");
    assert!(text(&project, "lexi.yaml").ends_with("\ncompendium: Lore\n"));
    assert_eq!(
        text(&project, "Research/a.md"),
        "[[Lore/Characters/Major/Mara|M]]\n"
    );
    let names = |p: &Project| {
        p.tree()
            .items
            .into_iter()
            .map(|i| i.name)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        names(&project),
        ["Publications", "Lore", "Research", "Archive"]
    );
    assert!(matches!(
        project.rename("Lore", "x"),
        Err(OperationError::Fixed)
    ));
    let restored = project.restore(&["Archive/Nora.md"]);
    let undo_it = restored.undo.clone().unwrap();
    assert_eq!(new_paths(restored), ["Lore/Characters/Major/Nora.md"]);
    new_paths(project.undo(&undo_it).unwrap());

    new_paths(following(&project, |p| p.undo(&undo)));
    assert_eq!(super::tests::contents(project.root()), before);
    assert_eq!(again(&project).compendium(), "Compendium");
}

#[test]
fn the_compendium_cannot_have_every_name() {
    let temp = Temp::new();
    let project = with_paths(&temp);
    fs::create_dir(project.root().join("Codex")).unwrap();
    let before = super::tests::contents(project.root());
    for name in [
        "",
        " ",
        "research",
        "ARCHIVE",
        "Publications",
        "a/b",
        "..",
        ".x",
        "lexi.yaml",
        "CON",
        "Who?",
    ] {
        let done = project.rename_compendium(name);
        assert!(matches!(done, Err(OperationError::BadName)), "{name}");
    }
    // It has files, so another folder cannot take its place.
    let done = project.rename_compendium("codex");
    assert!(matches!(done, Err(OperationError::Exists)));
    assert!(
        project
            .rename_compendium("Compendium")
            .unwrap()
            .undo
            .is_none()
    );
    assert_eq!(super::tests::contents(project.root()), before);
    // What is written there by hand counts only if it can be a name.
    let yaml = text(&project, "lexi.yaml");
    put_file(
        &project,
        "lexi.yaml",
        &format!("{yaml}compendium: ../out\n"),
    );
    assert_eq!(again(&project).compendium(), "Compendium");
}

#[test]
fn a_folder_that_was_renamed_becomes_the_compendium() {
    let temp = Temp::new();
    let project = with_paths(&temp);
    let root = project.root();
    fs::rename(root.join("Compendium"), root.join("Lore")).unwrap();
    // Lexi has made some of its folders again since.
    fs::create_dir_all(root.join("Compendium/Characters/Major")).unwrap();
    let done = following(&project, |p| p.rename_compendium("Lore"));
    assert!(done.undo.is_none() && done.failed.is_none());
    assert_eq!(again(&project).compendium(), "Lore");
    assert!(!root.join("Compendium").exists());
    assert!(root.join("Lore/Characters/Major/Mara.md").is_file());
}

#[test]
fn a_new_name_of_the_compendium_is_finished_later() {
    for after in 0.. {
        let temp = Temp::new();
        let project = with_paths(&temp);
        let mut index = Index::new(project.root());
        let rename = |p: &Project| p.rename_compendium("Lore");
        let done = stopped(Some(after), || project.following(&mut index, &[], rename));
        let mut project = again(&project);
        if project.has_unfinished_links() {
            project.finish_links(&mut Index::new(project.root()));
            project = again(&project);
        }
        let name = project.compendium();
        assert!(after < 3 || name == "Lore", "{after}");
        assert!(project.root().join(name).is_dir());
        let link = format!("[[{name}/Characters/Major/Mara|M]]\n");
        assert_eq!(text(&project, "Research/a.md"), link, "{after}");
        let restored = new_paths(project.restore(&["Archive/Nora.md"]));
        assert_eq!(
            restored,
            [format!("{name}/Characters/Major/Nora.md")],
            "{after}"
        );
        if done.is_some() {
            assert!(after > 4);
            break;
        }
    }
}

#[test]
fn a_new_name_of_the_compendium_waits_for_the_settings() {
    let temp = Temp::new();
    let project = with_paths(&temp);
    let yaml = text(&project, "lexi.yaml");
    let rename = |p: &Project| p.rename_compendium("Lore");
    // Stopped before `lexi.yaml` had the name.
    for after in 0.. {
        let mut index = Index::new(project.root());
        let done = stopped(Some(after), || project.following(&mut index, &[], rename));
        assert!(done.is_none());
        if project.root().join("Lore").is_dir() {
            break;
        }
    }
    let reopened = || {
        let project = again(&project);
        project.finish_links(&mut Index::new(project.root()));
        again(&project)
    };
    // Lexi cannot write to this one, as if another program held it.
    put_file(&project, "lexi.yaml", "{");
    for _ in 0..2 {
        assert_eq!(reopened().compendium(), "Compendium");
        assert!(project.has_unfinished_links());
        let link = "[[Lore/Characters/Major/Mara|M]]\n";
        assert_eq!(text(&project, "Research/a.md"), link);
        // Other changes meanwhile do not forget it.
        new_paths(following(&again(&project), |p| {
            p.rename("Research/a.md", "b")
        }));
        new_paths(following(&again(&project), |p| {
            p.rename("Research/b.md", "a")
        }));
    }
    put_file(&project, "lexi.yaml", &yaml);
    assert_eq!(reopened().compendium(), "Lore");
    assert!(!project.has_unfinished_links());

    // The user has chosen another name since.
    let journal = r#"{"steps":[],"targets":[],"compendium":["Compendium","Lore"]}"#;
    put_file(&project, "lexi.yaml", &yaml);
    put_file(&project, ".lexi/links.json", journal);
    following(&again(&project), |p| p.rename_compendium("Codex"));
    assert_eq!(reopened().compendium(), "Codex");
}
