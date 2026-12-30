//! Links that follow a file which got another name or place (ADR-0018): in a document and its
//! undo history. For the text of a file see [`with_links`](crate::markdown::with_links).

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};

use crate::block::{Block, BlockContent, BlockId, BlockKind};
use crate::markdown::{links, with_targets};
use crate::marks::{Run, normalize_runs};
use crate::metadata::Metadata;
use crate::position::Selection;
use crate::step::Step;

/// The file that a link's target names, and what comes from the `#` on. A line break is a
/// space, as everywhere in a paragraph (ADR-0010).
pub fn link_name(target: &str) -> (String, String) {
    let whole = if target.contains(['\n', '\r']) {
        let lines = target.replace("\r\n", "\n");
        let lines: Vec<&str> = lines.split(['\n', '\r']).map(str::trim).collect();
        lines.join(" ")
    } else {
        target.to_owned()
    };
    match whole.split_once('#') {
        Some((name, place)) => (name.trim().to_owned(), format!("#{place}")),
        None => (whole.trim().to_owned(), String::new()),
    }
}

/// What the links of a project say now in place of what they said, by [`link_name`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Relink(HashMap<String, String>);

impl FromIterator<(String, String)> for Relink {
    fn from_iter<T: IntoIterator<Item = (String, String)>>(names: T) -> Self {
        Self(names.into_iter().filter(|(old, new)| old != new).collect())
    }
}

impl Relink {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The new target for a link, or `None` if it stays.
    pub fn target(&self, old: &str) -> Option<String> {
        let (name, place) = link_name(old);
        Some(format!("{}{place}", self.0.get(&name)?))
    }

    /// Changes the links in a header. Returns how many.
    pub fn metadata(&self, metadata: &mut Metadata) -> usize {
        let mut count = 0;
        for link in &mut metadata.links {
            if let Some(new) = self.target(link.target()) {
                link.set_target(&new);
                count += 1;
            }
        }
        count
    }

    fn runs(&self, runs: &mut Vec<Run>) -> bool {
        let mut changed = false;
        for run in runs.iter_mut() {
            if let Some(new) = run.marks.link.as_deref().and_then(|t| self.target(t)) {
                run.marks.link = Some(new);
                changed = true;
            }
        }
        if changed {
            // Two links that touch can be one now.
            let len = runs.last().map_or(0, |r| r.end);
            if let Ok(joined) = normalize_runs(std::mem::take(runs), len) {
                *runs = joined;
            }
        }
        changed
    }

    /// Whether anything in it has changed.
    pub(crate) fn content(&self, content: &mut BlockContent) -> bool {
        if content.kind != BlockKind::Raw {
            return self.runs(&mut content.runs);
        }
        let (text, _) = with_targets(&content.text, |t| self.target(t));
        let changed = text != content.text;
        content.text = text;
        changed
    }
}

/// How long blocks that cannot be edited were, and are now: a selection can end in one.
#[derive(Default)]
pub(crate) struct Resized(HashMap<BlockId, (usize, usize)>);

impl Resized {
    pub(crate) fn block(
        &mut self,
        relink: &Relink,
        id: BlockId,
        content: &mut BlockContent,
    ) -> bool {
        let old = content.text.len();
        let changed = relink.content(content);
        self.note(id, old, content.text.len());
        changed
    }

    pub(crate) fn note(&mut self, id: BlockId, old: usize, new: usize) {
        if old != new {
            self.0.insert(id, (old, new));
        }
    }

    /// The same in a step of the undo history.
    pub(crate) fn step(&mut self, relink: &Relink, step: &mut Step) {
        match step {
            Step::InsertText { runs, .. } | Step::SetRuns { runs, .. } => {
                relink.runs(runs);
            }
            Step::InsertBlock { id, content, .. } => {
                self.block(relink, *id, content);
            }
            Step::SetMetadata { metadata } => {
                relink.metadata(metadata);
            }
            _ => {}
        }
    }

    pub(crate) fn selection(&self, selection: &mut Selection) {
        for position in [&mut selection.anchor, &mut selection.head] {
            if let Some((old, new)) = self.0.get(&position.block) {
                position.offset = if position.offset >= *old { *new } else { 0 };
            }
        }
    }
}

