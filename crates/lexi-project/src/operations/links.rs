//! Links follow the files that an operation renames or moves (M4_PLAN 3.4, ADR-0018).
//!
//! The operation says where files will go right before it changes anything
//! ([`Project::announce`]). If links have to follow, that is written down in the project's
//! `.lexi` folder first. So if Lexi is stopped halfway, [`Project::finish_links`] can do the
//! rest when the project is opened again.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use lexi_core::markdown::{taken_back, title_of, with_links, with_rework, with_title};
use lexi_core::{Relink, Rework, link_name};
use serde::{Deserialize, Serialize};

use super::rework::{Action, EntryChange, Work, by_path, is_as_noted};
use super::{Done, Notice, OperationError, Result, Undo, before_change, same_or_in, split};
use crate::file::{self, Expect, FileError, retry};
use crate::index::{Contents, Index, Listed, Places, Target, listed};
use crate::project::{Project, text_stem};

/// Lexi's own folder in a project, and the file in it.
const OWN: &str = ".lexi";
const JOURNAL: &str = "links.json";
/// How often a file that another program changes meanwhile is read again.
const TRIES: usize = 3;

/// The folder of the Compendium, and the name that it gets.
pub(super) type Renaming = (String, String);

/// What the project's operation tells about the files that it moves; nothing if no links
/// follow it.
#[derive(Clone, Default)]
pub(crate) struct Links(Option<Arc<Mutex<Pending>>>);

// It says nothing about the project.
impl PartialEq for Links {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Links {}

impl fmt::Debug for Links {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Links").field(&self.0.is_some()).finish()
    }
}

impl Links {
    fn pending(&self) -> Option<MutexGuard<'_, Pending>> {
        let pending = self.0.as_ref()?;
        Some(pending.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// An operation that links follow.
#[derive(Default)]
struct Pending {
    /// The files before it.
    files: Vec<Listed>,
    /// The names in links that lead to one file, and which.
    targets: Vec<(String, String)>,
    /// Those that do not.
    vague: Vec<String>,
    /// Where it said that files go, from the old to the new path, one after the other.
    steps: Vec<(String, String)>,
    /// The journal was written.
    written: bool,
    /// For undoing: what the links said before, by what they say now.
    before: HashMap<String, String>,
    kept: Vec<Kept>,
    /// What happens to links and headers besides.
    work: Option<Work>,
    /// The journal's [`left`](Journal::left).
    left: Vec<(String, String)>,
    /// The journal's [`compendium`](Journal::compendium).
    compendium: Option<Renaming>,
}

/// The text of a file from before its links followed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Kept {
    pub(super) path: String,
    /// The version it has got with its new links.
    pub(super) version: String,
    pub(super) text: String,
    /// The text of that version, where it takes more than links to bring the old one back.
    #[serde(default)]
    pub(super) after: Option<String>,
}

/// What is to be done, for after a crash.
#[derive(Default, Serialize, Deserialize)]
struct Journal {
    steps: Vec<(String, String)>,
    targets: Vec<(String, String)>,
    /// Names that led nowhere before that already, with the files that links with them are to
    /// lead to: another program has moved those, or held a file whose links should follow.
    #[serde(default)]
    left: Vec<(String, String)>,
    /// The folder of the Compendium and the name that it gets, until `lexi.yaml` has that.
    #[serde(default)]
    compendium: Option<Renaming>,
    #[serde(default)]
    work: Option<Work>,
}

/// What links say from now on.
#[derive(Default)]
struct Plan {
    /// The names in links that change, and what they change to.
    links: Vec<(String, String)>,
    /// Those that no link can say.
    impossible: HashSet<String>,
}

impl Plan {
    /// `targets` are the names in links with the file that each has to lead to in `places`.
    fn new(
        places: &Places,
        targets: &[(String, String)],
        before: &HashMap<String, String>,
    ) -> Self {
        let leads =
            |name: &str, path: &str| matches!(places.resolve(name), Target::File(to) if to == path);
        let mut plan = Self::default();
        let mut open = Vec::new();
        for (name, path) in targets.iter().filter(|(_, path)| places.has(path)) {
            match before.get(name).filter(|old| leads(old, path)) {
                Some(old) => plan.links.push((name.clone(), old.clone())),
                None if leads(name, path) => {}
                None => open.push((name, path)),
            }
        }
        // None gets a name that changes too: if Lexi is stopped in between, it could not be
        // told whether a link that has it was changed already.
        let changing: HashSet<&str> = open.iter().map(|(name, _)| &***name).collect();
        for (name, path) in open {
            let new = places.target_for(path, |new| !changing.contains(new));
            match new.or_else(|| places.target_for(path, |_| true)) {
                Some(new) => plan.links.push((name.clone(), new)),
                None => {
                    plan.impossible.insert(name.clone());
                }
            }
        }
        plan
    }

