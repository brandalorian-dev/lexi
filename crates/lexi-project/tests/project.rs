//! Tests for creating, opening and reading projects (ADR-0014), on real folders.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use lexi_core::markdown::HeaderProblem;
use lexi_core::style::Setting;
use lexi_core::yaml::Value;
use lexi_project::file::FileError;
use lexi_project::project::{Content, Folder, FolderProblem, Project, ProjectError};
use lexi_project::settings::Settings;
use proptest::prelude::*;

/// A folder for one test, removed when it ends.
struct Temp(PathBuf);

impl Temp {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("lexi-project-{}-{n}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    /// A project with one manuscript, "Book One", that holds "Chapter 1".
    fn project(&self) -> Project {
        Project::create(&self.0, "My Series", Some("Book One"))
            .unwrap()
            .0
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn put(project: &Project, path: &str, text: &str) {
    let path = project.root().join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn at<'a>(tree: &'a Folder, path: &str) -> &'a Folder {
    path.split('/').fold(tree, |folder, name| {
        let item = folder.items.iter().find(|i| i.name == name);
        item.and_then(|i| i.folder())
            .unwrap_or_else(|| panic!("no folder {name} of {path}"))
    })
}

fn names(folder: &Folder) -> Vec<&str> {
    folder.items.iter().map(|i| i.name.as_str()).collect()
}

fn shown(folder: &Folder) -> Vec<&str> {
    folder.items.iter().map(|i| i.shown_name()).collect()
}

#[test]
fn makes_a_project() {
    let temp = Temp::new();
    let (project, first) = Project::create(&temp.0, "My Series", Some("Book One")).unwrap();
    assert_eq!(first.as_deref(), Some("Publications/Book One/Chapter 1.md"));
    let read = |path: &str| fs::read_to_string(project.root().join(path)).unwrap();
    assert_eq!(read("lexi.yaml"), "format: 1\nname: My Series\n");
    assert_eq!(
        read("Publications/Book One/folder.yaml"),
        "order:\n  - Chapter 1.md\n"
    );
    assert_eq!(read("Publications/Book One/Chapter 1.md"), "");

    assert_eq!(Project::open(project.root()).unwrap(), project);
    let tree = project.tree();
    assert_eq!(
        names(&tree),
        ["Publications", "Compendium", "Research", "Archive"]
    );
    assert!(tree.items.iter().all(|i| i.fixed && !i.missing));
    assert_eq!(
        names(at(&tree, "Compendium")),
        [
            "Settings",
            "Characters",
            "Organizations",
            "Systems",
            "Themes"
        ]
    );
    assert_eq!(
        names(at(&tree, "Compendium/Characters")),
        ["Major", "Minor", "Referenced"]
    );
    let book = at(&tree, "Publications/Book One");
    assert_eq!(shown(book), ["Chapter 1"]);
    assert_eq!(book.items[0].path, "Publications/Book One/Chapter 1.md");
    assert!(book.own_order && at(&tree, "Publications").own_order);
    assert!(!at(&tree, "Research").own_order);

    let inside = project.root().join("Publications/Book One/Chapter 1.md");
    assert_eq!(Project::root_of(&inside), Some(project.root()));
    assert_eq!(Project::root_of(&temp.0), None);
}

#[test]
fn never_takes_a_name_that_is_there() {
    let temp = Temp::new();
    fs::create_dir(temp.0.join("my series")).unwrap();
    let result = Project::create(&temp.0, "My Series", None);
    assert!(matches!(result, Err(ProjectError::Exists)));
    assert_eq!(fs::read_dir(&temp.0).unwrap().count(), 1);
    let nowhere = Project::create(&temp.0.join("no"), "x", None);
    assert!(matches!(
        nowhere,
        Err(ProjectError::File(FileError::Missing))
    ));
}

#[test]
fn names_that_cannot_be_on_disk_are_kept_as_titles() {
    let temp = Temp::new();
    let (project, _) = Project::create(&temp.0, "Who? Me: a series", Some("Book 1: War")).unwrap();
    assert_eq!(project.root().file_name().unwrap(), "Who Me - a series");
    assert_eq!(project.name(), "Who? Me: a series");
    let book = "Publications/Book 1 - War";
    put(
        &project,
        &format!("{book}/Who is there.md"),
        "\u{feff}---\r\ntags: [a]\r\ntitle: \"Who is there?\"\r\n---\r\n\r\nText\r\n",
    );
    // Not the full form of the name on disk, so it is not Lexi's.
    put(
        &project,
        &format!("{book}/storm.md"),
        "---\ntitle: The lighthouse\n---\n",
    );
    put(
        &project,
        &format!("{book}/broken.md"),
        "---\ntitle: a: b\n---\n",
    );
    put(&project, &format!("{book}/open.md"), "---\ntitle: open?\n");
    let project = Project::open(project.root()).unwrap();
    let tree = project.tree();
    assert_eq!(shown(at(&tree, "Publications")), ["Book 1: War"]);
    assert_eq!(
        shown(at(&tree, book)),
        ["Chapter 1", "broken", "open", "storm", "Who is there?"]
    );
}

#[test]
fn follows_the_order_and_hides_nothing() {
    let temp = Temp::new();
    let project = temp.project();
    let book = "Publications/Book One";
    for name in [
        "b.md",
        "a.md",
        "Scene 10.md",
        "Scene 2.md",
        "map.png",
        "Part/x.md",
    ] {
        put(&project, &format!("{book}/{name}"), "");
    }
    put(&project, &format!("{book}/.hidden.md"), "");
    put(
        &project,
        &format!("{book}/folder.yaml"),
        "order: [b.md, gone.md, SCENE 10.md, b.md, chapter 1.md]\n",
    );
    let tree = project.tree();
    assert_eq!(
        names(at(&tree, book)),
        [
            "b.md",
            "Scene 10.md",
            "Chapter 1.md",
            "Part",
            "a.md",
            "map.png",
            "Scene 2.md"
        ]
    );
    let map = &at(&tree, book).items[5];
    assert_eq!(
        (map.shown_name(), &map.content),
        ("map.png", &Content::Other)
    );

    // Elsewhere the names decide until there is an order.
    put(&project, "Research/b.md", "");
    put(&project, "Research/a.md", "");
    assert_eq!(shown(at(&project.tree(), "Research")), ["a", "b"]);
    put(&project, "Research/folder.yaml", "order:\n- b.md\n");
    let tree = project.tree();
    assert!(at(&tree, "Research").own_order);
    assert_eq!(shown(at(&tree, "Research")), ["b", "a"]);
}

#[test]
fn a_damaged_file_does_not_stop_the_project() {
    let temp = Temp::new();
    let project = temp.project();
    put(&project, "Publications/Book One/b.md", "");
    for bad in ["order: [", "order: storm.md", "- a", "order: a\norder: b"] {
        put(&project, "Publications/Book One/folder.yaml", bad);
        let tree = project.tree();
        let book = at(&tree, "Publications/Book One");
        assert_eq!(book.problems, [FolderProblem::Order], "{bad}");
        assert_eq!(shown(book), ["b", "Chapter 1"], "{bad}");
    }
    put(&project, "lexi.yaml", "name: a: b");
    let opened = Project::open(project.root()).unwrap();
    assert!(!opened.is_readable());
    assert_eq!(opened.name(), "My Series");
}

#[test]
fn opens_only_projects_it_knows() {
    let temp = Temp::new();
    assert!(matches!(
        Project::open(&temp.0),
        Err(ProjectError::NotAProject)
    ));
    let project = temp.project();
    for format in ["2", "1.5", "\"3\""] {
        put(&project, "lexi.yaml", &format!("format: {format}\n"));
        let result = Project::open(project.root());
        assert!(matches!(result, Err(ProjectError::Newer)), "{format}");
    }
    put(&project, "lexi.yaml", "");
    assert_eq!(Project::open(project.root()).unwrap().name(), "My Series");
}

#[test]
fn shows_fixed_folders_that_are_gone() {
    let temp = Temp::new();
    let project = temp.project();
    fs::remove_dir_all(project.root().join("Compendium")).unwrap();
    fs::remove_dir(project.root().join("Archive")).unwrap();
    put(&project, "Images/a.png", "");
    let tree = project.tree();
    assert_eq!(
        names(&tree),
        [
            "Publications",
            "Compendium",
            "Research",
            "Archive",
            "Images"
        ]
    );
    let missing: Vec<bool> = tree.items.iter().map(|i| i.missing).collect();
    assert_eq!(missing, [false, true, false, true, false]);
    assert!(!tree.items[4].fixed);
    let major = &at(&tree, "Compendium/Characters").items[0];
    assert_eq!(major.path, "Compendium/Characters/Major");
    assert!(major.fixed && major.missing);
}

#[test]
fn opens_a_project_whose_file_is_damaged() {
    let temp = Temp::new();
    let project = temp.project();
    let file = project.root().join("lexi.yaml");
    for bad in [&b"name: Caf\xe9\n"[..], b"format: 1\nname: A\nname: B\n"] {
        fs::write(&file, bad).unwrap();
        let opened = Project::open(project.root()).unwrap();
        assert!(!opened.is_readable(), "{bad:?}");
        assert_eq!(opened.name(), "My Series");
        assert_eq!(opened.tree(), project.tree());
    }
    fs::write(&file, "format: 1\nname: null\n").unwrap();
    let opened = Project::open(project.root()).unwrap();
    assert!(opened.is_readable());
    assert_eq!(opened.name(), "My Series");
}

#[test]
fn keeps_a_style_for_all_files() {
    let temp = Temp::new();
    let mut project = temp.project();
    let file = project.root().join("lexi.yaml");
    let plain = fs::read_to_string(&file).unwrap() + "kinds: [a, b] # mine\n";
    fs::write(&file, &plain).unwrap();
    let on_disk = || fs::read_to_string(&file).unwrap();

    let changes = [(Setting::Size, Some("14")), (Setting::Indent, Some("5mm"))];
    project.set_style(&changes).unwrap();
    let styled = format!("{plain}style:\n  size: 14pt\n  indent: 5mm\n");
    assert_eq!(on_disk(), styled);
    let size = |p: &Project| p.style().style.text(Setting::Size);
    assert_eq!(size(&project).as_deref(), Some("14pt"));
    assert_eq!(
        size(&Project::open(project.root()).unwrap()),
        size(&project)
    );

    // One value that Lexi cannot use: nothing is written.
    let changes = [(Setting::Size, Some("15")), (Setting::Indent, Some("9in"))];
    let refused = project.set_style(&changes);
    assert!(matches!(refused, Err(ProjectError::BadValue)));
    assert_eq!(on_disk(), styled);

    // Lexi's own default is not written.
    let changes = [(Setting::Size, Some("12pt")), (Setting::Indent, None)];
    project.set_style(&changes).unwrap();
    assert_eq!(on_disk(), plain);

    fs::write(&file, "name: a: b\n").unwrap();
    let refused = project.set_style(&[(Setting::Size, Some("14pt"))]);
    assert!(matches!(refused, Err(ProjectError::Damaged)));
    assert_eq!(on_disk(), "name: a: b\n");
    let problem = Project::open(project.root()).unwrap().style().problem;
    assert_eq!(problem, Some(HeaderProblem::Invalid));
    fs::remove_file(&file).unwrap();
    let refused = project.set_style(&[(Setting::Size, Some("14pt"))]);
    assert!(matches!(refused, Err(ProjectError::NotAProject)));
    assert!(!file.exists());
}

#[test]
fn nothing_is_shown_without_a_name() {
    let temp = Temp::new();
    let (project, first) = Project::create(&temp.0, " ", Some("")).unwrap();
    assert_eq!(project.name(), "Untitled");
    assert_eq!(first.as_deref(), Some("Publications/Untitled/Chapter 1.md"));
    put(&project, "Research/Untitled.md", "---\ntitle: \"\"\n---\n");
    let tree = project.tree();
    assert_eq!(shown(at(&tree, "Publications")), ["Untitled"]);
    assert_eq!(shown(at(&tree, "Research")), ["Untitled"]);
}

#[test]
fn a_folder_may_have_the_name_of_lexis_files() {
    let temp = Temp::new();
    let (project, _) = Project::create(&temp.0, "x", Some("folder.yaml")).unwrap();
    // Made by another program.
    put(&project, "Research/folder.yaml/a.md", "");
    let tree = project.tree();
    let publications = at(&tree, "Publications");
    assert_eq!(names(publications), ["_folder.yaml"]);
    assert_eq!(shown(publications), ["folder.yaml"]);
    assert_eq!(names(at(&tree, "Research")), ["folder.yaml"]);
    assert_eq!(at(&tree, "Research").problems, []);
}

#[test]
fn fixed_folders_are_known_in_any_case() {
    let temp = Temp::new();
    let project = temp.project();
    let root = project.root();
    // In two steps, as Windows takes both names for the same.
    for (from, to) in [("Publications", "publications"), ("Research", "RESEARCH")] {
        fs::rename(root.join(from), root.join("x")).unwrap();
        fs::rename(root.join("x"), root.join(to)).unwrap();
    }
    let tree = project.tree();
    assert_eq!(
        names(&tree),
        ["publications", "Compendium", "RESEARCH", "Archive"]
    );
    assert!(tree.items.iter().all(|i| i.fixed && !i.missing));
    assert!(at(&tree, "publications").own_order);
    let book = at(&tree, "publications/Book One");
    assert_eq!(book.items[0].path, "publications/Book One/Chapter 1.md");
}

#[test]
fn a_file_with_the_name_of_a_fixed_folder_is_shown_once() {
    let temp = Temp::new();
    let project = temp.project();
    fs::remove_dir(project.root().join("Research")).unwrap();
    put(&project, "research", "");
    assert_eq!(
        names(&project.tree()),
        ["Publications", "Compendium", "Archive", "research"]
    );
}

#[cfg(unix)]
#[test]
fn a_fixed_folder_can_be_a_link() {
    let temp = Temp::new();
    let project = temp.project();
    let elsewhere = temp.0.join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    fs::remove_dir(project.root().join("Research")).unwrap();
    std::os::unix::fs::symlink(&elsewhere, project.root().join("Research")).unwrap();
    let tree = project.tree();
    assert_eq!(
        names(&tree),
        ["Publications", "Compendium", "Research", "Archive"]
    );
    let research = &tree.items[2];
    assert!(research.fixed && !research.missing);
    assert_eq!(research.content, Content::FolderLink);
}

#[cfg(unix)]
#[test]
fn does_not_follow_links_to_folders() {
    use std::ffi::OsStr;
    use std::os::unix::{ffi::OsStrExt, fs::symlink};
    let temp = Temp::new();
    let project = temp.project();
    let research = project.root().join("Research");
    symlink(project.root(), research.join("loop")).unwrap();
    symlink(research.join("gone.md"), research.join("dead.md")).unwrap();
    fs::write(research.join(OsStr::from_bytes(b"caf\xe9.md")), "").unwrap();
    fs::write(research.join("folder.yaml"), "order: storm.md").unwrap();
    let tree = project.tree();
    let research = at(&tree, "Research");
    assert_eq!(names(research), ["loop", "dead.md"]);
    assert_eq!(research.items[0].content, Content::FolderLink);
    assert_eq!(research.items[1].content, Content::Other);
    assert_eq!(
        research.problems,
        [FolderProblem::Names, FolderProblem::Order]
    );
}

#[test]
fn settings_keep_the_rest_of_the_file() {
    let temp = Temp::new();
    let path = temp.0.join("folder.yaml");
    let before = "\u{feff}# mine\r\ncolor: red # c\r\n";
    fs::write(&path, before).unwrap();
    let mut settings = Settings::read(&path).unwrap();
    let order = Value::List(vec!["a.md".to_owned()]);
    settings.set("order", Some(&order)).unwrap();
    settings.write(&path).unwrap();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        format!("{before}order:\r\n  - a.md\r\n")
    );
    settings.set("order", None).unwrap();
    settings.write(&path).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
    // Changed by another program since.
    fs::write(&path, "color: blue\n").unwrap();
    settings.set("order", Some(&order)).unwrap();
    assert!(matches!(settings.write(&path), Err(FileError::Changed)));
    assert_eq!(fs::read_to_string(&path).unwrap(), "color: blue\n");
}

/// The files on disk that the tree must show.
fn on_disk(root: &Path, place: &str, out: &mut BTreeSet<String>) {
    for entry in fs::read_dir(root.join(place)).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        let path = format!("{place}/{name}");
        if root.join(&path).is_dir() {
            on_disk(root, &path, out);
        } else if name != "folder.yaml" {
            out.insert(path);
        }
    }
}

