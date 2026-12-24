//! Reading the folder that an author writes.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use lexi_project::file::{self, FileError};
use lexi_project::names::{compare, folded, same_name};

use crate::source::{Listed, read_pack_file, read_topic_file};
use crate::{Pack, Problem, Severity, Topic};

/// The file about the pack, at the top of its folder.
pub const PACK_FILE: &str = "pack.yaml";
/// The file with a folder's own words and settings.
pub const TOPIC_FILE: &str = "topic.yaml";

/// How many topics can be inside each other.
const MAX_DEPTH: usize = 32;

/// Reads and checks the pack in the folder at `path`. There is a pack unless one of the
/// problems is an error. Nothing on disk is changed.
#[must_use]
pub fn read(path: &Path) -> (Option<Pack>, Vec<Problem>) {
    let mut walk = Walk::default();
    let pack = walk.pack(path);
    let broken = walk.problems.iter().any(Problem::is_error);
    (pack.filter(|_| !broken), walk.problems)
}

#[derive(Default)]
struct Walk {
    problems: Vec<Problem>,
}

/// A topic with the name of its file or folder.
struct Found {
    /// The file or folder, from the top of the pack.
    place: String,
    disk: String,
    topic: Topic,
}

struct Item {
    name: String,
    path: PathBuf,
    is_folder: bool,
}

impl Walk {
    fn add(&mut self, file: &str, severity: Severity, message: impl Into<String>) {
        self.problems.push(Problem {
            file: file.to_owned(),
            line: None,
            severity,
            message: message.into(),
        });
    }

    fn pack(&mut self, path: &Path) -> Option<Pack> {
        // Without this file the folder may be anything, so nothing else is read.
        let mut items = self.list(path, "")?;
        let at = items
            .iter()
            .position(|i| !i.is_folder && same_name(&i.name, PACK_FILE));
        let Some(at) = at else {
            let like = items
                .iter()
                .find(|i| almost_yaml(&i.name).is_some_and(|stem| same_name(stem, "pack")));
            let message = like.map_or_else(
                || "This file is missing, so the folder is not a vocabulary pack.".into(),
                |item| format!("This file is missing. Rename \"{}\" to it.", item.name),
            );
            self.add(PACK_FILE, Severity::Error, message);
            return None;
        };
        let file = items.remove(at);
        let text = self.text(&file.path, &file.name)?;
        let (about, problems) = read_pack_file(&file.name, &text);
        self.problems.extend(problems);
        let topics = self.topics(items, "", &file.name, &about.order, 1);
        if topics.is_empty() {
            let message = "The pack has no topics yet. Add a file such as \"Rain.yaml\".";
            self.add(&file.name, Severity::Warning, message);
        }
        Some(Pack {
            id: about.id,
            name: about.name,
            version: about.version,
            language: about.language,
            author: about.author,
            license: about.license,
            description: about.description,
            topics,
        })
    }