    fn is_empty(&self) -> bool {
        self.links.is_empty() && self.impossible.is_empty()
    }
}

/// The names in the links of a file. One can come several times.
pub(super) fn names(contents: &Contents) -> impl Iterator<Item = String> {
    let in_header = contents.header.metadata.links.iter().map(|l| l.target());
    let in_text = contents.links.iter().map(|l| &*l.target);
    in_header.chain(in_text).map(|target| link_name(target).0)
}

/// Where the files are after these steps, one after the other.
fn after_steps(mut files: Vec<Listed>, steps: &[(String, String)]) -> Vec<Listed> {
    for (from, to) in steps {
        if from.is_empty() {
            files.push(file_at(to.clone()));
            continue;
        }
        for file in &mut files {
            if let Some(path) = gone_with(&file.path, from, to) {
                *file = file_at(path);
            }
        }
    }
    files
}

/// Nothing here needs the title.
fn file_at(path: String) -> Listed {
    Listed {
        is_text: text_stem(split(&path).1).is_some(),
        title: None,
        path,
    }
}

/// Where a file is after something else went from `from` to `to`, if it went along.
fn gone_with(path: &str, from: &str, to: &str) -> Option<String> {
    let is_in = !from.is_empty() && same_or_in(path, from);
    is_in.then(|| format!("{to}{}", &path[from.len()..]))
}

/// Where a file is after an operation; `None` if it was deleted.
fn place_after(done: &Done, path: &str) -> Option<String> {
    let moves = done.moved.iter();
    let moves = moves.filter(|(from, _)| !from.is_empty() && same_or_in(path, from));
    // An item can go out of a folder that moves too: the nearest one counts.
    match moves.max_by_key(|(from, _)| from.len()) {
        Some((_, to)) if to.is_empty() => None,
        Some((from, to)) => gone_with(path, from, to),
        None => Some(path.to_owned()),
    }
}

/// What happens to links and headers while links follow.
#[derive(Default)]
struct Along<'a> {
    rework: Rework,
    work: Option<&'a Work>,
    /// The texts of files; for them that counts.
    kept: &'a [Kept],
    /// After a crash: only files with these versions are still as they were.
    versions: Option<HashMap<&'a str, &'a str>>,
}

