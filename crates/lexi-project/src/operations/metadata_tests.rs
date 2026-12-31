//! Tests for what files and folders say about themselves.

use lexi_core::markdown::metadata_of;

use super::tests::{Temp, put_file, stopped, text};
use super::*;

const SCENE: &str = "Publications/Book/a.md";
const BOOK: &str = "Publications/Book";
const BOOK_FILE: &str = "Publications/Book/folder.yaml";

fn undo(project: &Project, done: Done) -> Done {
    project.undo(&done.undo.expect("it can be undone")).unwrap()
}

#[test]
fn a_file_gets_another_abstract_and_tags() {
    let temp = Temp::new();
    let project = temp.project(&[SCENE]);
    put_file(&project, SCENE, "---\ntitle: One\n---\nText\n");
    let before = text(&project, SCENE);
    let done = project
        .change_about(SCENE, AboutChange::Summary("A storm.\nA light. \n"))
        .unwrap();
    let said = || metadata_of(&text(&project, SCENE)).metadata;
    assert_eq!(said().summary.as_deref(), Some("A storm.\nA light."));
    let tags = ["night", " sea ", "Night", ""].map(str::to_owned);
    let tagged = project
        .change_about(SCENE, AboutChange::Tags(&tags))
        .unwrap();
    assert_eq!(said().tags, ["night", "sea"]);
    undo(&project, tagged);
    undo(&project, done);
    assert_eq!(text(&project, SCENE), before);
    let same = project.change_about(SCENE, AboutChange::Summary(" "));
    assert!(same.unwrap().undo.is_none());
}

#[test]
fn a_folder_gets_another_abstract_and_tags() {
    let temp = Temp::new();
    let project = temp.project(&[SCENE]);
    put_file(
        &project,
        BOOK_FILE,
        "order: [a.md] # mine\ntags: [draft]\nx: 1\n",
    );
    let before = text(&project, BOOK_FILE);
    let of_book = || {
        let tree = project.tree();
        let mut all = tree.items.iter().filter_map(|i| i.folder());
        let folder = all.find_map(|f| f.items.iter().find(|i| i.path == BOOK));
        let folder = folder.unwrap().folder().unwrap();
        (folder.summary.clone(), folder.tags.clone())
    };
    let done = project
        .change_about(BOOK, AboutChange::Summary("The first book."))
        .unwrap();
    let tagged = project
        .change_about(BOOK, AboutChange::Tags(&["sea".to_owned()]))
        .unwrap();
    assert_eq!(
        of_book(),
        (Some("The first book.".into()), vec!["sea".into()])
    );
    // Each takes only its own back.
    undo(&project, done);
    assert_eq!(of_book(), (None, vec!["sea".into()]));
    undo(&project, tagged);
    assert_eq!(of_book(), (None, vec!["draft".into()]));
    assert!(text(&project, BOOK_FILE).contains("# mine") && before.contains("# mine"));
    let same = project.change_about(BOOK, AboutChange::Tags(&["draft".to_owned()]));
    assert!(same.unwrap().undo.is_none());

    // One of the fixed folders can have them too, and one that had no folder.yaml.
    let made = project.change_about("Research", AboutChange::Summary("All of them"));
    undo(&project, made.unwrap());
    assert!(!project.root().join("Research/folder.yaml").exists());

    for path in ["../out", "Publications/none", ".lexi"] {
        let change = project.change_about(path, AboutChange::Summary("x"));
        assert!(change.is_err(), "{path}");
    }
    put_file(&project, BOOK_FILE, "order: [a.md\n");
    let damaged = project.change_about(BOOK, AboutChange::Summary("x"));
    assert!(matches!(damaged, Err(OperationError::Damaged)));
    assert_eq!(text(&project, BOOK_FILE), "order: [a.md\n");
}

#[test]
fn a_stop_leaves_the_old_or_the_new_abstract() {
    for after in 0.. {
        let temp = Temp::new();
        let project = temp.project(&[SCENE]);
        put_file(&project, BOOK_FILE, "order: [a.md]\n");
        let change = || {
            project
                .change_about(BOOK, AboutChange::Summary("New"))
                .unwrap()
        };
        let is_done = stopped(Some(after), change).is_some();
        let now = text(&project, BOOK_FILE);
        assert!(now.starts_with("order: [a.md]\n"), "{now}");
        assert_eq!(now.contains("New"), is_done);
        if is_done {
            assert_eq!(after, 1);
            break;
        }
    }
}
