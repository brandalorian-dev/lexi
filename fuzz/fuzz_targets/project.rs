//! Whatever `lexi.yaml` and the `folder.yaml` files of a project hold, no operation loses or
//! hides a file, puts one outside the project, or writes to a file it does not understand
//! (ADR-0014), and every link that led to a file still does (ADR-0018). Deleting is left out: it would fill the system's recycle bin.
//!
//! Run it with `-len_control=0`. libFuzzer starts with inputs of a few bytes otherwise, and
//! those hold no operations. `taskset -c 0` makes it several times faster, as Lexi then reads
//! the tree in one thread.
#![no_main]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use lexi_core::metadata::{Times, same_moment};
use lexi_project::index::{Index, Target, listed};
use lexi_project::operations::{
    AboutChange, Action, Done, EntryChange, LinksTo, MomentChange, NameChange, Notice,
    OperationError, Place,
};
use lexi_project::project::{Content, Folder, FolderProblem, Project};
use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;

const FILES: [&str; 8] = [
    "Publications/Book/a.md",
    "Publications/Book/b.md",
    "Publications/Book/Part/c.md",
    "Compendium/Themes/t.md",
    "Research/d.md",
    "Archive/e.md",
    "Archive/x.md",
    "Archive/Old/o.md",
];
/// Where the `folder.yaml` files are.
const FOLDERS: [&str; 5] = [
    "Publications",
    "Publications/Book",
    "Publications/Book/Part",
    "Archive",
    "Research",
];
/// Headers of files, by their number; the rest has none.
const HEADERS: [&str; 5] = [
    "tags: [War, x, Book 1]",
    "tags: [book 1]\nhistory:\n  - until: Book 1\n    note: n # c\n    fields:\n      Age: 24\n  - until: War\n    fields: {Age: 20, b: [1]}",
    "names:\n  - name: A\n    until: War\n    after: 'BOOK 1'\nlinks:\n  - to: '[[a]]'\n    until: x\n",
    "history:\n  - {until: x, note: a}\n  - {until: War, note: b, q: 1}\n  - {until: war, note: c}",
    "history: [{until: War}]\ntags: a: b",
];
const MOMENTS: [&str; 6] = ["War", "Book 1", "Book 2", "x", "Earlier", "Late: 1"];

/// What the files can be about, besides anything else.
const NAMES: [&str; 16] = [
    "Lore",
    "Compendium",
    "Who?",
    "n: 1",
    "a.md",
    "b.md",
    "A.md",
    "Part",
    "e.md",
    "x.md",
    "Old",
    "gone.md",
    "Publications/Book",
    "Research",
    "../out",
    "/tmp",
];

/// Links in the files.
const LINKS: [&str; 8] = [
    "[[a]]",
    "[[Book/b|b]]",
    "[[c#x]]",
    "[[t]]",
    "[[Research/d.md]]",
    "[[e]]",
    "[[o]]",
    "[[Who]]",
];

#[derive(Arbitrary, Debug)]
enum Name<'a> {
    Known(u8),
    Any(&'a str),
}

impl Name<'_> {
    fn text(&self) -> &str {
        match self {
            Self::Known(i) => NAMES[usize::from(*i) % NAMES.len()],
            Self::Any(text) => text,
        }
    }

    /// In double quotes, with what would end them left out.
    fn quoted(&self) -> String {
        let is_safe = |c: &char| !c.is_control() && !matches!(c, '"' | '\\');
        let text: String = self.text().chars().filter(is_safe).collect();
        format!("\"{text}\"")
    }
}

#[derive(Arbitrary, Debug)]
struct Record<'a> {
    name: Name<'a>,
    from: Option<Name<'a>>,
    after: Option<Name<'a>>,
    was: Option<Name<'a>>,
}

#[derive(Arbitrary, Debug)]
enum FolderFile<'a> {
    None,
    Any(&'a str),
    Order(Vec<Name<'a>>, &'a str),
    Archived(Vec<Record<'a>>, &'a str),
}

impl FolderFile<'_> {
    fn text(&self) -> Option<String> {
        match self {
            Self::None => None,
            Self::Any(text) => Some((*text).to_owned()),
            Self::Order(names, rest) => {
                let lines: String = names
                    .iter()
                    .map(|n| format!("  - {}\n", n.quoted()))
                    .collect();
                Some(format!("order:\n{lines}{rest}"))
            }
            Self::Archived(records, rest) => {
                let mut text = String::from("archived:\n");
                for r in records {
                    text += &format!("  - name: {}\n", r.name.quoted());
                    for (key, value) in [("from", &r.from), ("after", &r.after), ("was", &r.was)] {
                        if let Some(value) = value {
                            text += &format!("    {key}: {}\n", value.quoted());
                        }
                    }
                }
                Some(text + rest)
            }
        }
    }
}