impl Along<'_> {
    fn is_back(&self) -> bool {
        self.work.is_none_or(|w| w.back)
    }

    fn is_within(&self, path: &str) -> bool {
        self.work.is_some_and(|w| w.is_within(path))
    }

    /// What a file is to say that says `before`, and how many of its links could not follow.
    /// `path` is where it was, `noted` what is known about its text.
    fn text(
        &self,
        path: &str,
        before: &str,
        relink: &Relink,
        noted: Option<&Kept>,
        is_same: bool,
    ) -> (String, usize) {
        let follow = |text: String| match relink.is_empty() {
            true => (text, 0),
            false => with_links(&text, relink),
        };
        let is_same = is_same || noted.is_some_and(|k| is_as_noted(k, before));
        if let Some(text) = noted.filter(|_| is_same).and_then(|k| as_it_was(k, before)) {
            return if self.is_back() {
                (text, 0)
            } else {
                follow(text)
            };
        }
        if let Some(Kept {
            text,
            after: Some(after),
            ..
        }) = noted.filter(|_| self.is_back())
        {
            // It was written in since.
            let after = with_title(after, title_of(before).as_deref());
            let text = with_title(text, title_of(before).as_deref());
            if let (Ok(after), Ok(text)) = (after, text) {
                let (text, is_all) = taken_back(before, &text, &after);
                let (text, failed) = follow(text);
                return (text, failed + usize::from(!is_all));
            }
        }
        let known = self.versions.as_ref().map(|v| v.get(path).copied());
        let is_due = !self.is_within(path)
            && known.is_none_or(|version| {
                // Written in since, but its links have not followed yet: it was not done.
                version == Some(crate::file::Version::of(before.as_bytes()).as_str())
                    || (version.is_some()
                        && !relink.is_empty()
                        && follow(before.to_owned()).0 != before)
            });
        if self.rework.is_empty() || !is_due {
            return follow(before.to_owned());
        }
        if self.is_back() {
            let (text, failed) = follow(before.to_owned());
            let (text, more) = with_rework(&text, &self.rework);
            return (text, failed + more);
        }
        let (text, failed) = with_rework(before, &self.rework);
        let (text, more) = follow(text);
        (text, failed + more)
    }
}

/// A file whose links have followed.
struct Changed {
    path: String,
    before: String,
    after: String,
    version: String,
}

impl Project {
    /// Runs an operation of this project, and lets all links follow the files that it renames
    /// and moves. A link that only named a file by its name gets its path when another file
    /// has that name too now. `index` is that of the project; `names` are what links in open
    /// documents say besides, for example in their undo history.
    ///
    /// What the links say now is in [`Done::links`], and undoing the operation with
    /// [`Project::undo`], run through this too, takes it back.
    ///
    /// # Errors
    /// Those of the operation. Then no link has changed.
    pub fn following(
        &self,
        index: &mut Index,
        names: &[String],
        operation: impl FnOnce(&Self) -> Result<Done>,
    ) -> Result<Done> {
        self.reworking(index, names, Action::Stay, &[], operation)
    }

    /// The same for an operation with which something else happens to entries too.
    pub(super) fn reworking(
        &self,
        index: &mut Index,
        names: &[String],
        action: Action,
        changes: &[EntryChange],
        operation: impl FnOnce(&Self) -> Result<Done>,
    ) -> Result<Done> {
        index.set_compendium(self.compendium());
        index.update(listed(&self.tree()));
        let files: Vec<Listed> = index.files().cloned().collect();
        let (targets, vague) = targets(index, names);
        let work = self.work(index, &targets, action, changes)?;
        let (left, compendium) = self.left_over();
        let had_left = !left.is_empty() || compendium.is_some();
        let pending = Arc::new(Mutex::new(Pending {
            targets,
            vague,
            left,
            compendium,
            work,
            files: files.clone(),
            ..Pending::default()
        }));
        let mut project = self.clone();
        project.links = Links(Some(Arc::clone(&pending)));
        project.announce_work();
        let done = operation(&project);
        let mut pending =
            std::mem::take(&mut *pending.lock().unwrap_or_else(PoisonError::into_inner));
        if let (Ok(done), Some(work)) = (&done, &mut pending.work) {
            let moved = |path: &str| done.moved.iter().any(|(from, _)| same_or_in(path, from));
            work.retain(moved);
            if work.waits && done.moved.is_empty() {
                pending.work = None;
            }
        }
        let done = done.map(|mut done| {
            self.follow_links(index, files, &pending, &mut done);
            if done.moved.iter().any(|(from, to)| from != to) {
                index.moved(|path| place_after(&done, path));
            }
            done
        });
        if pending.written || had_left {
            let place = |path: &str| match &done {
                Ok(done) => place_after(done, path),
                Err(_) => Some(path.to_owned()),
            };
            let left = pending.left.into_iter();
            let left = left.filter_map(|(name, path)| Some((name, place(&path)?)));
            self.keep_left(left.collect(), pending.compendium);
        }
        done
    }

