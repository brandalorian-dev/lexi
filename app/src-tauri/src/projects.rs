//! The interface's project commands: `lexi_project::project` and its operations behind
//! Tauri's IPC, and what Lexi remembers about projects (memory.rs).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use lexi_core::markdown::{HeaderProblem, HeaderStyle};
use lexi_core::metadata::Name;
use lexi_core::style::Setting;
use lexi_project::details::Form;
use lexi_project::file::FileError;
use lexi_project::index::Index;
use lexi_project::operations::{Done, Notice, OperationError, Place, Undo, Work};
use lexi_project::project::{Content, Folder, FolderProblem, Item, Project, ProjectError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::files::CommandError;
use crate::index::{Indexes, News};
use crate::memory::{Lock, Memory, data_folder};
use crate::watch::Watcher;

impl From<ProjectError> for CommandError {
    fn from(e: ProjectError) -> Self {
        let kind = match e {
            ProjectError::NotAProject => "notAProject",
            ProjectError::Newer => "newer",
            ProjectError::Exists => "exists",
            ProjectError::BadValue | ProjectError::Damaged => "other",
            ProjectError::File(e) => return e.into(),
        };
        Self::new(kind, &e)
    }
}

impl From<OperationError> for CommandError {
    fn from(e: OperationError) -> Self {
        let kind = match e {
            OperationError::Exists => "exists",
            OperationError::NoRecycleBin(_) => "noRecycleBin",
            OperationError::File(e) => return e.into(),
            OperationError::BadName => "badName",
            OperationError::InUse => "inUse",
            _ => "other",
        };
        Self::new(kind, &e)
    }
}

/// `ProjectItem` in `project.ts`.
#[derive(Debug, Serialize)]
pub struct ItemData {
    /// The name the user sees.
    name: String,
    path: String,
    kind: &'static str,
    fixed: bool,
    /// It is an entry of the Compendium.
    entry: bool,
    /// Those of a folder, as its abstract is.
    summary: Option<String>,
    tags: Vec<String>,
    items: Vec<ItemData>,
    problems: Vec<&'static str>,
}

impl ItemData {
    /// Of an item in the project whose Compendium has this name.
    fn new(item: Item, compendium: &str) -> Self {
        let name = item.shown_name().to_owned();
        let kind = match &item.content {
            Content::Folder(_) => "folder",
            Content::Text => "text",
            Content::Other => "other",
            Content::FolderLink => "folderLink",
        };
        let folder = match item.content {
            Content::Folder(folder) => folder,
            _ => Folder::default(),
        };
        Self {
            name,
            kind,
            entry: kind == "text" && Form::of(&item.path, compendium).is_some(),
            path: item.path,
            fixed: item.fixed,
            problems: problems(&folder),
            summary: folder.summary,
            tags: folder.tags,
            items: (folder.items.into_iter())
                .map(|i| Self::new(i, compendium))
                .collect(),
        }
    }
}

fn problems(folder: &Folder) -> Vec<&'static str> {
    let name = |problem: &FolderProblem| match problem {
        FolderProblem::Unreadable => "unreadable",
        FolderProblem::Order => "order",
        FolderProblem::Names => "names",
    };
    folder.problems.iter().map(name).collect()
}

/// `ProjectData` in `project.ts`.
#[derive(Debug, Serialize)]
pub struct ProjectData {
    root: PathBuf,
    name: String,
    /// `lexi.yaml` could be understood.
    readable: bool,
    /// What the Compendium is called.
    compendium: String,
    /// The moments of the story, in their order.
    moments: Vec<String>,
    style: StyleData,
    items: Vec<ItemData>,
    problems: Vec<&'static str>,
}

/// `ProjectStyle` in `project.ts`: the settings under `style` in `lexi.yaml`.
#[derive(Debug, Serialize)]
pub struct StyleData {
    settings: BTreeMap<&'static str, String>,
    /// Those with a value that Lexi cannot use.
    unusable: Vec<&'static str>,
    problem: Option<&'static str>,
}

impl From<&HeaderStyle> for StyleData {
    fn from(read: &HeaderStyle) -> Self {
        let text = |s: Setting| Some((s.key(), read.style.text(s)?));
        Self {
            settings: Setting::ALL.into_iter().filter_map(text).collect(),
            unusable: read.unusable.iter().map(|s| s.key()).collect(),
            problem: read.problem.map(|problem| match problem {
                HeaderProblem::Invalid => "invalid",
                HeaderProblem::NotEntries | HeaderProblem::NotWritable => "notEntries",
            }),
        }
    }
}

