//! What becomes of the links to an entry that gets another name or goes (M4_PLAN 3.4): the
//! words that they show change, or they become plain text. In a document that is no edit: its
//! undo history goes along, so that no undo brings an old name back. For the text of a file
//! see [`with_rework`](crate::markdown::with_rework).

use std::collections::HashMap;

use crate::block::{Block, BlockContent, BlockId, BlockKind};
use crate::document::Document;
use crate::error::ModelError;
use crate::markdown::raw_with_rework;
use crate::marks::{Run, normalize_runs};
use crate::metadata::{Field, Metadata, Name};
use crate::position::{Position, Selection};
use crate::relink::{link_name, linked};
use crate::step::{Step, runs_in};
use crate::transaction::Transaction;

/// What happens to the links to one entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkWords {
    /// They go; their words stay as plain text.
    Remove,
    /// They show other words, by those they show now. Others stay.
    Say(HashMap<String, String>),
}

/// What happens to the links to some entries, and to what one of them says about itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rework {
    /// By what the links name (see [`link_name`]).
    names: HashMap<String, usize>,
    words: Vec<LinkWords>,
    /// The header of the document as it was and as it is, if it is that of the entry.
    header: Option<Box<(Metadata, Metadata)>>,
}

/// A piece of a text that has another length now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cut {
    start: usize,
    old: usize,
    new: usize,
}