    fn follow_links(&self, index: &Index, files: Vec<Listed>, pending: &Pending, done: &mut Done) {
        if done.moved.iter().all(|(from, to)| from == to) && pending.work.is_none() {
            return;
        }
        let made = done.moved.iter().filter(|(from, _)| from.is_empty());
        let made = made
            .map(|(_, to)| to)
            .filter(|to| self.root().join(to).is_file());
        let made: Vec<Listed> = made.map(|to| file_at(to.clone())).collect();
        let stay = |file: Listed| Some(file_at(place_after(done, &file.path)?));
        let places = Places::new(files.into_iter().filter_map(stay).chain(made).collect());
        let targets = pending.targets.iter();
        let targets: Vec<_> = targets
            .filter_map(|(name, path)| Some((name.clone(), place_after(done, path)?)))
            .collect();
        let plan = Plan::new(&places, &targets, &pending.before);
        let work = pending.work.as_ref();
        let along = Along {
            rework: work.map(Work::rework).unwrap_or_default(),
            work,
            kept: work.map_or(&pending.kept, |w| &w.texts),
            versions: None,
        };
        let (changed, _) = self.change_links(index, &plan, &along, done);
        let written = changed.iter().map(|c| (c.path.clone(), c.version.clone()));
        done.written = written.collect();
        if let Some(work) = work {
            for path in &work.headers {
                if !done.moved.iter().any(|(from, _)| same_or_in(path, from)) {
                    done.moved.push((path.clone(), path.clone()));
                }
            }
        }
        if let Some(mut undo) = done.undo.take() {
            (undo.links, undo.texts) = back(&plan, work, changed);
            if let Some(work) = work {
                let mut back = work.reversed(done.written.clone(), std::mem::take(&mut undo.texts));
                // By where they are now, as the files are undone from there.
                for path in back.within.iter_mut().chain(&mut back.headers) {
                    *path = place_after(done, path).unwrap_or_default();
                }
                back.links
                    .iter_mut()
                    .for_each(|l| l.moved(|p| place_after(done, p)));
                undo.work = Some(back);
            }
            let leads = |name: &&String| matches!(places.resolve(name), Target::File(_));
            undo.vague = pending.vague.iter().filter(leads).cloned().collect();
            // Links that have not changed can say the same as those that have.
            let known = pending.targets.iter().map(|(name, _)| name);
            let known: HashSet<&String> = known.chain(&pending.vague).collect();
            let new = undo.links.iter().map(|(new, _)| new);
            let mixed: HashSet<&String> = new.filter(|n| known.contains(n)).collect();
            let mixed = |c: &Contents| !mixed.is_empty() && names(c).any(|n| mixed.contains(&n));
            // Their words too: a link to the entry can have shown its new name before.
            let rework = undo.work.as_ref().map(Work::rework).unwrap_or_default();
            let is_linked = |path: &str, c: &Contents| {
                work.is_some()
                    && !along.is_within(path)
                    && names(c).any(|n| rework.of(&n).is_some())
            };
            let written: HashSet<&String> = done.written.iter().map(|(path, _)| path).collect();
            let mut stay = Vec::new();
            for file in index.files() {
                let Some(contents) = index.contents(&file.path) else {
                    continue;
                };
                let is_mixed = mixed(contents);
                if (is_mixed || is_linked(&file.path, contents))
                    && let Some(path) = place_after(done, &file.path)
                    // For those that have changed, `back` has looked.
                    && !written.contains(&path)
                    && let Ok((text, version)) = file::read(&self.root().join(&path))
                    && (is_mixed || with_rework(&text, &rework).0 != text)
                {
                    stay.push(Kept {
                        path,
                        version: version.as_str().to_owned(),
                        after: work.map(|_| text.clone()),
                        text,
                    });
                }
            }
            match &mut undo.work {
                Some(work) => work.texts.extend(stay),
                None => undo.texts.extend(stay),
            }
            done.undo = Some(undo);
        }
        done.links = plan.links;
        done.work = pending.work.clone();
    }