#[derive(Arbitrary, Debug)]
enum Op<'a> {
    File(u8, Name<'a>, u8),
    Folder(u8, Name<'a>, u8),
    Rename(u8, Name<'a>),
    Move([u8; 2], u8, Option<u8>),
    Archive([u8; 2]),
    Restore([u8; 2]),
    Sort(u8),
    /// A file gets another name or goes to the Archive, and what links to it show changes.
    Entry(u8, u8, Name<'a>, &'a str),
    /// Another name for the Compendium.
    Compendium(Name<'a>),
    AddMoment(&'a str),
    MoveMoment(u8, u8),
    RenameMoment(u8, u8),
    RemoveMoment(u8, Option<u8>),
    SetMoment(u8, bool, Option<u8>),
    /// Another abstract, or other tags, of an item or a folder.
    Summary(u8, bool, &'a str),
    Tags(u8, bool, [Name<'a>; 2]),
}

fn moment(i: u8) -> &'static str {
    MOMENTS[usize::from(i) % MOMENTS.len()]
}

#[derive(Arbitrary, Debug)]
struct Input<'a> {
    /// Each with whether it is undone.
    ops: [(Op<'a>, bool); 3],
    folders: [FolderFile<'a>; 5],
    /// The links in each file, one for each bit.
    links: [u8; 8],
    headers: [u8; 8],
    /// The moments that `lexi.yaml` lists, one for each bit.
    moments: u8,
    /// `lexi.yaml`; without one it is as Lexi writes it.
    project: Option<&'a str>,
}

/// An empty folder, in memory where there is such a place.
fn fresh() -> &'static Path {
    static FOLDER: OnceLock<PathBuf> = OnceLock::new();
    let folder = FOLDER.get_or_init(|| {
        let memory = Path::new("/dev/shm");
        let parent = if memory.is_dir() {
            memory.to_owned()
        } else {
            std::env::temp_dir()
        };
        parent.join(format!("lexi-fuzz-{}", std::process::id()))
    });
    let _ = fs::remove_dir_all(folder);
    fs::create_dir(folder).unwrap();
    folder
}

/// The items of the tree, and the texts of its files.
#[derive(Default)]
struct Seen {
    items: Vec<String>,
    folders: Vec<(String, Vec<String>)>,
    texts: Vec<String>,
    /// All that is in each file, with where it is.
    files: Vec<(String, Vec<u8>)>,
    /// The contents of each `folder.yaml` that Lexi does not understand.
    damaged: Vec<Vec<u8>>,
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
        self.folders.push((path.to_owned(), names));
        for problem in &folder.problems {
            assert_eq!(*problem, FolderProblem::Order, "{path}");
            let file = project.root().join(path).join("folder.yaml");
            self.damaged.push(fs::read(file).unwrap());
        }
        for item in &folder.items {
            if !item.fixed {
                self.items.push(item.path.clone());
            }
            match &item.content {
                Content::Folder(inside) => self.add(project, &item.path, inside),
                _ => {
                    let file = project.root().join(&item.path);
                    self.texts.extend(body(&file));
                    self.files
                        .push((item.path.clone(), fs::read(file).unwrap()));
                }
            }
        }
    }

    fn item(&self, i: u8) -> &str {
        &self.items[usize::from(i) % self.items.len()]
    }

    fn folder(&self, i: u8) -> &str {
        &self.folders[usize::from(i) % self.folders.len()].0
    }

    fn place(&self, folder: &str, i: u8) -> Place {
        let names = self.folders.iter().find(|(path, _)| path == folder);
        let names = names.map_or(&[][..], |(_, names)| names);
        match usize::from(i) % (names.len() + 2) {
            0 => Place::First,
            1 => Place::Last,
            i => Place::After(names[i - 2].clone()),
        }
    }
}

/// The text that tells one of `FILES` from the others.
fn body(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let line = text.lines().find(|l| l.starts_with("text of "));
    line.map(str::to_owned)
}

/// The files that links lead to, by what they are in.
fn ends(project: &Project) -> BTreeMap<String, Vec<Option<String>>> {
    let mut index = Index::new(project.root());
    index.update(listed(&project.tree()));
    let text = |path: &str| body(&project.root().join(path));
    let files = index.files().filter_map(|f| {
        let links = index.links_from(&f.path).iter().map(|link| match &link.to {
            Target::File(path) => text(path),
            _ => None,
        });
        Some((text(&f.path)?, links.collect()))
    });
    files.collect()
}

fn following(
    project: &Project,
    op: impl FnOnce(&Project) -> Result<Done, OperationError>,
) -> Option<Done> {
    let mut index = Index::new(project.root());
    project.following(&mut index, &[], op).ok()
}

/// Whether it takes links away.
fn removes_links(op: &Op) -> bool {
    matches!(op, Op::Entry(_, how, ..) if how & 4 != 0)
}

fn change_entry(
    project: &Project,
    seen: &Seen,
    i: u8,
    how: u8,
    name: &str,
    word: &str,
) -> Option<Done> {
    let path = seen.item(i);
    if !project.root().join(path).is_file() {
        return None;
    }
    let paths = [path];
    let action = match how & 3 {
        0 => Action::Stay,
        1 => Action::Archive(&paths),
        _ => Action::Rename(path, name),
    };
    let links = if how & 4 != 0 {
        LinksTo::Remove
    } else {
        let words = LINKS.iter().map(|l| l.trim_matches(['[', ']']));
        let words = words.map(|w| w.rsplit('|').next().unwrap_or(w).to_owned());
        LinksTo::Say(words.map(|w| (w, word.to_owned())).collect())
    };
    let names = (how & 8 != 0).then(|| {
        vec![NameChange {
            from: (how & 16 != 0).then_some(0),
            name: Some(word.to_owned()),
            kind: Some("given name".to_owned()),
            underline: (how & 32 != 0).then_some(false),
            times: Times::default(),
        }]
    });
    let change = EntryChange {
        path: path.to_owned(),
        names,
        group: None,
        links,
    };
    let mut index = Index::new(project.root());
    index.update(listed(&project.tree()));
    project
        .change_entries(&mut index, &[], action, &[change])
        .ok()
}

/// Doing it again must change nothing: then it says what was asked for.
fn about(
    project: &Project,
    seen: &Seen,
    i: u8,
    is_folder: bool,
    change: AboutChange,
) -> Result<Done, OperationError> {
    let path = if is_folder {
        seen.folder(i)
    } else {
        seen.item(i)
    };
    let done = project.change_about(path, change)?;
    let again = project.change_about(path, change).unwrap();
    assert!(again.undo.is_none(), "{path}: {change:?} is not kept");
    Ok(done)
}

fn run(project: &Project, seen: &Seen, op: &Op) -> Result<Done, OperationError> {
    let moments = |c| project.change_moments(&mut Index::new(project.root()), c);
    let two = |of: &[u8; 2]| of.map(|i| seen.item(i));
    match op {
        Op::File(f, name, p) => {
            let folder = seen.folder(*f);
            project.create_file(folder, name.text(), Some(&seen.place(folder, *p)))
        }
        Op::Folder(f, name, p) => {
            let folder = seen.folder(*f);
            project.create_folder(folder, name.text(), Some(&seen.place(folder, *p)))
        }
        Op::Rename(i, name) => project.rename(seen.item(*i), name.text()),
        Op::Move(items, f, p) => {
            let folder = seen.folder(*f);
            let place = p.map(|p| seen.place(folder, p));
            project.move_items(&two(items), folder, place.as_ref())
        }
        Op::Archive(items) => project.archive(&two(items)),
        Op::Restore(items) => Ok(project.restore(&two(items))),
        Op::Sort(f) => project.sort_by_name(seen.folder(*f)),
        Op::Compendium(name) => project.rename_compendium(name.text()),
        Op::Entry(..) => unreachable!("it follows links itself"),
        Op::AddMoment(name) => moments(MomentChange::Add(name)),
        Op::MoveMoment(i, to) => moments(MomentChange::Move(moment(*i), (*to).into())),
        Op::RenameMoment(i, to) => moments(MomentChange::Rename(moment(*i), moment(*to))),
        Op::RemoveMoment(i, to) => moments(MomentChange::Remove(moment(*i), to.map(moment))),
        Op::SetMoment(i, is_folder, to) => {
            let path = if *is_folder {
                seen.folder(*i)
            } else {
                seen.item(*i)
            };
            project.set_moment(path, to.map(moment))
        }
        Op::Summary(i, is_folder, text) => {
            about(project, seen, *i, *is_folder, AboutChange::Summary(text))
        }
        Op::Tags(i, is_folder, tags) => {
            let tags: Vec<String> = tags.iter().map(|t| t.text().to_owned()).collect();
            about(project, seen, *i, *is_folder, AboutChange::Tags(&tags))
        }
    }
}

/// Whether an operation can change `lexi.yaml`.
fn writes_settings(op: &Op) -> bool {
    use Op::{AddMoment, Compendium, MoveMoment, RemoveMoment, RenameMoment};
    matches!(
        op,
        Compendium(_) | AddMoment(_) | MoveMoment(..) | RenameMoment(..) | RemoveMoment(..)
    )
}

/// Nothing has the old name of a moment any more, unless that was said.
fn moments_followed(project: &Project, done: Option<&Done>) {
    let Some(done) = done.filter(|d| d.notices.is_empty()) else {
        return;
    };
    let Some((from, to)) = &done.moments else {
        return;
    };
    if same_moment(from, to) {
        return;
    }
    let mut index = Index::new(project.root());
    index.update(listed(&project.tree()));
    for file in index.files() {
        if let Some(contents) = index.contents(&file.path) {
            assert!(!contents.header.metadata.has_moment(from, true), "{from}");
        }
    }
    assert!(!project.moments().iter().any(|m| same_moment(m, from)));
}

fuzz_target!(|input: Input| {
    let parent = fresh();
    let (project, _) = Project::create(parent, "P", None).unwrap();
    let root = project.root().to_owned();
    let mut all = Vec::new();
    let headers = input
        .headers
        .iter()
        .map(|h| HEADERS.get(usize::from(h % 8)));
    for ((file, links), header) in FILES.iter().zip(input.links).zip(headers) {
        let mine = LINKS.iter().enumerate();
        let mine = mine.filter(|(i, _)| links >> i & 1 == 1);
        let mine: Vec<&str> = mine.map(|(_, link)| *link).collect();
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        all.push(format!("text of {file}"));
        let header = header.map_or(String::new(), |h| format!("---\n{h}\n---\n"));
        let text = format!("{header}text of {file}\n\n{}\n", mine.join(" "));
        fs::write(path, text).unwrap();
    }
    all.sort();
    for (folder, file) in FOLDERS.iter().zip(&input.folders) {
        if let Some(text) = file.text() {
            fs::write(root.join(folder).join("folder.yaml"), text).unwrap();
        }
    }
    if let Some(text) = input.project {
        fs::write(root.join("lexi.yaml"), text).unwrap();
    } else if input.moments != 0 {
        let listed = MOMENTS.iter().enumerate();
        let listed = listed.filter(|(i, _)| input.moments >> i & 1 == 1);
        let listed: String = listed.map(|(_, m)| format!("  - '{m}'\n")).collect();
        fs::write(root.join("lexi.yaml"), format!("moments:\n{listed}")).unwrap();
    }
    let about = fs::read(root.join("lexi.yaml")).unwrap();
    // One that a newer Lexi has made is not opened.
    if Project::open(&root).is_err() {
        return;
    }
    // Again each time, as the commands do: the Compendium can have another name.
    let open = || Project::open(&root).unwrap();

    let check = |before: &Seen, what: &str| {
        let now = Seen::new(&open());
        assert_eq!(
            now.texts, all,
            "{what}: a file is lost, hidden or shown twice"
        );
        for file in &before.damaged {
            assert!(
                now.damaged.contains(file),
                "{what}: changed a file it cannot read"
            );
        }
        assert_eq!(
            fs::read_dir(parent).unwrap().count(),
            1,
            "{what}: left the project"
        );
        now
    };
    let mut before = check(&Seen::default(), "opening");
    let still = |before: &BTreeMap<String, Vec<Option<String>>>, what: &str| {
        let now = ends(&open());
        for (file, links) in before {
            assert_eq!(links.len(), now[file].len(), "{what}: links in {file}");
            for (end, now) in links.iter().zip(&now[file]) {
                assert!(end.is_none() || end == now, "{what}: {end:?} now {now:?}");
            }
        }
    };
    let no_link = |done: &Done| done.notices.iter().any(|n| matches!(n, Notice::Links(_)));
    for (op, undone) in &input.ops {
        let linked = ends(&open());
        let done = match op {
            Op::Entry(i, how, name, word) => {
                change_entry(&open(), &before, *i, *how, name.text(), word)
            }
            _ => following(&open(), |p| run(p, &before, op)),
        };
        // A folder's name from outside can be one that no link can say.
        let is_said = !done.as_ref().is_some_and(no_link) && !removes_links(op);
        if is_said {
            still(&linked, &format!("{op:?}"));
        }
        let after = check(&before, &format!("{op:?}"));
        moments_followed(&open(), done.as_ref());
        let undo = done.filter(|_| *undone).and_then(|d| d.undo);
        let Some(undo) = undo else {
            before = after;
            continue;
        };
        let undone = following(&open(), |p| p.undo(&undo));
        let now = check(&after, &format!("undo of {op:?}"));
        if undone.is_some_and(|d| d.failed.is_none() && d.notices.is_empty()) {
            assert_eq!(now.folders, before.folders, "undo of {op:?}");
            assert_eq!(now.files, before.files, "undo of {op:?}");
        }
        if is_said {
            still(&linked, &format!("undo of {op:?}"));
        }
        before = now;
    }
    if !(input.ops.iter()).any(|(op, _)| writes_settings(op)) {
        assert_eq!(fs::read(root.join("lexi.yaml")).unwrap(), about);
    }
});
