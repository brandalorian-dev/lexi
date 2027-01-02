//! A project folder: creating and opening one, and reading its tree (ADR-0014).

use std::collections::HashMap;
use std::fmt;
use std::fs::{self, DirEntry, File};
use std::io::{self, BufRead, BufReader};
use std::iter;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use lexi_core::markdown::{HeaderProblem, HeaderStyle};
use lexi_core::metadata::{EARLIER, same_moment};
use lexi_core::style::Setting;
use lexi_core::yaml::{self, Value};
use lexi_core::{Metadata, Style};

use crate::file::{self, Expect, FileError};
use crate::names::{compare, disk_name, folded, same_name};
use crate::operations::Links;
use crate::settings::Settings;

/// Marks a folder as a project.
pub const PROJECT_FILE: &str = "lexi.yaml";
/// Holds the order and the full name of the folder it is in.
pub const FOLDER_FILE: &str = "folder.yaml";
/// The version of the project format that this Lexi writes, and the newest it reads.
pub const FORMAT: u32 = 1;

pub const PUBLICATIONS: &str = "Publications";
pub const ARCHIVE: &str = "Archive";
pub const RESEARCH: &str = "Research";
/// The name of the Compendium, unless the project has another one for it.
pub const COMPENDIUM: &str = "Compendium";

/// A folder every project has, with the fixed folders in it.
#[derive(Clone, Copy)]
pub(crate) struct Fixed<'a>(pub(crate) &'a str, pub(crate) &'static [Fixed<'static>]);

/// The folders in the Compendium, in the order they are shown.
const ENTRIES: &[Fixed] = &[
    Fixed("Settings", &[Fixed("Places", &[]), Fixed("Periods", &[])]),
    Fixed(
        "Characters",
        &[
            Fixed("Major", &[]),
            Fixed("Minor", &[]),
            Fixed("Referenced", &[]),
        ],
    ),
    Fixed("Organizations", &[]),
    Fixed("Systems", &[]),
    Fixed("Themes", &[]),
];

/// The fixed folders at the top of a project, in the order they are shown.
fn fixed_folders(compendium: &str) -> [Fixed<'_>; 4] {
    [
        Fixed(PUBLICATIONS, &[]),
        Fixed(compendium, ENTRIES),
        Fixed(RESEARCH, &[]),
        Fixed(ARCHIVE, &[]),
    ]
}

/// Whether the Compendium can have this name (ADR-0019).
#[must_use]
pub fn can_be_compendium(name: &str) -> bool {
    const OTHERS: [&str; 5] = [PUBLICATIONS, RESEARCH, ARCHIVE, PROJECT_FILE, FOLDER_FILE];
    !name.trim().is_empty()
        && disk_name(name) == name
        && !name.starts_with('.')
        && !OTHERS.iter().any(|other| same_name(name, other))
}

/// How much of a file is searched for its title.
const MAX_HEADER: usize = 1 << 20;

#[derive(Debug)]
pub enum ProjectError {
    /// The folder has no `lexi.yaml`.
    NotAProject,
    /// It was made by a Lexi that knows a newer format.
    Newer,
    /// There is something with this name already.
    Exists,
    /// Lexi cannot use the value for this setting of the style.
    BadValue,
    /// `lexi.yaml` cannot be understood, or not be changed without changing something else.
    Damaged,
    File(FileError),
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAProject => f.write_str("the folder is not a Lexi project"),
            Self::Newer => f.write_str("the project was made by a newer version of Lexi"),
            Self::Exists => f.write_str("there is a file or folder with this name already"),
            Self::BadValue => f.write_str("Lexi cannot use this value"),
            Self::Damaged => f.write_str("the project's lexi.yaml cannot be changed safely"),
            Self::File(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for ProjectError {}

impl From<FileError> for ProjectError {
    fn from(e: FileError) -> Self {
        Self::File(e)
    }
}

impl From<io::Error> for ProjectError {
    fn from(e: io::Error) -> Self {
        Self::File(e.into())
    }
}

/// An open project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    root: PathBuf,
    name: String,
    readable: bool,
    style: HeaderStyle,
    compendium: String,
    moments: Vec<String>,
    pub(crate) links: Links,
}

/// What a folder or file in the project is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Content {
    Folder(Folder),
    /// A Markdown file.
    Text,
    /// Any other file.
    Other,
    /// A link to a folder. Lexi does not look into it.
    FolderLink,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// The name on disk, with the ending.
    pub name: String,
    /// The place in the project, with `/` between the names.
    pub path: String,
    /// What the user calls it, where that cannot be a name on disk.
    pub title: Option<String>,
    /// One of the project's fixed folders, which cannot be renamed, moved or deleted.
    pub fixed: bool,
    /// A fixed folder that is not on disk.
    pub missing: bool,
    pub content: Content,
}