    /// Changes the links in all files that the index knows, which are where `done` has put
    /// them. Says too whether a file could not be changed that perhaps can be later.
    fn change_links(
        &self,
        index: &Index,
        plan: &Plan,
        along: &Along,
        done: &mut Done,
    ) -> (Vec<Changed>, bool) {
        if plan.is_empty() && along.work.is_none() {
            return (Vec::new(), false);
        }
        let relink: Relink = plan.links.iter().cloned().collect();
        let (mut all, mut is_later) = (Vec::new(), false);
        for file in index.files() {
            let Some(contents) = index.contents(&file.path) else {
                continue;
            };
            let (mut changes, mut fails) = (false, false);
            for name in names(contents) {
                fails |= plan.impossible.contains(&name);
                changes |= relink.target(&name).is_some();
            }
            let noted = along.kept.iter().find(|k| k.path == file.path);
            let is_same = noted.is_some_and(|k| k.version == contents.version.as_str());
            // Those in a header that cannot be read stay as they are.
            let mut unread = contents.unread.iter();
            fails |= unread.any(|target| relink.target(target).is_some());
            if along.work.is_some() {
                changes |= noted.is_some();
                if !along.is_within(&file.path) {
                    changes |= names(contents).any(|name| along.rework.of(&name).is_some());
                    let mut unread = contents.unread.iter();
                    fails |= unread.any(|target| along.rework.removes(target));
                }
            }
            let Some(path) = place_after(done, &file.path).filter(|_| changes || fails) else {
                continue;
            };
            let text = |before: &str| along.text(&file.path, before, &relink, noted, is_same);
            match self.change_links_in(&path, text) {
                Ok((changed, failed)) => {
                    if changed.is_none() && failed == 0 && noted.is_some() {
                        done.stayed.push(path.clone());
                    }
                    all.extend(changed);
                    fails |= failed > 0;
                }
                Err(_) if self.is_changed_elsewhere(index, done, &path) => {}
                Err(e) => {
                    fails = true;
                    is_later |= changes && may_pass(&e, &self.root().join(&path));
                }
            }
            if fails {
                done.notices.push(Notice::Links(path));
            }
        }
        (all, is_later)
    }

    /// Whether this only leads to another file of the project, where the links follow.
    fn is_changed_elsewhere(&self, index: &Index, done: &Done, path: &str) -> bool {
        let disk = self.root().join(path);
        if !disk.is_symlink() {
            return false;
        }
        let (Ok(root), Ok(real)) = (self.root().canonicalize(), disk.canonicalize()) else {
            return false;
        };
        let is_real = |path: &str| root.join(path) == real;
        let mut files = index.files().filter_map(|f| place_after(done, &f.path));
        files.any(|path| is_real(&path))
    }

    /// Changes the links in one file. Returns how many could not be, too.
    fn change_links_in(
        &self,
        path: &str,
        text: impl Fn(&str) -> (String, usize),
    ) -> Result<(Option<Changed>, usize)> {
        let disk = self.root().join(path);
        if disk.is_symlink() {
            // What it leads to is not in this project, or is changed there.
            return Err(OperationError::NotInProject);
        }
        let mut tries = TRIES;
        loop {
            let (before, version) = file::read(&disk)?;
            let (after, failed) = text(&before);
            if after == before {
                return Ok((None, failed));
            }
            before_change();
            match file::write(&disk, &after, &Expect::Same(version)) {
                Ok(version) => {
                    let changed = Changed {
                        path: path.to_owned(),
                        before,
                        after,
                        version: version.as_str().to_owned(),
                    };
                    return Ok((Some(changed), failed));
                }
                Err(FileError::Changed) if tries > 1 => tries -= 1,
                Err(e) => return Err(e.into()),
            }
        }
    }

