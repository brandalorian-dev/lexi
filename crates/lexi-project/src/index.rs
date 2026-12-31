//! What the files of a project say about themselves, where their links lead, and what links
//! to a file (M4_PLAN 3.3, ADR-0018).
//!
//! The index is in memory only. It follows the project's tree: [`Index::update`] takes the
//! files that are there now, reads those that are new or have changed on disk, and works out
//! afresh where all links lead. What an event says does not matter to it.

use std::collections::{HashMap, HashSet};
use std::fs::{self, Metadata};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use lexi_core::link_name;
use lexi_core::markdown::{
    HeaderMetadata, TextLink, link_target_is_writable, links, metadata_of, unread_links,
};
use lexi_core::metadata::NameKind;

use crate::file::{self, FileError, Version};
use crate::names::folded;
use crate::project::{COMPENDIUM, Content, Folder, side_by_side, text_stem};

/// A file of the project, as its tree has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    /// The place in the project, with `/` between the names.
    pub path: String,
    /// What the user calls it, where that cannot be a name on disk.
    pub title: Option<String>,
    /// A Markdown file.
    pub is_text: bool,
}

/// All files in a tree.
#[must_use]
pub fn listed(tree: &Folder) -> Vec<Listed> {
    fn add(folder: &Folder, files: &mut Vec<Listed>) {
        for item in &folder.items {
            let is_text = match &item.content {
                Content::Folder(folder) => {
                    add(folder, files);
                    continue;
                }
                Content::FolderLink => continue,
                Content::Text => true,
                Content::Other => false,
            };
            files.push(Listed {
                path: item.path.clone(),
                title: item.title.clone(),
                is_text,
            });
        }
    }
    let mut files = Vec::new();
    add(tree, &mut files);
    files
}

/// What a Markdown file holds, as far as the index is concerned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contents {
    pub version: Version,
    pub header: HeaderMetadata,
    /// The links in its text.
    pub links: Vec<TextLink>,
    /// What links in the header name that cannot be read, as far as that shows.
    pub unread: Vec<String>,
}

/// What a link leads to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// The file at this place.
    File(String),
    /// Any of these, as the link says too little.
    Unclear(Vec<String>),
    /// A place in the file that the link is in.
    Here,
    Nothing,
}

/// Which of the links in a file one is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LinkPlace {
    /// By its number in the metadata of the header.
    Header(usize),
    /// By its number in [`Contents::links`].
    Text(usize),
}

/// A link in a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference {
    pub place: LinkPlace,
    pub to: Target,
}

/// When a file was changed last, and its size. Two that are equal stand for the same contents.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Stamp {
    modified: SystemTime,
    len: u64,
    own: Own,
}

/// What tells a file from another one that takes its place, also with the same time and size:
/// its number, and when anything about it changed, which no program can set back.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Own {
    number: u64,
    changed: (i64, i64),
}

/// How old a change must be for the time to tell it from a later one: file systems count in
/// steps of up to two seconds.
const SETTLED: Duration = Duration::from_secs(3);

impl Stamp {
    /// `None` if the file cannot be looked at, or has just been changed.
    fn of(path: &Path) -> Option<Self> {
        let (data, own) = look_at(path).ok()?;
        let modified = data.modified().ok()?;
        let age = SystemTime::now().duration_since(modified).ok()?;
        if age < SETTLED {
            return None;
        }
        Some(Self {
            modified,
            len: data.len(),
            own,
        })
    }
}

#[cfg(unix)]
fn look_at(path: &Path) -> io::Result<(Metadata, Own)> {
    use std::os::unix::fs::MetadataExt;
    let data = fs::metadata(path)?;
    let own = Own {
        number: data.ino(),
        changed: (data.ctime(), data.ctime_nsec()),
    };
    Ok((data, own))
}