fn without_links(runs: &[Run], len: usize) -> Option<Vec<Run>> {
    let bare = runs.iter().cloned().map(|mut run| {
        run.marks.link = None;
        run
    });
    normalize_runs(bare.collect(), len).ok()
}

/// Which runs each link has: one can go on with other formatting.
pub(crate) fn linked(runs: &[Run]) -> Vec<Vec<usize>> {
    let mut all: Vec<Vec<usize>> = Vec::new();
    for (i, run) in runs
        .iter()
        .enumerate()
        .filter(|(_, r)| r.marks.link.is_some())
    {
        let before = i.checked_sub(1).map(|b| &runs[b]);
        let goes_on = before.is_some_and(|b| b.end == run.start && b.marks.link == run.marks.link);
        match all.last_mut().filter(|_| goes_on) {
            Some(link) => link.push(i),
            None => all.push(vec![i]),
        }
    }
    all
}

/// A block with its links leading where those of `other` lead, which is the same block, or was
/// before something was written in one of them. `None` if they are not as many.
pub(crate) fn with_links_of(content: &BlockContent, other: &BlockContent) -> Option<BlockContent> {
    let mut new = content.clone();
    if content.kind == BlockKind::Raw || other.kind == BlockKind::Raw {
        if content.kind == other.kind && content.text == other.text {
            return Some(new);
        }
        let (mine, theirs) = (links(&content.text), links(&other.text));
        if content.kind != other.kind || mine.len() != theirs.len() {
            return None;
        }
        let theirs = RefCell::new(theirs.into_iter());
        let change = |_: &str| Some(theirs.borrow_mut().next()?.target);
        let (text, failed) = with_targets(&content.text, change);
        new.text = text;
        return (failed == 0).then_some(new);
    }
    let len = content.text.len();
    if content.text == other.text
        && without_links(&content.runs, len) == without_links(&other.runs, len)
    {
        new.runs.clone_from(&other.runs);
        return Some(new);
    }
    let (mine, theirs) = (linked(&content.runs), linked(&other.runs));
    if mine.len() != theirs.len() {
        return None;
    }
    for (mine, theirs) in mine.iter().zip(&theirs) {
        for i in mine {
            new.runs[*i]
                .marks
                .link
                .clone_from(&other.runs[theirs[0]].marks.link);
        }
    }
    new.runs = normalize_runs(new.runs, len).ok()?;
    Some(new)
}

/// Adds the names in the links of a block.
pub(crate) fn names_in(content: &BlockContent, names: &mut BTreeSet<String>) {
    names_of_runs(&content.runs, names);
    if content.kind == BlockKind::Raw {
        names.extend(links(&content.text).iter().map(|l| link_name(&l.target).0));
    }
}

/// The files that the links in the text of a document name, each once, in their order.
pub(crate) fn links_in(blocks: &[Block]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut names = Vec::new();
    let mut add = |target: &str| {
        let (name, _) = link_name(target);
        // One without a name is a place in the same file.
        if !name.is_empty() && seen.insert(name.clone()) {
            names.push(name);
        }
    };
    for block in blocks {
        if block.kind() == BlockKind::Raw {
            links(block.text()).iter().for_each(|l| add(&l.target));
        }
        let runs = block.content().runs.iter();
        runs.filter_map(|r| r.marks.link.as_deref())
            .for_each(&mut add);
    }
    names
}

fn names_of_runs(runs: &[Run], names: &mut BTreeSet<String>) {
    let links = runs.iter().filter_map(|r| r.marks.link.as_deref());
    names.extend(links.map(|target| link_name(target).0));
}

pub(crate) fn names_of_metadata(metadata: &Metadata, names: &mut BTreeSet<String>) {
    names.extend(metadata.links.iter().map(|l| link_name(l.target()).0));
}

pub(crate) fn names_in_step(step: &Step, names: &mut BTreeSet<String>) {
    match step {
        Step::InsertText { runs, .. } | Step::SetRuns { runs, .. } => names_of_runs(runs, names),
        Step::InsertBlock { content, .. } => names_in(content, names),
        Step::SetMetadata { metadata } => names_of_metadata(metadata, names),
        _ => {}
    }
}