    /// Says that an operation is about to move files, from the first to the second path of
    /// each, one after the other; an empty first one stands for a new file. Nothing of it has
    /// been changed on disk yet.
    pub(super) fn announce(&self, steps: impl IntoIterator<Item = (String, String)>) {
        let Some(mut pending) = self.links.pending() else {
            return;
        };
        let known = pending.steps.len();
        pending
            .steps
            .extend(steps.into_iter().filter(|(a, b)| a != b));
        if pending.steps.len() == known {
            return;
        }
        let places = Places::new(after_steps(pending.files.clone(), &pending.steps));
        let targets = at_the_end(&pending.targets, &pending.steps, |(_, path)| path);
        let is_same = pending.compendium.is_none()
            && pending.left.is_empty()
            && pending.work.is_none()
            && Plan::new(&places, &targets, &pending.before).is_empty();
        if !pending.written && is_same {
            return;
        }
        // Without it the operation is still done, and only a crash would do harm.
        self.note(&mut pending);
    }

    fn note(&self, pending: &mut Pending) {
        let journal = Journal {
            steps: pending.steps.clone(),
            targets: pending.targets.clone(),
            left: pending.left.clone(),
            compendium: pending.compendium.clone(),
            work: pending.work.clone(),
        };
        pending.written |= self.write_journal(&journal).is_ok();
    }

    /// Writes down what is to be done besides an operation, if anything is.
    fn announce_work(&self) {
        if let Some(mut pending) = self.links.pending()
            && pending.work.is_some()
        {
            self.note(&mut pending);
        }
    }

    /// Says before [`announce`](Self::announce) that the folder of the Compendium gets another
    /// name. If Lexi is stopped before `lexi.yaml` has it, the journal does. `None` once that
    /// is done. Returns what was still to be done before.
    pub(super) fn announce_compendium(&self, name: Option<Renaming>) -> Option<Renaming> {
        let mut pending = self.links.pending()?;
        std::mem::replace(&mut pending.compendium, name)
    }

    /// Says what the links were before the operation that is being undone.
    pub(super) fn announce_undo(&self, undo: &Undo) {
        if let Some(mut pending) = self.links.pending() {
            pending.before = undo.links.iter().cloned().collect();
            pending.kept.clone_from(&undo.texts);
            // They led to one file only since another had gone, and need not go on doing so.
            let is_new = |name: &String| undo.links.iter().any(|(new, _)| new == name);
            let led = |name: &String| undo.vague.contains(name) && !is_new(name);
            pending.targets.retain(|(name, _)| !led(name));
            pending.work.clone_from(&undo.work);
        }
        self.announce_work();
    }

    fn journal(&self) -> PathBuf {
        self.root().join(OWN).join(JOURNAL)
    }

    /// What is left from before, for the next time that the project is opened: the links, and
    /// the name of the Compendium.
    fn left_over(&self) -> (Vec<(String, String)>, Option<Renaming>) {
        let journal = self
            .has_unfinished_links()
            .then(|| self.read_journal().ok());
        let journal = journal.flatten().unwrap_or_default();
        (journal.left, journal.compendium)
    }

    fn keep_left(&self, left: Vec<(String, String)>, compendium: Option<Renaming>) {
        if left.is_empty() && compendium.is_none() {
            return self.remove_journal();
        }
        let journal = Journal {
            left,
            compendium,
            ..Journal::default()
        };
        // The one from before says the same or more.
        let _ = self.write_journal(&journal);
    }

    /// One that says nothing is empty.
    fn read_journal(&self) -> std::result::Result<Journal, FileError> {
        match file::read(&self.journal()) {
            Ok((text, _)) => Ok(serde_json::from_str(&text).unwrap_or_default()),
            Err(FileError::Missing | FileError::NotText) => Ok(Journal::default()),
            Err(e) => Err(e),
        }
    }

    fn write_journal(&self, journal: &Journal) -> Result<()> {
        let text = serde_json::to_string(journal).map_err(std::io::Error::from)?;
        let folder = self.root().join(OWN);
        if !folder.is_dir() {
            before_change();
            fs::create_dir(&folder)?;
        }
        before_change();
        file::write(&self.journal(), &text, &Expect::Any)?;
        Ok(())
    }