// Not the time a file was made: Windows gives a file that of the one which had its name shortly
// before.
#[cfg(windows)]
#[allow(unsafe_code)] // The standard library has neither of the two.
fn look_at(path: &Path) -> io::Result<(Metadata, Own)> {
    use std::mem::size_of;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;

    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, FILE_BASIC_INFO, FILE_READ_ATTRIBUTES, FileBasicInfo,
        GetFileInformationByHandle, GetFileInformationByHandleEx,
    };

    let file = fs::File::options()
        .access_mode(FILE_READ_ATTRIBUTES)
        .open(path)?;
    let mut basic = FILE_BASIC_INFO::default();
    let mut about = BY_HANDLE_FILE_INFORMATION::default();
    let size = u32::try_from(size_of::<FILE_BASIC_INFO>()).unwrap_or(0);
    // SAFETY: `file` is open during both calls, and each gets a structure of the kind and size
    // that it fills.
    let is_known = unsafe {
        let handle = file.as_raw_handle();
        GetFileInformationByHandleEx(handle, FileBasicInfo, (&raw mut basic).cast(), size) != 0
            && GetFileInformationByHandle(handle, &raw mut about) != 0
    };
    if !is_known {
        return Err(io::Error::last_os_error());
    }
    let own = Own {
        number: u64::from(about.nFileIndexHigh) << 32 | u64::from(about.nFileIndexLow),
        changed: (basic.ChangeTime, 0),
    };
    Ok((file.metadata()?, own))
}

struct Entry {
    /// `None` if it has to be read again in any case.
    stamp: Option<Stamp>,
    /// `None` for a file that is no Markdown, or cannot be read.
    contents: Option<Arc<Contents>>,
    links: Vec<Reference>,
    /// The files with links to it, by their number, and which of their links those are.
    linked_from: Vec<(usize, LinkPlace)>,
}

pub struct Index {
    root: PathBuf,
    places: Places,
    /// One for each file, in the same order.
    entries: Vec<Entry>,
    /// The files that are new, and since when.
    lately: Vec<(String, Instant)>,
    left: Vec<(String, String)>,
    /// Where Lexi has moved files since, or that they are gone.
    moved: HashMap<String, Option<String>>,
    /// What the Compendium is called in the project.
    compendium: String,
    /// The project's own kinds of names.
    name_kinds: Vec<NameKind>,
    /// See [`take_changed`](Self::take_changed).
    changed: bool,
}

/// A program that moves a file can make the new one a while before the old one goes. For so
/// long a file counts as new.
const NEW_FOR: Duration = Duration::from_secs(10);

