//! Tests for the moments of a project.

use lexi_core::markdown::metadata_of;

use super::tests::{Temp, contents, put_file, stopped, text};
use super::*;
use crate::index::{Index, listed};

const MARA: &str = "Compendium/Characters/Major/Mara.md";
const TOM: &str = "Compendium/Characters/Minor/Tom.md";
const SCENE: &str = "Publications/Book/a.md";
const PLAIN: &str = "Publications/Book/b.md";
const BOOK: &str = "Publications/Book";

fn story(temp: &Temp) -> Project {
    let project = temp.project(&[
        SCENE,
        PLAIN,
        MARA,
        TOM,
        "Compendium/Settings/Periods/war.md",
    ]);
    put_file(
        &project,
        PROJECT_FILE,
        "format: 1\nname: P\nmoments: # mine\n  - War\n  - Book 1\n  - book 1\n  - Earlier\n  - Book 2\n",
    );
    put_file(
        &project,
        "Publications/Book/folder.yaml",
        "order: [a.md, b.md]\ntags: [draft, book 1]\nx: 1\n",
    );
    put_file(
        &project,
        SCENE,
        "---\ntags: [War, Book 1, night]\n---\nOne\n",
    );
    put_file(
        &project,
        MARA,
        "---\nnames:\n  - name: Voss\n    until: Book 1\nhistory:\n  - until: Book 1\n    note: Married\n    fields:\n      Age: 24\n      Role: Keeper\n  - until: Book 2\n    fields:\n      Age: 30\n---\n",
    );
    put_file(
        &project,
        TOM,
        "---\ntags: [Book 1]\nlinks:\n  - to: '[[Mara]]'\n    kind: friend of\n    after: The storm\n---\n",
    );
    Project::open(project.root()).unwrap()
}

fn change(project: &Project, change: MomentChange) -> Result<Done> {
    project.change_moments(&mut Index::new(project.root()), change)
}

fn moments(project: &Project) -> Vec<String> {
    Project::open(project.root()).unwrap().moments().to_vec()
}

fn undo(project: &Project, done: Done) -> Done {
    project.undo(&done.undo.expect("it can be undone")).unwrap()
}

#[test]
fn the_list_can_be_changed() {
    let temp = Temp::new();
    let project = story(&temp);
    assert_eq!(moments(&project), ["War", "Book 1", "Book 2"]);
    let before = contents(project.root());

    let done = change(&project, MomentChange::Add(" Book 3 ")).unwrap();
    assert_eq!(moments(&project), ["War", "Book 1", "Book 2", "Book 3"]);
    undo(&project, done);
    assert_eq!(moments(&project), ["War", "Book 1", "Book 2"]);
    for (name, to, wanted) in [
        ("book 2", 0, ["Book 2", "War", "Book 1"]),
        ("Book 2", 9, ["War", "Book 1", "Book 2"]),
        ("War", 1, ["Book 1", "War", "Book 2"]),
    ] {
        change(&project, MomentChange::Move(name, to)).unwrap();
        assert_eq!(moments(&project), wanted);
    }
    put_file(
        &project,
        PROJECT_FILE,
        &before[&project.root().join(PROJECT_FILE)],
    );
    let same = change(&project, MomentChange::Move("War", 0)).unwrap();
    assert!(same.undo.is_none());

    let refused = |c| change(&project, c).unwrap_err();
    assert!(matches!(
        refused(MomentChange::Add("war")),
        OperationError::Exists
    ));
    for name in ["", " ", "earlier", "a\nb"] {
        assert!(matches!(
            refused(MomentChange::Add(name)),
            OperationError::BadName
        ));
    }
    let rename = MomentChange::Rename("War", "Book 2");
    assert!(matches!(refused(rename), OperationError::Exists));
    let remove = MomentChange::Remove("Book 1", None);
    assert!(matches!(refused(remove), OperationError::InUse));
    let remove = MomentChange::Remove("Book 1", Some("book 1"));
    assert!(matches!(refused(remove), OperationError::NoMoment));
    let unknown = MomentChange::Rename("Nothing", "a");
    assert!(matches!(refused(unknown), OperationError::NoMoment));
    assert_eq!(contents(project.root()), before);

    // A list that Lexi does not understand stays as it is.
    put_file(&project, PROJECT_FILE, "format: 1\nmoments: {a: b}\n");
    assert!(matches!(
        refused(MomentChange::Add("a")),
        OperationError::Damaged
    ));
}