    fn remove_journal(&self) {
        before_change();
        // One that stays only does again what was done.
        let _ = retry(|| fs::remove_file(self.journal()));
    }

    /// Whether Lexi was stopped while links followed an operation, or some could not follow
    /// after that because a file was held just then.
    #[must_use]
    pub fn has_unfinished_links(&self) -> bool {
        self.journal().is_file()
    }

    /// Does the rest if Lexi was stopped while links followed an operation: they follow what
    /// it had moved by then. What cannot be done now, but perhaps later, is kept for the next
    /// time. The Compendium can have got another name then: open the project again.
    pub fn finish_links(&self, index: &mut Index) -> Done {
        let mut done = Done::default();
        if !self.has_unfinished_links() {
            return done;
        }
        let Ok(journal) = self.read_journal() else {
            return done;
        };
        let Journal {
            steps,
            targets,
            left,
            compendium,
            mut work,
        } = journal;
        let compendium = compendium.filter(|(old, name)| !self.finish_compendium(old, name));
        let files = listed(&self.tree());
        // The last one that was done. Those before it were done too.
        let is_done = |(from, to): &&(String, String)| {
            let there = |path: &str| files.iter().any(|f| same_or_in(&f.path, path));
            there(to) && (from.is_empty() || !there(from))
        };
        let count = steps.iter().rposition(|s| is_done(&s));
        let steps = &steps[..count.map_or(0, |i| i + 1)];
        let places = Places::new(files.clone());
        let mut targets = at_the_end(&targets, steps, |(_, path)| path);
        targets.extend(still_nowhere(
            &places,
            at_the_end(&left, steps, |(_, path)| path),
        ));
        let plan = Plan::new(&places, &targets, &HashMap::new());
        if let Some(work) = &mut work {
            // Without its operation nothing is to be done.
            let is_gone = |path: &str| !files.iter().any(|f| same_or_in(&f.path, path));
            work.retain(is_gone);
            let is_done = !work.waits || !work.links.is_empty() || !steps.is_empty();
            if !is_done {
                *work = Work::default();
            }
            work.files = at_the_end(&work.files, steps, |(path, _)| path);
            work.texts = at_the_end(&work.texts, steps, |kept| &mut kept.path);
            work.within = at_the_end(&work.within, steps, |path| path);
        }
        index.update(files);
        let along = Along {
            rework: work.as_ref().map(Work::rework).unwrap_or_default(),
            kept: work.as_ref().map_or(&[], |w| &w.texts),
            versions: work.as_ref().map(|w| by_path(&w.files)),
            work: work.as_ref(),
        };
        let (_, is_later) = self.change_links(index, &plan, &along, &mut done);
        targets.retain(|(name, _)| is_later && plan.links.iter().any(|(old, _)| old == name));
        self.keep_left(targets, compendium);
        done.links = plan.links;
        done
    }

    /// Lets links follow files that another program has renamed or moved
    /// ([`Index::left_behind`]). `names` are what links in open documents say besides. If
    /// Lexi is stopped meanwhile, [`finish_links`](Self::finish_links) does the rest.
    pub fn catch_up(&self, index: &mut Index, names: &[String]) -> Done {
        index.update(listed(&self.tree()));
        let mut left: Vec<(String, String)> = index.left_behind().to_vec();
        // An open document can have written a name in another way.
        let known: HashSet<String> = left.iter().map(|(name, _)| name.clone()).collect();
        let others = names.iter().filter(|name| !known.contains(*name));
        let same = |name: &str| {
            left.iter()
                .find(|(l, _)| l.to_lowercase() == name.to_lowercase())
        };
        let more: Vec<_> = others
            .filter_map(|name| Some((name.clone(), same(name)?.1.clone())))
            .collect();
        left.extend(more);
        let places = Places::new(index.files().cloned().collect());
        let plan = Plan::new(&places, &left, &HashMap::new());
        let mut done = Done::default();
        if plan.is_empty() {
            return done;
        }
        let (before, compendium) = self.left_over();
        left.extend(before.iter().cloned());
        self.keep_left(left.clone(), compendium.clone());
        let (_, is_later) = self.change_links(index, &plan, &Along::default(), &mut done);
        self.keep_left(if is_later { left } else { before }, compendium);
        done.links = plan.links;
        done
    }
}