impl Index {
    /// An empty index for the project in the folder `root`.
    #[must_use]
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            places: Places::default(),
            entries: Vec::new(),
            lately: Vec::new(),
            left: Vec::new(),
            moved: HashMap::new(),
            compendium: COMPENDIUM.to_owned(),
            name_kinds: Vec::new(),
            changed: false,
        }
    }

    /// What the Compendium is called in the project ([`Project::compendium`]). An index does not
    /// read that itself.
    ///
    /// [`Project::compendium`]: crate::project::Project::compendium
    pub fn set_compendium(&mut self, name: &str) {
        if self.compendium != name {
            name.clone_into(&mut self.compendium);
            self.changed = true;
        }
    }

    /// The project's own kinds of names
    /// ([`Project::own_name_kinds`](crate::project::Project::own_name_kinds)). Only so that
    /// others hear of a change: which names are found in texts depends on them.
    pub fn set_name_kinds(&mut self, kinds: Vec<NameKind>) {
        if self.name_kinds != kinds {
            self.name_kinds = kinds;
            self.changed = true;
        }
    }

    #[must_use]
    pub fn compendium(&self) -> &str {
        &self.compendium
    }

    /// Whether anything in the index has changed since this was called last, by an update, an
    /// operation or files that Lexi has moved.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// Makes it an index of these files, as they are on disk now. Returns whether anything
    /// in it has changed.
    pub fn update(&mut self, files: Vec<Listed>) -> bool {
        self.update_while(files, &|| true).unwrap_or(false)
    }

    /// The same as long as `goes_on` says so, which is asked before each file. Otherwise it
    /// returns `None` and the index stays as it is.
    pub fn update_while(
        &mut self,
        files: Vec<Listed>,
        goes_on: &(dyn Fn() -> bool + Sync),
    ) -> Option<bool> {
        let is_connected = self.take_moved();
        let read: Vec<_> = {
            let known = |file: &Listed| {
                let i = *self.places.by_path.get(&file.path)?;
                self.places.files[i].is_text.then(|| &self.entries[i])
            };
            side_by_side(files.len(), |i| {
                let file = &files[i];
                if !file.is_text {
                    return Some((None, None));
                }
                goes_on().then(|| read(&self.root.join(&file.path), known(file)))
            })
        };
        let Some(read) = read.into_iter().collect::<Option<Vec<_>>>() else {
            if !is_connected {
                self.connect();
            }
            return None;
        };
        let is_same = files == self.places.files
            && (read.iter().zip(&self.entries)).all(|((_, new), e)| *new == e.contents);
        if is_same {
            for (entry, (stamp, _)) in self.entries.iter_mut().zip(read) {
                entry.stamp = stamp;
            }
            if !is_connected {
                self.connect();
            }
            return Some(false);
        }
        self.changed = true;
        let places = Places::new(files);
        // Where links to a file that is gone led shows only once they are connected.
        let is_gone = |file: &Listed| !places.has(&file.path);
        if !is_connected && self.places.files.iter().any(is_gone) {
            self.connect();
        }
        self.look_for_moved(&places, &read);
        self.places = places;
        self.entries = read
            .into_iter()
            .map(|(stamp, contents)| Entry {
                stamp,
                contents,
                links: Vec::new(),
                linked_from: Vec::new(),
            })
            .collect();
        self.connect();
        Some(true)
    }

    /// Notes the links to files that are gone, if each is at another place now: exactly one
    /// new file has the same contents.
    fn look_for_moved(&mut self, now: &Places, read: &[(Option<Stamp>, Option<Arc<Contents>>)]) {
        let is_first = self.places.files.is_empty();
        let new = now
            .files
            .iter()
            .filter(|f| !is_first && !self.places.has(&f.path));
        let new: Vec<_> = new.map(|f| (f.path.clone(), Instant::now())).collect();
        self.lately
            .retain(|(path, since)| since.elapsed() < NEW_FOR && now.has(path));
        self.lately.extend(new);

        let empty = Version::of(b"");
        let version = |contents: &Option<Arc<Contents>>| {
            let version = contents.as_ref().map(|c| c.version.clone());
            version.filter(|v| *v != empty)
        };
        let gone: Vec<(usize, Version)> = (self.places.files.iter().zip(&self.entries))
            .enumerate()
            .filter(|(_, (file, _))| !now.has(&file.path))
            .filter_map(|(i, (_, entry))| Some((i, version(&entry.contents)?)))
            .collect();
        for (i, was) in &gone {
            let is_same = |(path, _): &&(String, Instant)| {
                let there = now.by_path.get(path);
                there.and_then(|n| version(&read[*n].1)).as_ref() == Some(was)
            };
            let mut same = self.lately.iter().filter(is_same);
            let (Some((to, _)), None) = (same.next(), same.next()) else {
                continue;
            };
            if gone.iter().filter(|(_, v)| v == was).count() > 1 {
                continue;
            }
            let from = &self.places.files[*i].path;
            for (_, path) in self.left.iter_mut().filter(|(_, path)| path == from) {
                path.clone_from(to);
            }
            for (from, place) in &self.entries[*i].linked_from {
                if let Some(target) = self.target_at(*from, *place) {
                    self.left.push((link_name(target).0, to.clone()));
                }
            }
        }
    }

    fn target_at(&self, file: usize, place: LinkPlace) -> Option<&str> {
        let contents = self.entries[file].contents.as_ref()?;
        match place {
            LinkPlace::Header(k) => Some(contents.header.metadata.links.get(k)?.target()),
            LinkPlace::Text(k) => Some(&contents.links.get(k)?.target),
        }
    }

    /// Those of the links that are left behind which are still there and lead nowhere.
    fn still_left(&mut self) -> Vec<(String, String)> {
        let mut left = std::mem::take(&mut self.left);
        if left.is_empty() {
            return left;
        }
        let mut said = HashSet::new();
        for (i, entry) in self.entries.iter().enumerate() {
            let nowhere = entry.links.iter().filter(|l| l.to == Target::Nothing);
            said.extend(nowhere.filter_map(|l| Some(link_name(self.target_at(i, l.place)?).0)));
        }
        left.retain(|(name, path)| self.places.has(path) && said.contains(name));
        left.sort();
        left.dedup_by(|(a, _), (b, _)| a == b);
        left
    }

    /// What links say that led to a file which another program has renamed or moved, as far
    /// as that can be told, and where the file is now. They lead nowhere;
    /// [`Project::catch_up`](crate::project::Project::catch_up) lets them follow.
    #[must_use]
    pub fn left_behind(&self) -> &[(String, String)] {
        &self.left
    }

    /// To call after Lexi has moved files: `place` says where each is now, or `None` if it is
    /// gone. So they do not count as moved by another program. The index has that after the
    /// next [`update`](Self::update), which an operation does not wait for.
    pub(crate) fn moved(&mut self, place: impl Fn(&str) -> Option<String>) {
        if !self.take_moved() {
            self.connect();
        }
        let files = self.places.files.iter().map(|f| &f.path);
        let known = files.chain(self.left.iter().map(|(_, path)| path));
        let known = known.chain(self.lately.iter().map(|(path, _)| path));
        let moved = known.map(|path| (path.clone(), place(path)));
        self.moved = moved
            .filter(|(old, now)| now.as_ref() != Some(old))
            .collect();
    }

    /// Puts the files where Lexi has moved them. Returns whether the links are right: if not,
    /// [`connect`](Self::connect) has to follow. An update mostly gives the files another order
    /// and does that itself, and it is most of the work in a large project.
    #[must_use]
    fn take_moved(&mut self) -> bool {
        if self.moved.is_empty() {
            return true;
        }
        self.changed = true;
        let moved = std::mem::take(&mut self.moved);
        let place = |path: &str| match moved.get(path) {
            Some(now) => now.clone(),
            None => Some(path.to_owned()),
        };
        let files = std::mem::take(&mut self.places).files.into_iter();
        let count = self.entries.len();
        let there = files.zip(std::mem::take(&mut self.entries));
        let there = there.filter_map(|(mut file, entry)| {
            file.path = place(&file.path)?;
            Some((file, entry))
        });
        let (files, entries) = there.unzip();
        self.places = Places::new(files);
        self.entries = entries;
        self.lately.retain_mut(|(path, _)| follow(path, place));
        self.left.retain_mut(|(_, path)| follow(path, place));
        // The entries name each other by number, which `look_for_moved` needs.
        let is_connected = self.entries.len() < count;
        if is_connected {
            self.connect();
        }
        is_connected
    }

    /// Reads the files again that have changed on disk. What was made, moved or deleted since
    /// the last [`update`](Self::update) needs another one.
    pub fn look_again(&mut self) -> bool {
        self.update(self.places.files.clone())
    }

    /// Works out where all links lead, and which of those left behind still lead nowhere.
    fn connect(&mut self) {
        // Most links say the same as others.
        let mut known: HashMap<String, (Target, Option<usize>)> = HashMap::new();
        let mut linked_from: Vec<Vec<(usize, LinkPlace)>> = Vec::new();
        linked_from.resize_with(self.entries.len(), Vec::new);
        for i in 0..self.entries.len() {
            let Some(contents) = self.entries[i].contents.clone() else {
                continue;
            };
            let in_header = contents.header.metadata.links.iter().enumerate();
            let in_header = in_header.map(|(k, l)| (LinkPlace::Header(k), l.target()));
            let in_text = contents.links.iter().enumerate();
            let in_text = in_text.map(|(k, l)| (LinkPlace::Text(k), &*l.target));
            let mut links = Vec::new();
            for (place, target) in in_header.chain(in_text) {
                if !known.contains_key(target) {
                    let to = self.resolve(target);
                    let at = match &to {
                        Target::File(path) => self.places.by_path.get(path).copied(),
                        _ => None,
                    };
                    known.insert(target.to_owned(), (to, at));
                }
                let (to, at) = &known[target];
                if let Some(at) = at {
                    linked_from[*at].push((i, place));
                }
                let to = to.clone();
                links.push(Reference { place, to });
            }
            self.entries[i].links = links;
        }
        for (entry, linked_from) in self.entries.iter_mut().zip(linked_from) {
            entry.linked_from = linked_from;
        }
        self.left = self.still_left();
    }

    /// The files, in the order of the tree.
    pub fn files(&self) -> impl Iterator<Item = &Listed> {
        self.places.files.iter()
    }

    fn entry(&self, path: &str) -> Option<&Entry> {
        let i = *self.places.by_path.get(path)?;
        self.entries.get(i)
    }

    /// The file at a place in the project.
    #[must_use]
    pub fn file(&self, path: &str) -> Option<&Listed> {
        self.places.files.get(*self.places.by_path.get(path)?)
    }

    /// What is in a Markdown file; `None` for other files and those that cannot be read.
    #[must_use]
    pub fn contents(&self, path: &str) -> Option<&Contents> {
        self.entry(path)?.contents.as_deref()
    }

    /// The links in a file, those in the header first.
    #[must_use]
    pub fn links_from(&self, path: &str) -> &[Reference] {
        self.entry(path).map_or(&[], |e| &e.links)
    }

    /// The links that lead to a file: the path of the file each is in, and which one it is.
    pub fn links_to(&self, path: &str) -> impl Iterator<Item = (&str, LinkPlace)> {
        let found = self.entry(path).map_or(&[][..], |e| &e.linked_from);
        let path_of = |i: usize| &*self.places.files[i].path;
        found.iter().map(move |(i, place)| (path_of(*i), *place))
    }

    /// What a target, as it stands in `[[…]]` before a `|`, leads to.
    #[must_use]
    pub fn resolve(&self, target: &str) -> Target {
        self.places.resolve(target)
    }

    /// What to write in a link so that it leads to the file at `path`: its name if that is
    /// enough, else the path, and the ending only where nothing else tells two files apart.
    /// `None` if no link can lead there.
    #[must_use]
    pub fn target_for(&self, path: &str) -> Option<String> {
        self.places.target_for(path, |_| true)
    }
}