#[test]
fn a_moment_that_is_not_used_goes() {
    let temp = Temp::new();
    let project = story(&temp);
    put_file(&project, SCENE, "One\n");
    let done = change(&project, MomentChange::Remove("war", None)).unwrap();
    assert_eq!(moments(&project), ["Book 1", "Book 2"]);
    undo(&project, done);
    assert_eq!(moments(&project), ["War", "Book 1", "Book 2"]);
}

#[test]
fn a_new_name_goes_everywhere_and_comes_back() {
    let temp = Temp::new();
    let project = story(&temp);
    // The list is written as Lexi does it, with each once.
    change(&project, MomentChange::Move("Book 2", 0)).unwrap();
    change(&project, MomentChange::Move("Book 2", 9)).unwrap();
    let before = contents(project.root());
    let done = change(&project, MomentChange::Rename("book 1", "The first year")).unwrap();
    assert_eq!(done.notices, []);
    assert_eq!(
        done.moments,
        Some(("Book 1".into(), "The first year".into()))
    );
    assert_eq!(done.moved.len(), 3);
    assert_eq!(moments(&project), ["War", "The first year", "Book 2"]);
    for (path, text) in contents(project.root()) {
        assert!(!text.to_lowercase().contains("book 1"), "{path:?}: {text}");
    }
    let folder = text(&project, "Publications/Book/folder.yaml");
    assert_eq!(folder.matches("The first year").count(), 1);
    assert!(folder.contains("x: 1"));

    let undone = undo(&project, done);
    assert_eq!(
        undone.moments,
        Some(("The first year".into(), "Book 1".into()))
    );
    assert_eq!(undone.moved.len(), 3);
    let mut after = contents(project.root());
    // A list of tags is written in lines once it has changed.
    let folder = project.root().join("Publications/Book/folder.yaml");
    assert!(after[&folder].contains("- book 1"));
    after.insert(folder.clone(), before[&folder].clone());
    let scene = project.root().join(SCENE);
    assert_eq!(
        metadata_of(&after[&scene]).metadata,
        metadata_of(&before[&scene]).metadata
    );
    after.insert(scene.clone(), before[&scene].clone());
    let tom = project.root().join(TOM);
    after.insert(tom.clone(), before[&tom].clone());
    assert_eq!(after, before);

    // Only other upper and lower case.
    change(&project, MomentChange::Rename("War", "WAR")).unwrap();
    assert_eq!(moments(&project), ["WAR", "Book 1", "Book 2"]);
    assert!(text(&project, SCENE).contains("WAR"));
}

#[test]
fn another_moment_takes_the_place() {
    let temp = Temp::new();
    let project = story(&temp);
    let before = text(&project, MARA);
    let done = change(&project, MomentChange::Remove("Book 1", Some("Book 2"))).unwrap();
    assert_eq!(moments(&project), ["War", "Book 2"]);
    let history = metadata_of(&text(&project, MARA)).metadata.history;
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].fields[0].value.as_deref(), Some("30"));
    undo(&project, done);
    assert_eq!(text(&project, MARA), before);
    assert_eq!(moments(&project), ["War", "Book 1", "Book 2"]);

    let done = change(&project, MomentChange::Remove("Book 1", Some("earlier"))).unwrap();
    assert!(text(&project, MARA).contains("until: Earlier"));
    // A file that has changed since keeps what it has.
    put_file(&project, MARA, "other");
    undo(&project, done);
    assert_eq!(text(&project, MARA), "other");
    assert!(moments(&project).contains(&"Book 1".to_owned()));
}