/// Whether what was in the way of a change may be gone the next time: another program that
/// held the file, for example.
fn may_pass(e: &OperationError, file: &Path) -> bool {
    match e {
        // Windows can say this of a file that is held too.
        OperationError::File(FileError::ReadOnly) => {
            fs::metadata(file).is_ok_and(|data| !data.permissions().readonly())
        }
        OperationError::File(e) => !matches!(e, FileError::Missing | FileError::NotText),
        _ => false,
    }
}

/// Those of the names that still lead nowhere: the user may have made another file since that
/// has one of them.
fn still_nowhere(
    places: &Places,
    mut left: Vec<(String, String)>,
) -> impl Iterator<Item = (String, String)> {
    left.retain(|(name, _)| places.resolve(name) == Target::Nothing);
    left.into_iter()
}

/// What the links of a project say, and `more`: what leads to one file, with that file, and
/// the rest. What is said most often comes first.
fn targets(index: &Index, more: &[String]) -> (Vec<(String, String)>, Vec<String>) {
    let mut counts: HashMap<String, usize> = more.iter().map(|name| (name.clone(), 0)).collect();
    let files = index.files().filter_map(|f| index.contents(&f.path));
    for contents in files {
        for name in names(contents) {
            *counts.entry(name).or_default() += 1;
        }
        for target in &contents.unread {
            counts.entry(link_name(target).0).or_default();
        }
    }
    let mut all: Vec<_> = counts.into_iter().collect();
    all.sort_by(|(a, m), (b, n)| n.cmp(m).then_with(|| a.cmp(b)));
    let (mut to_file, mut vague) = (Vec::new(), Vec::new());
    for (name, _) in all {
        match index.resolve(&name) {
            Target::File(path) => to_file.push((name, path)),
            _ => vague.push(name),
        }
    }
    (to_file, vague)
}

/// The same with the places of their files, which `path` finds, after these steps.
fn at_the_end<T: Clone>(
    all: &[T],
    steps: &[(String, String)],
    path: impl Fn(&mut T) -> &mut String,
) -> Vec<T> {
    let mut all = all.to_vec();
    for path in all.iter_mut().map(path) {
        for (from, to) in steps {
            if let Some(now) = gone_with(path, from, to) {
                *path = now;
            }
        }
    }
    all
}

/// How to take the changes back: what each link said, or for a file where that is not enough,
/// because two links that differed say the same now, its text.
fn back(
    plan: &Plan,
    work: Option<&Work>,
    changed: Vec<Changed>,
) -> (Vec<(String, String)>, Vec<Kept>) {
    let mut links: Vec<(String, String)> = Vec::new();
    for (old, new) in &plan.links {
        if !links.iter().any(|(n, _)| n == new) {
            links.push((new.clone(), old.clone()));
        }
    }
    let relink: Relink = links.iter().cloned().collect();
    let rework = work.map(|w| w.reversed(Vec::new(), Vec::new()).rework());
    let old = |after: &str| {
        let (text, _) = with_links(after, &relink);
        match &rework {
            Some(rework) => with_rework(&text, rework).0,
            None => text,
        }
    };
    let differs = changed.into_iter().filter(|c| old(&c.after) != c.before);
    let texts = differs.map(|c| Kept {
        path: c.path,
        version: c.version,
        text: c.before,
        after: work.map(|_| c.after),
    });
    let texts = texts.collect();
    (links, texts)
}

/// The text from before the links followed, with the title that the file has now.
fn as_it_was(kept: &Kept, now: &str) -> Option<String> {
    let title = title_of(now);
    if title == title_of(&kept.text) {
        return Some(kept.text.clone());
    }
    with_title(&kept.text, title.as_deref()).ok()
}