impl Item {
    /// The name the user sees.
    #[must_use]
    pub fn shown_name(&self) -> &str {
        let on_disk = match self.content {
            Content::Text => text_stem(&self.name).unwrap_or(&self.name),
            _ => &self.name,
        };
        self.title.as_deref().unwrap_or(on_disk)
    }

    #[must_use]
    pub fn folder(&self) -> Option<&Folder> {
        match &self.content {
            Content::Folder(folder) => Some(folder),
            _ => None,
        }
    }
}

/// What about a folder could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderProblem {
    /// The system does not let Lexi read the folder, or part of it.
    Unreadable,
    /// `folder.yaml` cannot be understood. The files are shown by name, and Lexi does
    /// not write to it.
    Order,
    /// Files in it have names that are not Unicode text. They are left out.
    Names,
}

/// The contents of a folder, in the order they are shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Folder {
    pub items: Vec<Item>,
    /// The user decides the order, not the names.
    pub own_order: bool,
    /// The abstract in its `folder.yaml`.
    pub summary: Option<String>,
    /// The tags there.
    pub tags: Vec<String>,
    /// What could not be read, each kind once.
    pub problems: Vec<FolderProblem>,
}

impl Folder {
    fn add_problem(&mut self, problem: FolderProblem) {
        if !self.problems.contains(&problem) {
            self.problems.push(problem);
        }
    }
}

impl Project {
    /// Makes a new project in `parent`, in a folder named after it. With `manuscript`,
    /// it holds a manuscript of that name with one empty file. Returns the project and
    /// the path of that file.
    ///
    /// # Errors
    /// [`ProjectError::Exists`], or the system's error. Nothing is left behind.
    pub fn create(
        parent: &Path,
        name: &str,
        manuscript: Option<&str>,
    ) -> Result<(Self, Option<String>), ProjectError> {
        let root = parent.join(disk_name(name));
        if taken(parent, &disk_name(name))? {
            return Err(ProjectError::Exists);
        }
        let mut made = Made::default();
        let first = make_project(&root, name, manuscript, &mut made);
        if first.is_err() {
            made.undo();
        }
        let first = first?;
        Ok((Self::open(&root)?, first))
    }

    /// Opens the project in the folder `root`. One whose `lexi.yaml` cannot be
    /// understood opens too, under the name of its folder.
    ///
    /// # Errors
    /// [`ProjectError::NotAProject`], [`ProjectError::Newer`] or the system's error.
    pub fn open(root: &Path) -> Result<Self, ProjectError> {
        let (settings, is_text) = match Settings::read(&root.join(PROJECT_FILE)) {
            Ok(settings) if !settings.exists() => return Err(ProjectError::NotAProject),
            Ok(settings) => (settings, true),
            Err(FileError::NotText) => (Settings::default(), false),
            Err(e) => return Err(e.into()),
        };
        let format = settings.get("format");
        if let Ok(Some(Value::Text(format))) = &format
            && format.parse::<f64>().is_ok_and(|n| n > f64::from(FORMAT))
        {
            return Err(ProjectError::Newer);
        }
        let name = settings.get("name");
        let readable = is_text && format.is_ok() && name.is_ok();
        let name = match name {
            Ok(Some(Value::Text(name))) if !name.trim().is_empty() => Some(name),
            _ => None,
        };
        let compendium = match settings.get("compendium") {
            Ok(Some(Value::Text(name))) if can_be_compendium(&name) => name,
            _ => COMPENDIUM.to_owned(),
        };
        Ok(Self {
            moments: moments_in(&settings).unwrap_or_default(),
            compendium,
            name: name.unwrap_or_else(|| {
                let folder = root.file_name().unwrap_or(root.as_os_str());
                folder.to_string_lossy().into_owned()
            }),
            root: root.to_owned(),
            links: Links::default(),
            readable,
            style: if is_text {
                settings.style()
            } else {
                HeaderStyle {
                    problem: Some(HeaderProblem::Invalid),
                    ..HeaderStyle::default()
                }
            },
        })
    }