#[test]
fn a_file_that_cannot_follow_keeps_its_moment() {
    let temp = Temp::new();
    let project = story(&temp);
    let done = change(&project, MomentChange::Rename("Book 1", "One")).unwrap();
    assert_eq!(done.notices, []);
    let read = std::fs::metadata(project.root().join(MARA))
        .unwrap()
        .permissions();
    let mut locked = read.clone();
    locked.set_readonly(true);
    std::fs::set_permissions(project.root().join(MARA), locked).unwrap();
    let done = change(&project, MomentChange::Rename("One", "Two")).unwrap();
    assert_eq!(done.notices, [Notice::Moments(MARA.into())]);
    assert_eq!(moments(&project), ["War", "One", "Two", "Book 2"]);
    std::fs::set_permissions(project.root().join(MARA), read).unwrap();
    // Doing it again does the rest.
    change(&project, MomentChange::Remove("One", Some("Two"))).unwrap();
    assert_eq!(moments(&project), ["War", "Two", "Book 2"]);
    assert!(text(&project, MARA).contains("until: Two"));
}

#[test]
fn what_cannot_be_read_keeps_its_moment() {
    let broken = "---\nhistory:\n  - until: Book 1\n  - note: a\n---\n";
    let folder = "Publications/Book/folder.yaml";
    for (file, notice, text) in [
        (folder, BOOK, "order: {a: 1}\ntags: [Book 1]\n"),
        (folder, BOOK, "tags: {a: Book 1}\n"),
        (folder, BOOK, "tags: [Book 1\n"),
        (MARA, MARA, broken),
        (MARA, MARA, "---\nhistory: [Book 1\n---\n"),
    ] {
        let temp = Temp::new();
        let project = story(&temp);
        for (path, blank) in [(folder, "x: 1\n"), (SCENE, ""), (TOM, ""), (MARA, "")] {
            put_file(&project, path, blank);
        }
        put_file(&project, file, text);
        let remove = MomentChange::Remove("Book 1", None);
        let refused = change(&project, remove).unwrap_err();
        assert!(matches!(refused, OperationError::InUse), "{text}");
        let done = change(&project, MomentChange::Rename("Book 1", "One")).unwrap();
        assert_eq!(done.notices, [Notice::Moments(notice.into())], "{text}");
        assert_eq!(moments(&project), ["War", "Book 1", "One", "Book 2"]);
        undo(&project, done);
        assert_eq!(moments(&project), ["War", "Book 1", "Book 2"]);
    }
}

#[test]
fn undoing_leaves_what_had_the_other_moment() {
    let temp = Temp::new();
    let project = story(&temp);
    put_file(&project, SCENE, "---\ntags:\n  - Book 1\n---\nOne\n");
    put_file(&project, PLAIN, "---\ntags:\n  - Book 2\n---\nTwo\n");
    let done = change(&project, MomentChange::Remove("Book 1", Some("Book 2"))).unwrap();
    assert_eq!(done.moments_in, None);
    let undone = undo(&project, done);
    // Mara had both, and got the old text back.
    let only = undone.moments_in.unwrap();
    assert!(only.contains(&SCENE.to_owned()));
    assert!(!only.contains(&PLAIN.to_owned()) && !only.contains(&MARA.to_owned()));
    assert!(text(&project, PLAIN).contains("Book 2"));

    // With a name that nothing had, any open document can follow.
    let done = change(&project, MomentChange::Rename("Book 1", "One")).unwrap();
    assert_eq!(undo(&project, done).moments_in, None);
    // Only a file knows this one, not the list.
    let done = change(&project, MomentChange::Rename("Book 1", "The storm")).unwrap();
    let only = undo(&project, done).moments_in.unwrap();
    assert!(only.contains(&SCENE.to_owned()));
}