/// Words as they are compared: a line break in them is a space.
pub(crate) fn plain_words(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Rework {
    /// Adds what happens to the links that name one of `targets`.
    pub fn add(&mut self, targets: impl IntoIterator<Item = String>, words: LinkWords) {
        let at = self.words.len();
        self.words.push(words);
        self.names.extend(targets.into_iter().map(|t| (t, at)));
    }

    /// The names or fields of the document's own header have changed on disk.
    pub fn set_header(&mut self, before: Metadata, after: Metadata) {
        self.header = Some(Box::new((before, after)));
    }

    pub(crate) fn has_header(&self) -> bool {
        self.header.is_some()
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty() && self.header.is_none()
    }

    /// What happens to a link with this target.
    pub fn of(&self, target: &str) -> Option<&LinkWords> {
        Some(&self.words[*self.names.get(&link_name(target).0)?])
    }

    /// What a link with this target shows instead of these words; `None` if they stay.
    pub(crate) fn says(&self, target: &str, words: &str) -> Option<&str> {
        let LinkWords::Say(all) = self.of(target)? else {
            return None;
        };
        let words = plain_words(words);
        let new = all.get(&words)?;
        (*new != words && !new.trim().is_empty()).then_some(new)
    }

    pub fn removes(&self, target: &str) -> bool {
        matches!(self.of(target), Some(LinkWords::Remove))
    }

    /// The metadata afterwards, or `None` if it stays.
    pub fn metadata(&self, old: &Metadata) -> Option<Metadata> {
        let mut new = old.clone();
        new.links.retain(|l| !self.removes(l.target()));
        if let Some(header) = &self.header {
            follow_header(&mut new, &header.0, &header.1);
        }
        (new != *old).then_some(new)
    }

    /// A block afterwards, or `None` if it stays.
    pub fn content(&self, old: &BlockContent) -> Option<BlockContent> {
        Some(self.with_cuts(old)?.0)
    }

    pub(crate) fn with_cuts(&self, old: &BlockContent) -> Option<(BlockContent, Vec<Cut>)> {
        if self.names.is_empty() {
            return None;
        }
        if old.kind == BlockKind::Raw {
            let (text, _) = raw_with_rework(&old.text, self);
            if text == old.text {
                return None;
            }
            let cut = Cut {
                start: 0,
                old: old.text.len(),
                new: text.len(),
            };
            let mut new = old.clone();
            new.text = text;
            new.validate().ok()?;
            return Some((new, vec![cut]));
        }
        let (mut text, mut runs): (String, Vec<Run>) = (String::new(), Vec::new());
        let (mut cuts, mut done, mut changed) = (Vec::new(), 0, false);
        let copy = |text: &mut String, runs: &mut Vec<Run>, from: usize, to: usize| {
            let at = text.len();
            text.push_str(&old.text[from..to]);
            let part = runs_in(&old.runs, from, to).into_iter();
            runs.extend(part.map(|r| Run::new(r.start + at, r.end + at, r.marks)));
        };
        for link in linked(&old.runs) {
            let first = &old.runs[link[0]];
            let range = first.start..old.runs[link[link.len() - 1]].end;
            let target = first.marks.link.as_deref().unwrap_or_default();
            if self.removes(target) {
                copy(&mut text, &mut runs, done, range.end);
                let at = text.len() - range.len();
                for run in runs.iter_mut().filter(|r| r.start >= at) {
                    run.marks.link = None;
                }
            } else if let Some(new) = self.says(target, &old.text[range.clone()]) {
                copy(&mut text, &mut runs, done, range.start);
                let at = text.len();
                text.push_str(new);
                runs.push(Run::new(at, text.len(), first.marks.clone()));
                cuts.push(Cut {
                    start: range.start,
                    old: range.len(),
                    new: new.len(),
                });
            } else {
                continue;
            }
            changed = true;
            done = range.end;
        }
        if !changed {
            return None;
        }
        copy(&mut text, &mut runs, done, old.text.len());
        let mut new = old.clone();
        new.runs = normalize_runs(runs, text.len()).ok()?;
        new.text = text;
        new.validate().ok()?;
        (new != *old).then_some((new, cuts))
    }
}

/// Lets a header go along with a change of the names and fields of an entry from `before` to
/// `after`. It can be an older one, which had others.
pub fn follow_header(header: &mut Metadata, before: &Metadata, after: &Metadata) {
    if header.names == before.names {
        header.names.clone_from(&after.names);
    } else {
        let is = |a: &Name, b: &Name| a.name == b.name && a.kind == b.kind;
        for name in &mut header.names {
            let Some(old) = before.names.iter().find(|n| is(n, name)) else {
                continue;
            };
            if name.name.is_none() || after.names.iter().any(|n| is(n, old)) {
                continue;
            }
            let same = |n: &&Name| n.kind == old.kind && n.times == old.times && n.name.is_some();
            if let Some(new) = after.names.iter().find(same) {
                name.name.clone_from(&new.name);
            }
        }
    }
    for old in &before.fields {
        let Some(new) = after.fields.iter().find(|f| f.name == old.name) else {
            continue;
        };
        if new != old {
            let mut fields = header.fields.iter_mut();
            if let Some(field) = fields.find(|f| f.name == old.name) {
                follow_field(field, old, new);
            }
        }
    }
}

fn follow_field(field: &mut Field, old: &Field, new: &Field) {
    if field == old {
        field.clone_from(new);
    } else if old.groups.len() == new.groups.len() {
        for group in &mut field.groups {
            if let Some(i) = old.groups.iter().position(|g| g == group) {
                group.clone_from(&new.groups[i]);
            }
        }
    }
}

/// Where an offset is after these cuts.
fn moved(offset: usize, cuts: &[Cut]) -> usize {
    let (mut added, mut gone) = (0, 0);
    for cut in cuts {
        if offset <= cut.start {
            break;
        }
        if offset < cut.start + cut.old {
            return cut.start + added - gone + cut.new;
        }
        added += cut.new;
        gone += cut.old;
    }
    offset + added - gone
}

/// The cuts that take these back.
fn reversed(cuts: &[Cut]) -> Vec<Cut> {
    let new = cuts.iter().map(|cut| Cut {
        start: moved(cut.start, cuts),
        old: cut.new,
        new: cut.old,
    });
    new.collect()
}

/// What another block content each content had before.
#[derive(Clone, Debug, Default)]
pub(crate) struct Pairs {
    blocks: HashMap<BlockId, Vec<(BlockContent, BlockContent, Vec<Cut>)>>,
    metadata: Vec<(Metadata, Metadata)>,
}

impl Pairs {
    /// Where a place in a changed block was in what it had been, `old`.
    pub(crate) fn offset_before(&self, id: BlockId, old: &BlockContent, offset: usize) -> usize {
        let all = self.blocks.get(&id).into_iter().flatten();
        let cuts = all.into_iter().find(|(_, o, _)| o == old).map(|p| &p.2);
        cuts.map_or(offset, |cuts| moved(offset, cuts))
    }

    fn note(&mut self, id: BlockId, old: &BlockContent, new: &BlockContent, cuts: &[Cut]) {
        let all = self.blocks.entry(id).or_default();
        if !all.iter().any(|(n, o, _)| n == new && o == old) {
            all.push((new.clone(), old.clone(), reversed(cuts)));
        }
    }
}

/// How a document is changed throughout its history: as `rework` says, or, where that is known
/// from before, back to what it was.
pub(crate) struct Change<'a> {
    pub(crate) rework: &'a Rework,
    pub(crate) back: Option<&'a Pairs>,
}