/// Where the files are, and with that what a link means.
#[derive(Default)]
pub(crate) struct Places {
    files: Vec<Listed>,
    by_path: HashMap<String, usize>,
    names: Names,
}

impl Places {
    pub(crate) fn new(files: Vec<Listed>) -> Self {
        let paths = files.iter().enumerate();
        Self {
            by_path: paths.map(|(i, file)| (file.path.clone(), i)).collect(),
            names: Names::new(files.iter()),
            files,
        }
    }

    pub(crate) fn has(&self, path: &str) -> bool {
        self.by_path.contains_key(path)
    }

    pub(crate) fn resolve(&self, target: &str) -> Target {
        let (name, place) = link_name(target);
        if name.is_empty() {
            return if place.is_empty() {
                Target::Nothing
            } else {
                Target::Here
            };
        }
        let path = |i: &usize| self.files[*i].path.clone();
        match &*self.names.find(&name, |i| &self.files[i]) {
            [] => Target::Nothing,
            [only] => Target::File(path(only)),
            several => Target::Unclear(several.iter().map(path).collect()),
        }
    }

    /// See [`Index::target_for`]. Only one that `may` be used.
    pub(crate) fn target_for(&self, path: &str, may: impl Fn(&str) -> bool) -> Option<String> {
        let file = &self.files[*self.by_path.get(path)?];
        let without = |text: &str| stem_of(file, text).to_owned();
        let name = path.rsplit('/').next().unwrap_or(path);
        let forms = [without(name), without(path), path.to_owned()];
        forms.into_iter().find(|target| {
            may(target)
                && link_target_is_writable(target)
                && !target.contains(['#', '^'])
                && matches!(self.resolve(target), Target::File(to) if to == path)
        })
    }
}