    /// A project that is open already, for when its `lexi.yaml` cannot be read just now. It
    /// has nothing of its own but the name of its Compendium.
    #[must_use]
    pub fn unread(root: &Path, compendium: &str) -> Self {
        let folder = root.file_name().unwrap_or(root.as_os_str());
        Self {
            root: root.to_owned(),
            name: folder.to_string_lossy().into_owned(),
            compendium: compendium.to_owned(),
            moments: Vec::new(),
            links: Links::default(),
            readable: false,
            style: HeaderStyle::default(),
        }
    }

    /// The project that the file or folder `path` is in, if any.
    #[must_use]
    pub fn root_of(path: &Path) -> Option<&Path> {
        path.ancestors().find(|p| p.join(PROJECT_FILE).is_file())
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// What the Compendium is called in this project (ADR-0019).
    #[must_use]
    pub fn compendium(&self) -> &str {
        &self.compendium
    }

    /// The moments of the story in their order, without [`EARLIER`] (ADR-0019).
    #[must_use]
    pub fn moments(&self) -> &[String] {
        &self.moments
    }

    pub(crate) fn fixed(&self) -> [Fixed<'_>; 4] {
        fixed_folders(&self.compendium)
    }

    /// Whether `lexi.yaml` could be understood. If not, Lexi does not write to it.
    #[must_use]
    pub fn is_readable(&self) -> bool {
        self.readable
    }

    /// The default style of the project's files, under `style` in `lexi.yaml`.
    #[must_use]
    pub fn style(&self) -> &HeaderStyle {
        &self.style
    }

    /// Changes settings of the default style, each from its text, such as "14pt"; `None`
    /// takes it out of `lexi.yaml`, and so does Lexi's own default. If another program
    /// changes the file meanwhile, it is done again.
    ///
    /// # Errors
    /// [`ProjectError::BadValue`], [`ProjectError::Damaged`] or why the file could not be
    /// written. Nothing has changed then.
    pub fn set_style(&mut self, changes: &[(Setting, Option<&str>)]) -> Result<(), ProjectError> {
        self.change_settings(|settings| {
            let mut style = settings.style().style;
            for (setting, value) in changes {
                match value {
                    Some(value) if style.choose(*setting, value, &Style::default()) => {}
                    Some(_) => return Err(ProjectError::BadValue),
                    None => style.drop_setting(*setting),
                }
            }
            settings
                .set_style(&style)
                .map_err(|_| ProjectError::Damaged)
        })?;
        self.style = self.settings()?.style();
        Ok(())
    }

    /// What `lexi.yaml` says now.
    pub(crate) fn settings(&self) -> Result<Settings, FileError> {
        Settings::read(&self.root.join(PROJECT_FILE))
    }

    /// Changes `lexi.yaml`. If another program changes it meanwhile, it is done again.
    pub(crate) fn change_settings(
        &self,
        change: impl Fn(&mut Settings) -> Result<(), ProjectError>,
    ) -> Result<(), ProjectError> {
        const TRIES: usize = 3;
        for left in (0..TRIES).rev() {
            let mut settings = self.settings()?;
            if !settings.exists() {
                return Err(ProjectError::NotAProject);
            }
            let before = settings.clone();
            change(&mut settings)?;
            if settings == before {
                break;
            }
            match settings.write(&self.root.join(PROJECT_FILE)) {
                Err(FileError::Changed) if left > 0 => {}
                written => return Ok(written?),
            }
        }
        Ok(())
    }

    /// Writes the name of the Compendium, without touching its folder.
    pub(crate) fn set_compendium(&self, name: &str) -> Result<(), ProjectError> {
        let value = (name != COMPENDIUM).then(|| Value::Text(name.to_owned()));
        self.change_settings(|settings| {
            let set = settings.set("compendium", value.as_ref());
            set.map_err(|_| ProjectError::Damaged)
        })
    }

    /// Reads the whole tree. What cannot be read is marked in it, so that one bad
    /// folder does not hide the others.
    #[must_use]
    pub fn tree(&self) -> Folder {
        read_folder(&self.root, "", &self.fixed(), false, true).0
    }
}

/// The files and folders made so far, to take them away again after a failure.
#[derive(Default)]
struct Made(Vec<PathBuf>);

impl Made {
    fn folder(&mut self, path: PathBuf) -> io::Result<()> {
        fs::create_dir(&path)?;
        self.0.push(path);
        Ok(())
    }

