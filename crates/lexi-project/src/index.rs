//! What the files of a project say about themselves, where their links lead, and what links
//! to a file (M4_PLAN 3.3, ADR-0018).
//!
//! The index is in memory only. It follows the project's tree: [`Index::update`] takes the
//! files that are there now, reads those that are new or have changed on disk, and works out
//! afresh where all links lead. What an event says does not matter to it.

use std::collections::HashMap;
use std::fs::{self, Metadata};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use lexi_core::markdown::{HeaderMetadata, TextLink, link_target_is_writable, links, metadata_of};

use crate::file::{self, FileError, Version};
use crate::names::folded;
use crate::project::{Content, Folder, side_by_side, text_stem};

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
    file: Listed,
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
    entries: Vec<Entry>,
    by_path: HashMap<String, usize>,
    names: Names,
}

impl Index {
    /// An empty index for the project in the folder `root`.
    #[must_use]
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            entries: Vec::new(),
            by_path: HashMap::new(),
            names: Names::default(),
        }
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
        let read: Vec<_> = {
            let known = |file: &Listed| {
                let i = self.by_path.get(&file.path)?;
                Some(&self.entries[*i]).filter(|e| e.file.is_text)
            };
            side_by_side(files.len(), |i| {
                let file = &files[i];
                if !file.is_text {
                    return Some((None, None));
                }
                goes_on().then(|| read(&self.root.join(&file.path), known(file)))
            })
        };
        let read: Vec<_> = read.into_iter().collect::<Option<_>>()?;
        let is_same = files.len() == self.entries.len()
            && (files.iter().zip(&read).zip(&self.entries))
                .all(|((file, (_, contents)), e)| *file == e.file && *contents == e.contents);
        if is_same {
            for (entry, (stamp, _)) in self.entries.iter_mut().zip(read) {
                entry.stamp = stamp;
            }
            return Some(false);
        }
        let entries = files.into_iter().zip(read);
        self.entries = entries
            .map(|(file, (stamp, contents))| Entry {
                file,
                stamp,
                contents,
                links: Vec::new(),
                linked_from: Vec::new(),
            })
            .collect();
        self.connect();
        Some(true)
    }

    /// Reads the files again that have changed on disk. What was made, moved or deleted since
    /// the last [`update`](Self::update) needs another one.
    pub fn look_again(&mut self) -> bool {
        self.update(self.entries.iter().map(|e| e.file.clone()).collect())
    }

    /// Works out where all links lead.
    fn connect(&mut self) {
        let paths = self.entries.iter().map(|e| &e.file);
        self.by_path = paths
            .enumerate()
            .map(|(i, file)| (file.path.clone(), i))
            .collect();
        self.names = Names::new(self.entries.iter().map(|e| &e.file));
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
                let to = self.resolve(target);
                if let Target::File(path) = &to
                    && let Some(to) = self.by_path.get(path)
                {
                    linked_from[*to].push((i, place));
                }
                links.push(Reference { place, to });
            }
            self.entries[i].links = links;
        }
        for (entry, linked_from) in self.entries.iter_mut().zip(linked_from) {
            entry.linked_from = linked_from;
        }
    }

    /// The files, in the order of the tree.
    pub fn files(&self) -> impl Iterator<Item = &Listed> {
        self.entries.iter().map(|e| &e.file)
    }

    fn entry(&self, path: &str) -> Option<&Entry> {
        self.by_path.get(path).map(|i| &self.entries[*i])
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
        let path_of = |i: usize| &*self.entries[i].file.path;
        found.iter().map(move |(i, place)| (path_of(*i), *place))
    }

    /// What a target, as it stands in `[[…]]` before a `|`, leads to.
    #[must_use]
    pub fn resolve(&self, target: &str) -> Target {
        // A line break is a space, as everywhere in a paragraph (ADR-0010).
        let target = if target.contains('\n') {
            let lines: Vec<&str> = target.lines().map(str::trim).collect();
            &*lines.join(" ")
        } else {
            target
        };
        let (name, place) = match target.split_once('#') {
            Some((name, _)) => (name.trim(), true),
            None => (target.trim(), false),
        };
        if name.is_empty() {
            return if place { Target::Here } else { Target::Nothing };
        }
        let path = |i: &usize| self.entries[*i].file.path.clone();
        match &*self.names.find(name, |i| &self.entries[i].file) {
            [] => Target::Nothing,
            [only] => Target::File(path(only)),
            several => Target::Unclear(several.iter().map(path).collect()),
        }
    }

    /// What to write in a link so that it leads to the file at `path`: its name if that is
    /// enough, else the path, and the ending only where nothing else tells two files apart.
    /// `None` if no link can lead there.
    #[must_use]
    pub fn target_for(&self, path: &str) -> Option<String> {
        let file = &self.entry(path)?.file;
        let without = |text: &str| stem_of(file, text).to_owned();
        let name = path.rsplit('/').next().unwrap_or(path);
        let forms = [without(name), without(path), path.to_owned()];
        forms.into_iter().find(|target| {
            link_target_is_writable(target)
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
            let contents = Contents {
                version,
                header: metadata_of(&text),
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