/// A name or path without its ending, if the file is Markdown. Others keep theirs.
fn stem_of<'a>(file: &Listed, name: &'a str) -> &'a str {
    if file.is_text {
        text_stem(name).unwrap_or(name)
    } else {
        name
    }
}

/// Puts the path where the file is now. False if it is gone.
fn follow(path: &mut String, place: impl Fn(&str) -> Option<String>) -> bool {
    let now = place(path);
    let is_there = now.is_some();
    *path = now.unwrap_or_default();
    is_there
}

/// Reads a file, unless `known` still says what is in it.
fn read(path: &Path, known: Option<&Entry>) -> (Option<Stamp>, Option<Arc<Contents>>) {
    // Taken before reading: a change after that has another one.
    let stamp = Stamp::of(path);
    if let Some(known) = known
        && stamp.is_some()
        && known.stamp == stamp
    {
        return (stamp, known.contents.clone());
    }
    let old = known.and_then(|k| k.contents.as_ref());
    match file::read(path) {
        // Mostly the same, as after a program that only touches files.
        Ok((_, version)) if old.is_some_and(|o| o.version == version) => (stamp, old.cloned()),
        Ok((text, version)) => {
            let header = metadata_of(&text);
            let contents = Contents {
                version,
                unread: unread_links(&text, &header),
                header,
                links: links(&text),
            };
            (stamp, Some(Arc::new(contents)))
        }
        Err(FileError::NotText) => (stamp, None),
        // Another program may be writing it.
        Err(_) => (None, old.cloned()),
    }
}