    fn file(&mut self, path: PathBuf, text: &str) -> Result<(), FileError> {
        file::write(&path, text, &Expect::New)?;
        self.0.push(path);
        Ok(())
    }

    fn undo(self) {
        for path in self.0.iter().rev() {
            // Removes a folder only if it is empty.
            let _ = fs::remove_dir(path).or_else(|_| fs::remove_file(path));
        }
    }
}

fn make_project(
    root: &Path,
    name: &str,
    manuscript: Option<&str>,
    made: &mut Made,
) -> Result<Option<String>, ProjectError> {
    fn make_fixed(parent: &Path, fixed: &[Fixed], made: &mut Made) -> io::Result<()> {
        for Fixed(name, inside) in fixed {
            let path = parent.join(name);
            made.folder(path.clone())?;
            make_fixed(&path, inside, made)?;
        }
        Ok(())
    }

    made.folder(root.to_owned())?;
    make_fixed(root, &fixed_folders(COMPENDIUM), made)?;
    let mut first = None;
    if let Some(manuscript) = manuscript {
        const FILE: &str = "Chapter 1.md";
        let folder = disk_name(manuscript);
        let path = root.join(PUBLICATIONS).join(&folder);
        made.folder(path.clone())?;
        made.file(path.join(FILE), "")?;
        let mut entries = Vec::new();
        if folder != manuscript && !manuscript.trim().is_empty() {
            entries.push(("title", Value::Text(manuscript.to_owned())));
        }
        entries.push(("order", Value::List(vec![FILE.to_owned()])));
        made.file(path.join(FOLDER_FILE), &yaml_text(&entries))?;
        first = Some(format!("{PUBLICATIONS}/{folder}/{FILE}"));
    }
    // Last, because it makes the folder a project.
    let mut entries = vec![("format", Value::Text(FORMAT.to_string()))];
    if !name.trim().is_empty() {
        entries.push(("name", Value::Text(name.to_owned())));
    }
    made.file(root.join(PROJECT_FILE), &yaml_text(&entries))?;
    Ok(first)
}

fn yaml_text(entries: &[(&str, Value)]) -> String {
    entries.iter().fold(String::new(), |text, (key, value)| {
        yaml::set(&text, key, Some(value)).expect("a new text can hold any value")
    })
}

/// Whether `folder` has something that is called `name` on Windows or Linux.
pub(crate) fn taken(folder: &Path, name: &str) -> io::Result<bool> {
    let name = folded(name);
    for entry in fs::read_dir(folder)? {
        if folded(&entry?.file_name().to_string_lossy()) == name {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The name of a Markdown file without its ending; `None` for other files.
pub(crate) fn text_stem(name: &str) -> Option<&str> {
    let (stem, ending) = name.rsplit_once('.')?;
    let is_text = ["md", "markdown"]
        .iter()
        .any(|e| ending.eq_ignore_ascii_case(e));
    (is_text && !stem.is_empty()).then_some(stem)
}

/// `title`, if it is the full form of the name on disk. Any other title was written by
/// another program for its own use, or is out of date: then the name on disk counts.
pub(crate) fn title_for(title: Option<String>, disk: &str) -> Option<String> {
    title.filter(|t| !t.trim().is_empty() && t != disk && disk_name(t) == disk)
}

/// Reads the folder at `path`, whose place in the project is `place`, and the full
/// name in its `folder.yaml`. Without `deep`, the folders in it are left empty.
pub(crate) fn read_folder(
    path: &Path,
    place: &str,
    fixed: &[Fixed],
    own_order: bool,
    deep: bool,
) -> (Folder, Option<String>) {
    let mut folder = Folder {
        own_order,
        ..Folder::default()
    };
    let mut entries: Vec<(String, DirEntry)> = Vec::new();
    match fs::read_dir(path) {
        Ok(found) => {
            for entry in found {
                match entry.map(|e| (e.file_name().into_string(), e)) {
                    Ok((Ok(name), entry)) => entries.push((name, entry)),
                    Ok((Err(_), _)) => folder.add_problem(FolderProblem::Names),
                    Err(_) => folder.add_problem(FolderProblem::Unreadable),
                }
            }
        }
        Err(_) => folder.add_problem(FolderProblem::Unreadable),
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    // Lexi's own file, unless a folder has taken its name.
    let own_file = |wanted: &str| {
        let at = called(&entries, wanted)?;
        (!entries[at].1.path().is_dir()).then_some(at)
    };
    let folder_file = own_file(FOLDER_FILE);
    let project_file = own_file(PROJECT_FILE).filter(|_| place.is_empty());
    let fixed_at: Vec<Option<usize>> = fixed.iter().map(|f| called(&entries, f.0)).collect();

    let mut order = None;
    let mut title = None;
    if let Some(at) = folder_file {
        match read_folder_file(&entries[at].1.path()) {
            Ok((read, about)) => {
                (folder.summary, folder.tags) = (about.summary, about.tags);
                match read {
                    Ok(read) => (order, title) = read,
                    Err(problem) => folder.add_problem(problem),
                }
            }
            Err(problem) => folder.add_problem(problem),
        }
    }
    folder.own_order |= order.is_some();

    let read = |i: usize| {
        if Some(i) == folder_file || Some(i) == project_file {
            return Ok(None);
        }
        let (name, entry) = &entries[i];
        let is_fixed = fixed_at.iter().position(|at| *at == Some(i));
        let is_fixed = is_fixed.map(|f| &fixed[f]);
        read_item(name, entry, place, is_fixed, own_order, deep)
    };
    // The folders near the top are read side by side: in a large project that is most of
    // the wait for the tree, which is read again after each change.
    let at_top = deep && place.matches('/').count() + usize::from(!place.is_empty()) < 2;
    let found: Vec<_> = if at_top {
        side_by_side(entries.len(), read)
    } else {
        (0..entries.len()).map(read).collect()
    };
    let mut items: Vec<Item> = Vec::new();
    for found in found {
        match found {
            Ok(item) => items.extend(item),
            Err(problem) => folder.add_problem(problem),
        }
    }
    folder.items = sorted(items, &order.unwrap_or_default());
    place_fixed(&mut folder.items, place, fixed);
    (folder, title)
}

/// The results of `work` for 0 to `count`, in that order, worked out in several threads.
pub(crate) fn side_by_side<T: Send>(count: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    const MOST: usize = 4;
    let threads = thread::available_parallelism().map_or(1, usize::from);
    let threads = threads.min(MOST).min(count);
    if threads < 2 {
        return (0..count).map(work).collect();
    }
    let next = AtomicUsize::new(0);
    let some = || {
        let taken = iter::from_fn(|| Some(next.fetch_add(1, Ordering::Relaxed)));
        let mine = taken.take_while(|i| *i < count);
        mine.map(|i| (i, work(i))).collect::<Vec<_>>()
    };
    let mut results = thread::scope(|scope| {
        // Where the system gives no more threads, this one does all the work.
        let others: Vec<_> = (1..threads)
            .filter_map(|_| thread::Builder::new().spawn_scoped(scope, some).ok())
            .collect();
        let mut results = some();
        for other in others {
            match other.join() {
                Ok(more) => results.extend(more),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }
        results
    });
    results.sort_unstable_by_key(|(i, _)| *i);
    results.into_iter().map(|(_, result)| result).collect()
}

/// The entry with this name. Without regard to case, as names that differ only in case
/// count as the same, but an exact one goes first.
fn called(entries: &[(String, DirEntry)], name: &str) -> Option<usize> {
    let exact = entries.iter().position(|(n, _)| n == name);
    exact.or_else(|| entries.iter().position(|(n, _)| same_name(n, name)))
}

/// The moments in the text of a `lexi.yaml`, each once. `None` if they cannot be read.
pub(crate) fn moments_in(settings: &Settings) -> Option<Vec<String>> {
    let names = match settings.get("moments").ok()? {
        None => Vec::new(),
        Some(Value::List(names)) => names,
        Some(Value::Text(name)) => vec![name],
        Some(_) => return None,
    };
    let mut moments: Vec<String> = Vec::new();
    for name in names.iter().map(|n| n.trim()) {
        let is_known = moments.iter().any(|m| same_moment(m, name));
        if !name.is_empty() && !is_known && !same_moment(name, EARLIER) {
            moments.push(name.to_owned());
        }
    }
    Some(moments)
}

/// The `order` and `title` in a `folder.yaml`.
type OrderAndTitle = Result<(Option<Vec<String>>, Option<String>), FolderProblem>;

/// Those, and what it says about the folder, which can be read also if the order cannot.
fn read_folder_file(path: &Path) -> Result<(OrderAndTitle, Metadata), FolderProblem> {
    let settings = Settings::read(path).map_err(|_| FolderProblem::Order)?;
    let about = settings.metadata().metadata;
    Ok((order_and_title(&settings), about))
}

/// The `order` and `title` in one that is read already.
pub(crate) fn order_and_title(settings: &Settings) -> OrderAndTitle {
    let get = |key| settings.get(key).map_err(|_| FolderProblem::Order);
    let order = match get("order")? {
        None => None,
        Some(Value::List(names)) => Some(names),
        Some(_) => return Err(FolderProblem::Order),
    };
    let title = match get("title")? {
        Some(Value::Text(title)) => Some(title),
        _ => None,
    };
    Ok((order, title))
}

/// One entry of a folder, or `None` if the Explorer does not show it. `fixed` is the
/// fixed folder that has this name.
fn read_item(
    name: &str,
    entry: &DirEntry,
    place: &str,
    fixed: Option<&Fixed>,
    own_order: bool,
    deep: bool,
) -> Result<Option<Item>, FolderProblem> {
    if name.starts_with('.') || is_hidden(entry) {
        return Ok(None);
    }
    let kind = entry.file_type().map_err(|_| FolderProblem::Unreadable)?;
    let path = entry.path();
    let is_publications = place.is_empty() && fixed.is_some_and(|f| f.0 == PUBLICATIONS);
    let place = inside(place, name);
    let mut title = None;
    let content = if kind.is_dir() {
        let own_order = own_order || is_publications;
        let within = fixed.map_or(&[][..], |f| f.1);
        let (folder, full) = if deep {
            read_folder(&path, &place, within, own_order, true)
        } else {
            let file = read_folder_file(&path.join(FOLDER_FILE));
            let read = file.ok().and_then(|(read, _)| read.ok());
            (Folder::default(), read.and_then(|(_, title)| title))
        };
        title = title_for(full, name);
        Content::Folder(folder)
    } else if kind.is_symlink() && path.is_dir() {
        Content::FolderLink
    } else if let Some(stem) = text_stem(name)
        && (kind.is_file() || path.is_file())
    {
        title = title_for(read_title(&path), stem);
        Content::Text
    } else {
        Content::Other
    };
    let is_folder = matches!(content, Content::Folder(_) | Content::FolderLink);
    let fixed = is_folder && fixed.is_some();
    Ok(Some(Item {
        fixed,
        missing: false,
        title: title.filter(|_| !fixed),
        name: name.to_owned(),
        path: place,
        content,
    }))
}

/// The place of `name` in the folder at `place`.
pub(crate) fn inside(place: &str, name: &str) -> String {
    if place.is_empty() {
        name.to_owned()
    } else {
        format!("{place}/{name}")
    }
}

#[cfg(windows)]
fn is_hidden(entry: &DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_HIDDEN: u32 = 2;
    entry
        .metadata()
        .is_ok_and(|m| m.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0)
}

#[cfg(not(windows))]
fn is_hidden(_entry: &DirEntry) -> bool {
    false
}

/// The `title` in a file's YAML header. Only the header is read. A header that cannot
/// be read has none.
pub(crate) fn read_title(path: &Path) -> Option<String> {
    let mut lines = BufReader::new(File::open(path).ok()?);
    let mut line = String::new();
    lines.read_line(&mut line).ok()?;
    if line.trim_start_matches('\u{feff}').trim_end() != "---" {
        return None;
    }
    let mut header = String::new();
    while header.len() < MAX_HEADER {
        line.clear();
        if lines.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let text = line.trim_end();
        if matches!(text, "---" | "...") {
            return match yaml::get(&header, "title") {
                Ok(Some(Value::Text(title))) => Some(title),
                _ => None,
            };
        }
        header.push_str(line.trim_end_matches(['\r', '\n']));
        header.push('\n');
    }
    None
}

/// The items in the order of `order`; those it does not name come last, folders first,
/// by name.
fn sorted(mut items: Vec<Item>, order: &[String]) -> Vec<Item> {
    let is_file = |i: &Item| !matches!(i.content, Content::Folder(_) | Content::FolderLink);
    items.sort_by(|a, b| {
        is_file(a)
            .cmp(&is_file(b))
            .then_with(|| compare(a.shown_name(), b.shown_name()))
            .then_with(|| a.name.cmp(&b.name))
    });
    let mut places: HashMap<&str, usize> = HashMap::new();
    let mut folded_places: HashMap<String, usize> = HashMap::new();
    for (i, name) in order.iter().enumerate() {
        places.entry(name).or_insert(i);
        folded_places.entry(folded(name)).or_insert(i);
    }
    // A name whose case was changed by another program keeps its place.
    items.sort_by_key(|item| {
        let exact = places.get(item.name.as_str()).copied();
        exact
            .or_else(|| folded_places.get(&folded(&item.name)).copied())
            .unwrap_or(usize::MAX)
    });
    items
}

/// Puts the fixed folders first, in their own order, and adds those that are not there.
/// One whose name a file has taken is left out, as it could not be made.
fn place_fixed(items: &mut Vec<Item>, place: &str, fixed: &[Fixed]) {
    let mut next = 0;
    for Fixed(name, within) in fixed {
        let has_name = |item: &Item| same_name(&item.name, name);
        let item = if let Some(at) = items.iter().position(|i| i.fixed && has_name(i)) {
            items.remove(at)
        } else if items.iter().any(has_name) {
            continue;
        } else {
            missing_folder(place, name, within)
        };
        items.insert(next, item);
        next += 1;
    }
}

fn missing_folder(place: &str, name: &str, within: &[Fixed]) -> Item {
    let path = inside(place, name);
    let mut items = Vec::new();
    place_fixed(&mut items, &path, within);
    Item {
        name: name.to_owned(),
        title: None,
        fixed: true,
        missing: true,
        content: Content::Folder(Folder {
            items,
            own_order: path == PUBLICATIONS,
            ..Folder::default()
        }),
        path,
    }
}

#[cfg(test)]
mod tests {
    use std::panic::catch_unwind;

    use super::*;

    #[test]
    fn work_side_by_side_keeps_its_order() {
        for count in [0, 1, 2, 7, 100, 1_000] {
            let expected: Vec<_> = (0..count).map(|i| i * 3).collect();
            assert_eq!(side_by_side(count, |i| i * 3), expected);
        }
        let failed = catch_unwind(|| side_by_side(50, |i| assert_ne!(i, 30)));
        assert!(failed.is_err());
    }
}
