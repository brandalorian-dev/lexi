//! Links that follow a file which got another name or place (ADR-0018): in a document and its
//! undo history. For the text of a file see [`with_links`](crate::markdown::with_links).

use std::collections::{BTreeSet, HashMap};

use crate::block::{BlockContent, BlockId, BlockKind};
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
        if content.text.len() != old {
            self.0.insert(id, (old, content.text.len()));
        }
        changed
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

/// Adds the names in the links of a block.
pub(crate) fn names_in(content: &BlockContent, names: &mut BTreeSet<String>) {
    names_of_runs(&content.runs, names);
    if content.kind == BlockKind::Raw {
        names.extend(links(&content.text).iter().map(|l| link_name(&l.target).0));
    }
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