#[test]
fn the_old_name_comes_back_to_a_file_that_was_edited() {
    let temp = Temp::new();
    let project = story(&temp);
    put_file(&project, SCENE, "---\ntags: [Book 1, night]\n---\nOne\n");
    let done = change(&project, MomentChange::Rename("Book 1", "One")).unwrap();
    let edited = text(&project, SCENE).replace("\nOne\n", "\nOne more\n");
    put_file(&project, SCENE, &edited);
    let undone = undo(&project, done);
    assert_eq!(undone.notices, []);
    let now = text(&project, SCENE);
    assert!(
        now.contains("- Book 1") && now.contains("One more"),
        "{now}"
    );
    assert_eq!(moments(&project), ["War", "Book 1", "Book 2"]);
}

#[test]
fn a_moment_counts_wherever_a_new_name_is_stopped() {
    for after in 0.. {
        let temp = Temp::new();
        let project = story(&temp);
        let rename = || change(&project, MomentChange::Rename("Book 1", "One")).unwrap();
        let is_done = stopped(Some(after), rename).is_some();
        let list = moments(&project);
        for path in [MARA, SCENE] {
            let metadata = metadata_of(&text(&project, path)).metadata;
            let named = ["Book 1", "One"].iter();
            let mut named = named.filter(|m| metadata.has_moment(m, true));
            let name = named.next().expect("it has one of them");
            assert!(list.iter().any(|m| m == name), "{after}: {list:?} {name}");
        }
        if is_done {
            assert!(after > 5);
            break;
        }
    }
}

#[test]
fn files_and_folders_take_place_at_a_moment() {
    let temp = Temp::new();
    let project = story(&temp);
    let before = text(&project, SCENE);
    let done = project.set_moment(SCENE, Some("book 2")).unwrap();
    let tags = |path| metadata_of(&text(&project, path)).metadata.tags;
    assert_eq!(tags(SCENE), ["Book 2", "night"]);
    undo(&project, done);
    assert_eq!(text(&project, SCENE), before);
    project.set_moment(SCENE, None).unwrap();
    assert_eq!(tags(SCENE), ["night"]);

    let of_book = || {
        let tree = project.tree();
        let mut all = tree.items.iter().filter_map(|i| i.folder());
        let folder = all.find_map(|f| f.items.iter().find(|i| i.path == BOOK));
        folder.unwrap().folder().unwrap().tags.clone()
    };
    assert_eq!(of_book(), ["draft", "book 1"]);
    let done = project.set_moment(BOOK, Some("War")).unwrap();
    assert_eq!(of_book(), ["draft", "War"]);
    undo(&project, done);
    assert_eq!(of_book(), ["draft", "book 1"]);
    let same = project.set_moment(BOOK, Some("Book 1")).unwrap();
    // It is written as the list has it.
    assert!(same.undo.is_some());
    assert!(
        project
            .set_moment(BOOK, Some("Book 1"))
            .unwrap()
            .undo
            .is_none()
    );
    for path in ["../out", "Publications/none", ".lexi"] {
        assert!(project.set_moment(path, Some("War")).is_err(), "{path}");
    }
    assert!(matches!(
        project.set_moment(SCENE, Some("x")),
        Err(OperationError::NoMoment)
    ));
}

#[test]
fn says_what_has_a_moment() {
    let temp = Temp::new();
    let project = story(&temp);
    let mut index = Index::new(project.root());
    index.update(listed(&project.tree()));
    let names = |files: &[crate::index::Listed]| {
        let names = files.iter().map(|f| f.shown_name().to_owned());
        names.collect::<Vec<_>>().join(" ")
    };
    let used = index.moments(project.moments()).into_iter();
    let shown: Vec<_> = used
        .map(|m| {
            let period = m.period.map(|p| p.path);
            let is_new = if m.listed { "" } else { "?" };
            format!(
                "{}{is_new}: {} | {} | {}",
                m.name,
                names(&m.files),
                names(&m.profiles),
                period.unwrap_or_default()
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            "War: a |  | Compendium/Settings/Periods/war.md",
            "Book 1: a | Mara | ",
            "Book 2:  | Mara | ",
            "The storm?:  | Tom | ",
        ]
    );
}