fn in_tree(folder: &Folder, out: &mut Vec<String>) {
    for item in &folder.items {
        match &item.content {
            Content::Folder(inside) => in_tree(inside, out),
            _ => out.push(item.path.clone()),
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// Whatever `folder.yaml` holds, every file is shown exactly once.
    #[test]
    fn every_file_is_shown_once(
        files in prop::collection::btree_set("(p/|q/)?[a-e]{1,2}\\.(md|png)", 0..8),
        order in prop::collection::vec("([a-e]{1,2}\\.(md|png)|p|q|x)", 0..10),
        noise in prop::option::of("[ -~]{0,20}"),
    ) {
        let temp = Temp::new();
        let project = temp.project();
        let book = "Publications/Book One";
        for file in &files {
            put(&project, &format!("{book}/{file}"), "");
        }
        let list: String = order.iter().map(|n| format!("- {n}\n")).collect();
        let text = format!("order:\n{list}{}", noise.unwrap_or_default());
        put(&project, &format!("{book}/folder.yaml"), &text);
        let tree = project.tree();
        let mut found = Vec::new();
        in_tree(&tree, &mut found);
        let mut expected = BTreeSet::new();
        on_disk(project.root(), "Publications", &mut expected);
        found.sort();
        prop_assert_eq!(found, expected.into_iter().collect::<Vec<_>>());
    }
}