impl Change<'_> {
    fn content(&self, id: BlockId, old: &BlockContent) -> Option<(BlockContent, Vec<Cut>)> {
        let known = self.back.and_then(|p| p.blocks.get(&id));
        // The first one is that of the document as it was.
        let known = known.and_then(|all| all.iter().find(|(new, _, _)| new == old));
        match known {
            Some((_, before, cuts)) => Some((before.clone(), cuts.clone())),
            None => self.rework.with_cuts(old),
        }
    }

    fn metadata(&self, old: &Metadata) -> Option<Metadata> {
        let known = self.back.map(|p| &p.metadata).into_iter().flatten();
        match known.into_iter().find(|(new, _)| new == old) {
            Some((_, before)) => Some(before.clone()),
            None => self.rework.metadata(old),
        }
    }
}

/// Goes through the history of a document together with that of the changed one, and makes the
/// steps of the second from those of the first. In each state every block is what the change
/// makes of it, so the steps between them lead from one to the next.
pub(crate) struct Rebase<'a> {
    change: &'a Change<'a>,
    old: Document,
    new: Document,
    pub(crate) pairs: Pairs,
}

impl<'a> Rebase<'a> {
    pub(crate) fn new(doc: &Document, change: &'a Change<'a>) -> Self {
        let mut rebase = Self {
            change,
            old: doc.clone(),
            new: doc.clone(),
            pairs: Pairs::default(),
        };
        for i in 0..rebase.new.blocks.len() {
            let id = rebase.new.blocks[i].id;
            if let Some(content) = rebase.wanted(id) {
                rebase.new.blocks[i].content = content;
            }
        }
        if let Some(metadata) = rebase.wanted_metadata(&doc.metadata) {
            rebase.new.metadata = metadata;
        }
        rebase
    }

    pub(crate) fn document(&self) -> &Document {
        &self.new
    }

    /// Goes on from another place in the history: the one with these documents.
    pub(crate) fn go_to(&mut self, (old, new): (Document, Document)) {
        (self.old, self.new) = (old, new);
    }

    pub(crate) fn place(&self) -> (Document, Document) {
        (self.old.clone(), self.new.clone())
    }

    /// What a block of the old document is in the new one, if that is something else.
    fn wanted(&mut self, id: BlockId) -> Option<BlockContent> {
        let old = self.old.block(id)?.content();
        let (new, cuts) = self.change.content(id, old)?;
        self.pairs.note(id, old, &new, &cuts);
        Some(new)
    }

    fn wanted_metadata(&mut self, old: &Metadata) -> Option<Metadata> {
        let new = self.change.metadata(old)?;
        let pair = (new.clone(), old.clone());
        if !self.pairs.metadata.contains(&pair) {
            self.pairs.metadata.push(pair);
        }
        Some(new)
    }

    fn position(&self, at: Position) -> Position {
        let content = self.old.block(at.block).map(Block::content);
        match content.and_then(|c| self.change.content(at.block, c)) {
            Some((_, cuts)) => Position::new(at.block, moved(at.offset, &cuts)),
            None => at,
        }
    }

    pub(crate) fn selection(&self, selection: Selection) -> Selection {
        Selection::new(
            self.position(selection.anchor),
            self.position(selection.head),
        )
    }

    /// Applies a transaction of the old history, and returns that of the new one and the one
    /// that undoes it.
    pub(crate) fn follow(
        &mut self,
        tx: &Transaction,
    ) -> Result<(Transaction, Transaction), ModelError> {
        let before = self.selection(tx.selection_before);
        let (mut steps, mut inverse) = (Vec::new(), Vec::new());
        for step in &tx.steps {
            self.step(step, &mut |new, step| {
                inverse.push(new.apply_step(&step)?.0);
                steps.push(step);
                Ok(())
            })?;
        }
        let after = self.selection(tx.selection_after);
        inverse.reverse();
        let forward = Transaction {
            steps,
            selection_before: before,
            selection_after: after,
        };
        let inverse = Transaction {
            steps: inverse,
            selection_before: after,
            selection_after: before,
        };
        Ok((forward, inverse))
    }