/// The files by their names, for finding what a link means.
#[derive(Default)]
struct Names(HashMap<String, Vec<usize>>);

impl Names {
    fn new<'a>(files: impl Iterator<Item = &'a Listed>) -> Self {
        let mut names: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, file) in files.enumerate() {
            let name = file.path.rsplit('/').next().unwrap_or(&file.path);
            let stem = stem_of(file, name);
            names.entry(folded(name)).or_default().push(i);
            if stem != name {
                names.entry(folded(stem)).or_default().push(i);
            }
        }
        Self(names)
    }

    /// The files that `target`, a name or a path, can mean. Of several these are left, in
    /// this order: those whose path from the project's folder it is, those whose name it has
    /// with the ending, and those written with the same capitals.
    fn find<'a>(&self, target: &str, file: impl Fn(usize) -> &'a Listed) -> Vec<usize> {
        let name = target.rsplit('/').next().unwrap_or(target);
        let Some(found) = self.0.get(&folded(name)) else {
            return Vec::new();
        };
        let wanted = folded(target);
        let whole = |i: &usize| folded(&file(*i).path);
        let stem = |i: &usize| folded(stem_of(file(*i), &file(*i).path));
        let ends = |path: &str| {
            let before = path.strip_suffix(&*wanted);
            before.is_some_and(|b| b.is_empty() || b.ends_with('/'))
        };
        let mut found = found.clone();
        found.retain(|i| ends(&whole(i)) || ends(&stem(i)));
        let mut prefer = |is_better: &dyn Fn(&usize) -> bool| {
            if found.len() > 1 && found.iter().any(is_better) {
                found.retain(is_better);
            }
        };
        prefer(&|i| whole(i) == wanted || stem(i) == wanted);
        prefer(&|i| ends(&whole(i)));
        prefer(&|i| {
            let path = &file(*i).path;
            path.ends_with(target) || stem_of(file(*i), path).ends_with(target)
        });
        found
    }
}