impl ProjectData {
    /// Reads the tree. The index of the project, if it is open, follows.
    fn read(project: &Project, indexes: &Indexes) -> Self {
        let reading = indexes.reading(project.root());
        let tree = project.tree();
        if let Some(reading) = reading {
            reading.done(&tree, project);
        }
        Self {
            root: project.root().to_owned(),
            name: project.name().to_owned(),
            readable: project.is_readable(),
            compendium: project.compendium().to_owned(),
            moments: project.moments().to_vec(),
            style: project.style().into(),
            problems: problems(&tree),
            items: (tree.items.into_iter())
                .map(|i| ItemData::new(i, project.compendium()))
                .collect(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct OpenedProject {
    project: ProjectData,
    /// How the user left it (`session.ts`), or null.
    session: Value,
    /// The files in which links could not follow, if Lexi was stopped before they had.
    unlinked: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct RecentProject {
    root: PathBuf,
    name: String,
}

#[derive(Debug, Serialize)]
pub struct CreatedProject {
    root: PathBuf,
    /// The place of its first file, if it has one.
    first: Option<String>,
}

/// What an operation has done (`Done` in `projects.ts`).
#[derive(Debug, Serialize)]
pub struct DoneData {
    /// The old and the new path of each item; an empty one if there is none.
    moved: Vec<(String, String)>,
    /// The item that failed. Those after it were left alone.
    failed: Option<FailedItem>,
    /// The folders whose order could not be written.
    unordered: Vec<String>,
    /// The items whose full name could not be written.
    untitled: Vec<String>,
    /// Where archived items came from could not be kept right.
    unrecorded: bool,
    /// The files in which not all links could follow.
    unlinked: Vec<String>,
    /// The files and folders that have kept the old name of a moment.
    unrenamed: Vec<String>,
    /// The old and the new name of a moment.
    moments: Option<(String, String)>,
    /// The only files in which it has that, or null if none had it before.
    #[serde(rename = "momentsIn")]
    moments_in: Option<Vec<String>>,
    /// What links named, and what they name now.
    links: Vec<(String, String)>,
    /// What has happened to the words of links and to headers besides.
    work: Option<WorkData>,
    /// The files in which links have changed, with their versions now.
    written: Vec<(String, String)>,
    /// The files whose links and words are as they were, although others like them changed.
    stayed: Vec<String>,
    /// For `undo_operation`; the interface only keeps it.
    undo: Option<Undo>,
}

/// `Work` in `project.ts`.
#[derive(Debug, Serialize)]
pub struct WorkData {
    links: Vec<RewordedData>,
    /// The links from what is in here stay.
    within: Vec<String>,
    /// It takes back what was done last.
    back: bool,
    /// The files whose header has changed.
    headers: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct RewordedData {
    targets: Vec<String>,
    /// Null if the links go.
    words: Option<Vec<(String, String)>>,
}

impl From<Work> for WorkData {
    fn from(work: Work) -> Self {
        let links = work.links.into_iter().map(|l| RewordedData {
            targets: l.targets,
            words: l.words,
        });
        Self {
            links: links.collect(),
            within: work.within,
            back: work.back,
            headers: work.headers,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct FailedItem {
    path: String,
    error: CommandError,
}

impl From<Done> for DoneData {
    fn from(done: Done) -> Self {
        let (mut unordered, mut untitled, mut unrecorded) = (Vec::new(), Vec::new(), false);
        let (mut unlinked, mut unrenamed) = (Vec::new(), Vec::new());
        for notice in done.notices {
            match notice {
                Notice::Order(folder) => unordered.push(folder),
                Notice::Title(item) => untitled.push(item),
                Notice::Records => unrecorded = true,
                Notice::Links(file) => unlinked.push(file),
                Notice::Moments(item) => unrenamed.push(item),
            }
        }
        let failed = done.failed.map(|(path, e)| FailedItem {
            path,
            error: e.into(),
        });
        Self {
            moved: done.moved,
            failed,
            unordered,
            untitled,
            unrecorded,
            unlinked,
            unrenamed,
            moments: done.moments,
            moments_in: done.moments_in,
            links: done.links,
            work: done.work.map(WorkData::from),
            written: done.written,
            stayed: done.stayed,
            undo: done.undo,
        }
    }
}

fn memory(app: &AppHandle) -> Result<Memory, CommandError> {
    Ok(Memory::new(data_folder(app)?.join("projects")))
}

/// The projects that this Lexi has open: one, or two while it goes from one to the other.
#[derive(Default)]
pub struct Locks(Mutex<Vec<Lock>>);

/// Opens the project in a folder, or the one that the folder is in, until `release_project`.
#[tauri::command(async)]
pub fn open_project(
    app: AppHandle,
    locks: State<'_, Locks>,
    indexes: State<'_, Indexes>,
    root: &Path,
) -> Result<OpenedProject, CommandError> {
    if !root.is_dir() {
        return Err(FileError::Missing.into());
    }
    let mut project = Project::open(Project::root_of(root).unwrap_or(root))?;
    // Without a record the project itself is fine: only the list of recent ones misses it.
    let log = |e: CommandError| eprintln!("lexi: the project could not be remembered: {e:?}");
    let session = match memory(&app) {
        Ok(memory) => {
            let mut locks = locks.0.lock().unwrap_or_else(PoisonError::into_inner);
            match memory.lock(project.root(), &mut locks) {
                Ok(true) => {}
                Ok(false) => {
                    let message = "it is open in another window of Lexi";
                    return Err(CommandError::new("inUse", &message));
                }
                // Better without the lock than not at all.
                Err(e) => log(FileError::from(e).into()),
            }
            let (session, written) = memory.opened(project.root(), project.name());
            let _ = written.map_err(|e| log(e.into()));
            session
        }
        Err(e) => {
            log(e);
            Value::Null
        }
    };
    let mut unlinked = Vec::new();
    if project.has_unfinished_links() {
        let done = project.finish_links(&mut Index::new(project.root()));
        unlinked = DoneData::from(done).unlinked;
        // The Compendium may have got another name with that.
        project = Project::open(project.root())?;
    }
    let to = project.root().to_owned();
    indexes.open(project.root(), move |news| {
        // It fails only while Lexi closes.
        let _ = match news {
            News::Changed => app.emit("index-changed", &to),
            News::Left(links) => app.emit("links-left", LinksLeft { root: &to, links }),
        };
    });
    Ok(OpenedProject {
        project: ProjectData::read(&project, &indexes),
        session,
        unlinked,
    })
}

/// `LinksLeft` in `project.ts`: links to files that another program has renamed or moved.
#[derive(Clone, Serialize)]
struct LinksLeft<'a> {
    root: &'a Path,
    /// What they name, and where that file is now.
    links: &'a [(String, String)],
}

/// Runs an operation on the files of a project, which links follow. `names` are what links in
/// open documents name.
fn follow(
    indexes: &Indexes,
    root: &Path,
    names: &[String],
    operation: impl FnOnce(&Project) -> Result<Done, OperationError>,
) -> Result<DoneData, CommandError> {
    let operating = indexes.operating(root);
    let project = Project::open(root)?;
    let done = operating.with_index(root, |index| project.following(index, names, operation))?;
    Ok(done.into())
}

/// Lets links follow the files that another program has renamed or moved.
#[tauri::command(async)]
pub fn catch_up_links(
    indexes: State<'_, Indexes>,
    root: &Path,
    names: Vec<String>,
) -> Result<DoneData, CommandError> {
    let operating = indexes.operating(root);
    let project = Project::open(root)?;
    Ok(operating
        .with_index(root, |index| project.catch_up(index, &names))
        .into())
}

/// Lets other Lexis open the project again.
#[tauri::command(async)]
pub fn release_project(locks: State<'_, Locks>, indexes: State<'_, Indexes>, root: &Path) {
    indexes.close(root);
    let mut locks = locks.0.lock().unwrap_or_else(PoisonError::into_inner);
    locks.retain(|lock| lock.root != root);
}

/// Reads an open project again.
#[tauri::command(async)]
pub fn read_project(indexes: State<'_, Indexes>, root: &Path) -> Result<ProjectData, CommandError> {
    Ok(ProjectData::read(&Project::open(root)?, &indexes))
}

/// Changes settings of the default style of the project's files; one without a value goes
/// back to Lexi's default. Returns the style as it is now.
#[tauri::command(async)]
pub fn set_project_style(
    root: &Path,
    changes: BTreeMap<String, Option<String>>,
) -> Result<StyleData, CommandError> {
    let mut wanted = Vec::new();
    for (name, value) in &changes {
        let setting = Setting::from_key(name)
            .ok_or_else(|| CommandError::new("other", &format!("unknown setting {name:?}")))?;
        wanted.push((setting, value.as_deref()));
    }
    let mut project = Project::open(root)?;
    project.set_style(&wanted)?;
    Ok(project.style().into())
}

/// The watcher of the open project.
#[derive(Default)]
pub struct Watching(Mutex<Option<Watcher>>);

/// Sends `project-changed` from now on after something changes in the folder `root`, and
/// not for the one before any more. Without a folder it only ends that.
#[tauri::command(async)]
pub fn watch_project(
    app: AppHandle,
    watching: State<'_, Watching>,
    root: Option<&Path>,
) -> Result<(), CommandError> {
    let mut watching = watching.0.lock().unwrap_or_else(PoisonError::into_inner);
    *watching = None;
    let Some(root) = root else { return Ok(()) };
    let changed = move || {
        // It fails only while Lexi closes.
        let _ = app.emit("project-changed", ());
    };
    *watching = Some(Watcher::new(root, changed).map_err(|e| CommandError::new("other", &e))?);
    Ok(())
}

#[tauri::command(async)]
pub fn create_project(
    parent: &Path,
    name: &str,
    manuscript: Option<&str>,
) -> Result<CreatedProject, CommandError> {
    if !parent.is_absolute() {
        return Err(CommandError::new(
            "other",
            &"the folder needs its full path",
        ));
    }
    let (project, first) = Project::create(parent, name, manuscript).map_err(|e| match e {
        ProjectError::File(FileError::Missing) => {
            CommandError::new("missing", &"the folder does not exist")
        }
        e => e.into(),
    })?;
    Ok(CreatedProject {
        root: project.root().to_owned(),
        first,
    })
}

/// A part of the name of a new character (`NameEntry` in `names.ts`).
#[derive(Debug, Deserialize)]
pub struct PartData {
    name: Option<String>,
    kind: Option<String>,
}

/// Makes a file in `folder`, after the item `after` or as the last one. `parts` are those of
/// its name, which count if it is a character.
#[tauri::command(async)]
pub fn create_project_file(
    indexes: State<'_, Indexes>,
    root: &Path,
    folder: &str,
    name: &str,
    after: Option<String>,
    names: Vec<String>,
    parts: Vec<PartData>,
) -> Result<DoneData, CommandError> {
    let place = after.map(Place::After);
    let parts: Vec<Name> = (parts.into_iter())
        .map(|PartData { name, kind }| Name {
            name,
            kind,
            ..Name::default()
        })
        .collect();
    follow(&indexes, root, &names, |project| {
        project.create_named(folder, name, place.as_ref(), &parts)
    })
}

/// Makes a folder, like `create_project_file`.
#[tauri::command(async)]
pub fn create_project_folder(
    root: &Path,
    folder: &str,
    name: &str,
    after: Option<String>,
) -> Result<DoneData, CommandError> {
    let place = after.map(Place::After);
    let done = Project::open(root)?.create_folder(folder, name, place.as_ref())?;
    Ok(done.into())
}

#[tauri::command(async)]
pub fn rename_item(
    indexes: State<'_, Indexes>,
    root: &Path,
    path: &str,
    name: &str,
    names: Vec<String>,
) -> Result<DoneData, CommandError> {
    follow(&indexes, root, &names, |project| project.rename(path, name))
}

/// Gives the Compendium of the project another name.
#[tauri::command(async)]
pub fn rename_compendium(
    indexes: State<'_, Indexes>,
    root: &Path,
    name: &str,
    names: Vec<String>,
) -> Result<DoneData, CommandError> {
    follow(&indexes, root, &names, |project| {
        project.rename_compendium(name)
    })
}

/// Where moved items go in their new folder.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlaceData {
    First,
    After(String),
}

/// Moves items into `folder`, or to another place in it. Without a place they come last,
/// or where their names put them.
#[tauri::command(async)]
pub fn move_items(
    indexes: State<'_, Indexes>,
    root: &Path,
    paths: Vec<String>,
    folder: &str,
    place: Option<PlaceData>,
    names: Vec<String>,
) -> Result<DoneData, CommandError> {
    let place = place.map(|place| match place {
        PlaceData::First => Place::First,
        PlaceData::After(name) => Place::After(name),
    });
    follow(&indexes, root, &names, |project| {
        project.move_items(&refs(&paths), folder, place.as_ref())
    })
}

#[tauri::command(async)]
pub fn sort_folder(root: &Path, folder: &str) -> Result<DoneData, CommandError> {
    Ok(Project::open(root)?.sort_by_name(folder)?.into())
}

/// Undoes the last operation: `undo` is what came with it.
#[tauri::command(async)]
pub fn undo_operation(
    indexes: State<'_, Indexes>,
    root: &Path,
    undo: Undo,
    names: Vec<String>,
) -> Result<DoneData, CommandError> {
    follow(&indexes, root, &names, |project| project.undo(&undo))
}

#[tauri::command(async)]
pub fn archive_items(
    indexes: State<'_, Indexes>,
    root: &Path,
    paths: Vec<String>,
    names: Vec<String>,
) -> Result<DoneData, CommandError> {
    follow(&indexes, root, &names, |project| {
        project.archive(&refs(&paths))
    })
}

#[tauri::command(async)]
pub fn restore_items(
    indexes: State<'_, Indexes>,
    root: &Path,
    paths: Vec<String>,
    names: Vec<String>,
) -> Result<DoneData, CommandError> {
    follow(&indexes, root, &names, |project| {
        Ok(project.restore(&refs(&paths)))
    })
}

/// Puts items in the system's recycle bin.
#[tauri::command(async)]
pub fn delete_items(
    indexes: State<'_, Indexes>,
    root: &Path,
    paths: Vec<String>,
) -> Result<DoneData, CommandError> {
    let _operating = indexes.operating(root);
    Ok(Project::open(root)?.delete(&refs(&paths))?.into())
}

fn refs(paths: &[String]) -> Vec<&str> {
    paths.iter().map(String::as_str).collect()
}

/// The projects opened before, the last one first.
#[tauri::command(async)]
pub fn recent_projects(app: AppHandle) -> Result<Vec<RecentProject>, CommandError> {
    let of = |r: crate::memory::Record| RecentProject {
        root: r.root,
        name: r.name,
    };
    Ok(memory(&app)?.recent().into_iter().map(of).collect())
}

/// Whether a project is still there. On a thread of its own: a network drive that is away
/// can take minutes to say so, and the other commands must not wait for that.
#[tauri::command]
pub async fn project_is_there(root: PathBuf) -> bool {
    let look = tauri::async_runtime::spawn_blocking(move || is_there(&root));
    look.await.unwrap_or(false)
}

fn is_there(root: &Path) -> bool {
    Project::root_of(root) == Some(root)
}

#[tauri::command(async)]
pub fn forget_project(app: AppHandle, root: &Path) -> Result<(), CommandError> {
    Ok(memory(&app)?.forget(root)?)
}

#[tauri::command(async)]
pub fn leave_project(app: AppHandle, root: &Path, session: Value) -> Result<(), CommandError> {
    Ok(memory(&app)?.leave(root, session)?)
}

/// Where a new project is likely to go: next to the last one, or in the documents.
#[tauri::command(async)]
pub fn projects_folder(app: AppHandle) -> Option<PathBuf> {
    let last = memory(&app).ok()?.recent().into_iter().next();
    last.and_then(|r| r.root.parent().map(Path::to_owned))
        .filter(|folder| folder.is_dir())
        .or_else(|| app.path().document_dir().ok().filter(|f| f.is_dir()))
        .or_else(|| app.path().home_dir().ok())
}

/// What to open at start.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Startup {
    project: Option<PathBuf>,
    file: Option<PathBuf>,
}

/// The project or file named at start (see `named_at_start`), with the project the file is in.
#[tauri::command(async)]
pub fn startup() -> Startup {
    crate::files::named_at_start().map_or_else(Startup::default, startup_for)
}

fn startup_for(path: PathBuf) -> Startup {
    if path.is_dir() {
        return Startup {
            project: Some(path),
            file: None,
        };
    }
    Startup {
        project: Project::root_of(&path).map(Path::to_owned),
        file: Some(path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_project_of_what_was_named() {
        let base = std::env::temp_dir().join(format!("lexi-startup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let (project, first) = Project::create(&base, "Mine", Some("One")).unwrap();
        let root = project.root().to_owned();
        let file = root.join(first.unwrap());
        let named = |path: &Path| startup_for(path.to_owned());
        assert_eq!(named(&file).project, Some(root.clone()));
        assert_eq!(named(&file).file, Some(file));
        assert_eq!(named(&root).project, Some(root.clone()));
        assert_eq!(named(&root).file, None);
        assert_eq!(named(&base.join("a.md")).project, None);
        assert!(is_there(&root) && !is_there(&root.join("Research")));
        std::fs::remove_dir_all(&base).unwrap();
    }
}