    fn step(
        &mut self,
        step: &Step,
        apply: &mut dyn FnMut(&mut Document, Step) -> Result<(), ModelError>,
    ) -> Result<(), ModelError> {
        // Where it is in the new document, before the old one changes.
        let split = match step {
            Step::SplitBlock { at, .. } => Some(self.position(*at)),
            _ => None,
        };
        let block = match step {
            Step::InsertText { at, .. } | Step::SplitBlock { at, .. } => Some(at.block),
            Step::DeleteText { block, .. }
            | Step::SetRuns { block, .. }
            | Step::JoinBlocks { block }
            | Step::SetKind { block, .. }
            | Step::SetFormat { block, .. }
            | Step::RemoveBlock { block } => Some(*block),
            _ => None,
        };
        let is_same = block.is_none_or(|id| {
            let text = |doc: &Document| doc.block(id).map(|b| b.content().clone());
            text(&self.old) == text(&self.new)
        });
        self.old.apply_step(step)?;
        match step {
            Step::InsertBlock { index, id, content } => {
                let content = self.wanted(*id).unwrap_or_else(|| content.clone());
                let (index, id) = (*index, *id);
                apply(&mut self.new, Step::InsertBlock { index, id, content })
            }
            Step::SetMetadata { metadata } => {
                let metadata = self.wanted_metadata(metadata);
                let metadata = metadata.unwrap_or_else(|| self.old.metadata.clone());
                apply(&mut self.new, Step::SetMetadata { metadata })
            }
            Step::InsertText { .. } | Step::DeleteText { .. } | Step::SetRuns { .. } => {
                let Some(id) = block else { return Ok(()) };
                if is_same && self.wanted(id).is_none() {
                    return apply(&mut self.new, step.clone());
                }
                self.settle(id, apply)
            }
            Step::SplitBlock {
                at,
                new_id,
                kind,
                format,
            } => {
                let split = Step::SplitBlock {
                    at: split.unwrap_or(*at),
                    new_id: *new_id,
                    kind: *kind,
                    format: format.clone(),
                };
                apply(&mut self.new, split)?;
                self.settle(at.block, apply)?;
                self.settle(*new_id, apply)
            }
            Step::JoinBlocks { block } => {
                apply(&mut self.new, step.clone())?;
                self.settle(*block, apply)
            }
            Step::SetKind { .. }
            | Step::SetFormat { .. }
            | Step::RemoveBlock { .. }
            | Step::SetStyle { .. } => apply(&mut self.new, step.clone()),
        }
    }

    /// Makes a text block of the new document what it is to be.
    fn settle(
        &mut self,
        id: BlockId,
        apply: &mut dyn FnMut(&mut Document, Step) -> Result<(), ModelError>,
    ) -> Result<(), ModelError> {
        let missing = ModelError::UnknownBlock(id);
        let wanted = match self.wanted(id) {
            Some(content) => content,
            None => self.old.block(id).ok_or(missing.clone())?.content().clone(),
        };
        let now = |doc: &Document| Some(doc.block(id)?.content().clone());
        let there = now(&self.new).ok_or(missing.clone())?;
        if there.text != wanted.text {
            let (a, b) = (&*there.text, &*wanted.text);
            let same = a.char_indices().zip(b.chars());
            let start = same.take_while(|((_, x), y)| x == y);
            let start = start.map(|((_, x), _)| x.len_utf8()).sum::<usize>();
            let same = a[start..].chars().rev().zip(b[start..].chars().rev());
            let end = same.take_while(|(x, y)| x == y);
            let end = end.map(|(x, _)| x.len_utf8()).sum::<usize>();
            if a.len() > start + end {
                let end = a.len() - end;
                let block = id;
                apply(&mut self.new, Step::DeleteText { block, start, end })?;
            }
            if b.len() > start + end {
                let range = start..b.len() - end;
                let insert = Step::InsertText {
                    at: Position::new(id, start),
                    text: b[range.clone()].to_owned(),
                    runs: runs_in(&wanted.runs, range.start, range.end),
                };
                apply(&mut self.new, insert)?;
            }
        }
        let there = now(&self.new).ok_or(missing)?;
        if there.runs != wanted.runs {
            let runs = Step::SetRuns {
                block: id,
                start: 0,
                end: wanted.text.len(),
                runs: wanted.runs,
            };
            apply(&mut self.new, runs)?;
        }
        Ok(())
    }
}