    /// What is in a folder, by name, without hidden things.
    fn list(&mut self, path: &Path, place: &str) -> Option<Vec<Item>> {
        let shown = if place.is_empty() { "." } else { place };
        let entries = match fs::read_dir(path) {
            Ok(entries) => entries,
            Err(e) => {
                self.add(
                    shown,
                    Severity::Error,
                    format!("This folder cannot be read: {e}."),
                );
                return None;
            }
        };
        let mut items = Vec::new();
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(e) => {
                    let message = format!("Part of this folder cannot be read: {e}.");
                    self.add(shown, Severity::Error, message);
                    continue;
                }
            };
            let Ok(name) = entry.file_name().into_string() else {
                let lossy = entry.file_name().to_string_lossy().into_owned();
                let message = "This name is not valid Unicode text. Rename it.";
                self.add(&join(place, &lossy), Severity::Error, message);
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            // A link to a folder could lead back here, so it is neither.
            let is_folder = entry.file_type().is_ok_and(|t| t.is_dir());
            if is_folder || path.is_file() {
                items.push(Item {
                    name,
                    path,
                    is_folder,
                });
            }
        }
        items.sort_by(|a, b| compare(&a.name, &b.name));
        Some(items)
    }

    fn text(&mut self, path: &Path, place: &str) -> Option<String> {
        let message = match file::read(path) {
            Ok((text, _)) => return Some(text),
            Err(FileError::NotText) => {
                "This file is not in UTF-8. Save it again with the encoding UTF-8.".into()
            }
            Err(FileError::Io(e)) => format!("This file cannot be read: {e}."),
            Err(_) => "This file cannot be read.".into(),
        };
        self.add(place, Severity::Error, message);
        None
    }

    /// The topics among `items`, the content of the folder `place`, in their final order.
    fn topics(
        &mut self,
        items: Vec<Item>,
        place: &str,
        order_file: &str,
        order: &[Listed],
        depth: usize,
    ) -> Vec<Topic> {
        let mut found: Vec<Found> = Vec::new();
        for item in items {
            let at = join(place, &item.name);
            let topic = if item.is_folder {
                self.folder(&item, &at, depth)
            } else if let Some(stem) = yaml_stem(&item.name) {
                if place.is_empty() && same_name(&item.name, TOPIC_FILE) {
                    let message = "The top of a pack has no words of its own. Give this file the name of its topic.";
                    self.add(&at, Severity::Error, message);
                    continue;
                }
                Some(self.file(&item, &at, stem))
            } else {
                if let Some(stem) = almost_yaml(&item.name) {
                    let message = format!(
                        "This file is left out. If it is a topic, rename it to \"{stem}.yaml\"."
                    );
                    self.add(&at, Severity::Warning, message);
                }
                None
            };
            if let Some((disk, topic)) = topic {
                found.push(Found {
                    place: at,
                    disk,
                    topic,
                });
            }
        }
        self.same_names(&found);
        self.sorted(found, order_file, order)
    }

    fn file(&mut self, item: &Item, place: &str, stem: &str) -> (String, Topic) {
        let topic = self.read_topic(&item.path, place, stem, false).0;
        (stem.to_owned(), topic)
    }

    /// Reads the file of a topic, and says whether that went without an error. Without
    /// one, a topic that has nothing in it gets a warning.
    fn read_topic(
        &mut self,
        path: &Path,
        place: &str,
        name: &str,
        folder: bool,
    ) -> (Topic, Vec<Listed>, bool) {
        let mut topic = Topic {
            name: name.trim().to_owned(),
            ..Topic::default()
        };
        let Some(text) = self.text(path, place) else {
            return (topic, Vec::new(), false);
        };
        let (read, problems) = read_topic_file(place, &text, folder);
        let fine = !problems.iter().any(Problem::is_error);
        self.problems.extend(problems);
        if let Some(title) = read.title {
            topic.name = title;
        }
        topic.description = read.description;
        topic.words = read.words;
        topic.groups = read.groups;
        if fine && !folder && topic.words.is_empty() && topic.groups.is_empty() {
            self.add(place, Severity::Warning, "This topic has no words yet.");
        }
        (topic, read.order, fine)
    }

    /// The topic of a folder; `None` if there is no topic in it.
    fn folder(&mut self, item: &Item, place: &str, depth: usize) -> Option<(String, Topic)> {
        if depth > MAX_DEPTH {
            let message = format!("Topics can be at most {MAX_DEPTH} levels deep.");
            self.add(place, Severity::Error, message);
            return None;
        }
        let mut items = self.list(&item.path, place)?;
        let own = items
            .iter()
            .position(|i| !i.is_folder && same_name(&i.name, TOPIC_FILE))
            .map(|at| items.remove(at));
        let has_file = own.is_some();
        let (mut topic, order, fine, order_file) = match own {
            Some(own) => {
                let at = join(place, &own.name);
                let (topic, order, fine) = self.read_topic(&own.path, &at, &item.name, true);
                (topic, order, fine, at)
            }
            None => {
                let topic = Topic {
                    name: item.name.trim().to_owned(),
                    ..Topic::default()
                };
                (topic, Vec::new(), true, String::new())
            }
        };
        let before = self.problems.len();
        topic.topics = self.topics(items, place, &order_file, &order, depth + 1);
        if topic.topics.is_empty() {
            // Topics may be missing because of an error in them.
            let below = self.problems[before..].iter().any(Problem::is_error);
            if !has_file {
                return None;
            }
            if fine && !below && topic.words.is_empty() && topic.groups.is_empty() {
                let message = "This topic has no words and no topics below it yet.";
                self.add(&order_file, Severity::Warning, message);
            }
        }
        Some((item.name.clone(), topic))
    }

    /// Reports topics that could not be told apart, by their names on disk or as shown.
    fn same_names(&mut self, found: &[Found]) {
        let mut disk: HashMap<String, &str> = HashMap::new();
        let mut shown: HashMap<String, &str> = HashMap::new();
        for topic in found {
            let name = &topic.topic.name;
            if name.is_empty() {
                let message = "This name consists of spaces only. Rename it.";
                self.add(&topic.place, Severity::Error, message);
                continue;
            }
            let other = disk
                .insert(folded(&topic.disk), &topic.place)
                .or(shown.insert(folded(name), &topic.place));
            if let Some(other) = other {
                let message = format!(
                    "This topic has the same name as \"{other}\". Rename one of them, or put all their words in one."
                );
                self.add(&topic.place, Severity::Error, message);
            }
        }
    }

    /// Those named in `order` first, then the others by name.
    fn sorted(&mut self, mut found: Vec<Found>, file: &str, order: &[Listed]) -> Vec<Topic> {
        found.sort_by(|a, b| compare(&a.topic.name, &b.topic.name));
        let mut places: HashMap<String, usize> = HashMap::new();
        for (place, (name, line)) in order.iter().enumerate() {
            let known = |name: &str| found.iter().any(|f| same_name(&f.disk, name));
            if known(name) {
                places.entry(folded(name)).or_insert(place);
                continue;
            }
            let message = match yaml_stem(name).filter(|stem| known(stem)) {
                Some(stem) => format!("Write \"{stem}\" here, without \".yaml\"."),
                None => format!("There is no topic \"{name}\" in this folder."),
            };
            self.problems.push(Problem {
                file: file.to_owned(),
                line: Some(*line),
                severity: Severity::Warning,
                message,
            });
        }
        // The sort keeps the order of those that are not listed.
        found.sort_by_key(|f| places.get(&folded(&f.disk)).copied().unwrap_or(usize::MAX));
        found.into_iter().map(|f| f.topic).collect()
    }
}

fn join(place: &str, name: &str) -> String {
    if place.is_empty() {
        name.to_owned()
    } else {
        format!("{place}/{name}")
    }
}

/// `name` without `ending`, in any case; `None` if it has another one or nothing else.
fn without<'a>(name: &'a str, ending: &str) -> Option<&'a str> {
    let at = name.len().checked_sub(ending.len()).filter(|at| *at > 0)?;
    let (stem, last) = name.split_at_checked(at)?;
    last.eq_ignore_ascii_case(ending).then_some(stem)
}

fn yaml_stem(name: &str) -> Option<&str> {
    without(name, ".yaml")
}

/// The name of a file that was probably meant to end in `.yaml`. Notepad likes to add
/// `.txt`.
fn almost_yaml(name: &str) -> Option<&str> {
    [".yml", ".yaml.txt", ".yml.txt"]
        .iter()
        .find_map(|ending| without(name, ending))
}
