//! Editing commands and the undo history (M1_PLAN section 3.2).
//!
//! An [`Editor`] holds an open document, its selection and its history. Every
//! command turns into one transaction, so it applies completely or not at all, and
//! undo restores both the text and the selection.
//!
//! Undo groups: consecutive typing, or consecutive deleting, joins one undo group
//! while the pauses between edits stay under [`GROUP_PAUSE_MS`]. Moving the caret,
//! any other kind of edit, or a longer pause starts a new group. Typing over a
//! selection starts a group that the typing after it joins, so one undo brings the
//! replaced text back. The engine has no
//! clock, so every command takes the time from the caller, in milliseconds.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::ops::Range;

use crate::block::{Align, Block, BlockContent, BlockId, BlockKind};
use crate::document::{Document, empty_paragraph};
use crate::error::ModelError;
use crate::find::Match;
use crate::format::Format;
use crate::marks::{Marks, Run};
use crate::metadata::Metadata;
use crate::position::{Position, Selection};
use crate::relink::{self, Relink, Resized};
use crate::rework::{Change, Pairs, Rebase, Rework};
use crate::step::{Step, StepMap, check_range, runs_in};
use crate::style::Style;
use crate::transaction::Transaction;
use crate::typing;

/// The longest pause, in milliseconds, between two keystrokes of one undo group
/// (Claude's choice).
pub const GROUP_PAUSE_MS: f64 = 1000.0;

/// How many undo groups are kept (Claude's choice).
pub const HISTORY_LIMIT: usize = 1000;

/// A formatting mark that can be switched on and off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MarkKind {
    Bold,
    Italic,
    Underline,
    Strikethrough,
}

impl MarkKind {
    const ALL: [Self; 4] = [
        Self::Bold,
        Self::Italic,
        Self::Underline,
        Self::Strikethrough,
    ];

    fn get(self, marks: &Marks) -> bool {
        match self {
            Self::Bold => marks.bold,
            Self::Italic => marks.italic,
            Self::Underline => marks.underline,
            Self::Strikethrough => marks.strikethrough,
        }
    }

    fn set(self, marks: &mut Marks, on: bool) {
        match self {
            Self::Bold => marks.bold = on,
            Self::Italic => marks.italic = on,
            Self::Underline => marks.underline = on,
            Self::Strikethrough => marks.strikethrough = on,
        }
    }
}

/// Which blocks changed since the last call to [`Editor::take_changes`], so the
/// editor view can redraw only those.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    /// Blocks whose content changed, or that were added. All are in the document.
    pub updated: Vec<BlockId>,
    /// Blocks that are no longer in the document.
    pub removed: Vec<BlockId>,
    /// True when blocks were added, removed or reordered.
    pub structure: bool,
    /// True when the style of the file changed.
    pub style: bool,
    /// True when what the file says about itself changed.
    pub metadata: bool,
}

/// How much of the selected text has a mark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Coverage {
    #[default]
    None,
    Some,
    All,
}

/// What the toolbar shows about the selection.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SelectionState {
    /// At a caret, the marks of the text typed next: all or none. Over a selection,
    /// [`Editor::toggle_mark`] removes a mark that is [`Coverage::All`] and adds it
    /// otherwise.
    pub bold: Coverage,
    pub italic: Coverage,
    pub underline: Coverage,
    pub strikethrough: Coverage,
    /// The kinds of the text blocks the selection touches, each once, in document
    /// order. These are the blocks [`Editor::set_block_kind`] changes; empty when
    /// the selection holds only scene breaks and raw blocks.
    pub kinds: Vec<BlockKind>,
    /// The alignments of the same blocks, each once, in document order.
    pub aligns: Vec<Align>,
    /// The settings of those that can have their own ([`Editor::change_settings`]), each
    /// once, in document order.
    pub settings: Vec<ParagraphState>,
}

/// The settings of a paragraph or block quote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParagraphState {
    /// Without the alignment.
    pub format: Format,
    /// Without an indent of its own the first line has none, whatever the file's is.
    pub starts_flush: bool,
}

/// A link in the text of a block, over all the formatting in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkAt {
    pub block: BlockId,
    pub start: usize,
    pub end: usize,
    /// Only where it leads.
    pub to: Marks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EditKind {
    Typing,
    Deleting,
    Other,
}

/// One entry of the undo history: the transactions of a group, in order.
#[derive(Clone, Debug)]
struct Group {
    forward: Vec<Transaction>,
    inverse: Vec<Transaction>,
    kind: EditKind,
    last_time: f64,
    /// Whether the next edit of the same kind may still join this group.
    open: bool,
    /// The group deleted a selection for text that is still to come (an input
    /// method is composing it): that text joins however long it takes.
    awaits_text: bool,
    /// Only on the last group, if it added an empty paragraph to write in that is not
    /// used yet: what could be redone before it. The next edit forgets these.
    kept_redo: Vec<Group>,
    /// The placeholder (see [`Editor`]) that the group made.
    placeholder: Option<BlockId>,
    /// The placeholders that the group started to use.
    used: Vec<BlockId>,
}

impl Group {
    fn each_step(&self, see: &mut dyn FnMut(&Step)) {
        for tx in self.forward.iter().chain(&self.inverse) {
            tx.steps.iter().for_each(&mut *see);
        }
        for group in &self.kept_redo {
            group.each_step(see);
        }
    }

    fn each_mut(&mut self, change: &mut dyn FnMut(&mut Transaction)) {
        for tx in self.forward.iter_mut().chain(&mut self.inverse) {
            change(tx);
        }
        for group in &mut self.kept_redo {
            group.each_mut(change);
        }
    }
}

/// Follows groups that can be redone, from the place in the history where that starts.
fn redone(groups: &mut [Group], rebase: &mut Rebase) -> Result<(), ModelError> {
    for group in groups.iter_mut().rev() {
        for (forward, inverse) in group.forward.iter_mut().zip(&mut group.inverse) {
            (*forward, *inverse) = rebase.follow(forward)?;
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Default)]
struct Tracker {
    updated: BTreeSet<BlockId>,
    removed: BTreeSet<BlockId>,
    structure: bool,
    style: bool,
    metadata: bool,
}

impl Tracker {
    fn note(&mut self, step: &Step, map: &StepMap) {
        match (step, map) {
            (
                _,
                StepMap::Split {
                    block, new_block, ..
                },
            ) => {
                self.update(*block);
                self.add(*new_block);
            }
            (_, StepMap::Join { first, second, .. }) => {
                self.update(*first);
                self.remove(*second);
            }
            (_, StepMap::Remove { block, .. }) => self.remove(*block),
            (Step::InsertBlock { id, .. }, _) => self.add(*id),
            (Step::InsertText { at, .. }, _) => self.update(at.block),
            (Step::SetStyle { .. }, _) => self.style = true,
            (Step::SetMetadata { .. }, _) => self.metadata = true,
            (
                Step::DeleteText { block, .. }
                | Step::SetRuns { block, .. }
                | Step::SetKind { block, .. }
                | Step::SetFormat { block, .. },
                _,
            ) => self.update(*block),
            _ => {}
        }
    }

    fn update(&mut self, id: BlockId) {
        self.updated.insert(id);
    }

    fn add(&mut self, id: BlockId) {
        self.removed.remove(&id);
        self.updated.insert(id);
        self.structure = true;
    }

    fn remove(&mut self, id: BlockId) {
        self.updated.remove(&id);
        self.removed.insert(id);
        self.structure = true;
    }
}

/// An open document with its selection and undo history.
#[derive(Clone, Debug)]
pub struct Editor {
    doc: Document,
    selection: Selection,
    /// Marks chosen at a collapsed caret (for example Ctrl+B before typing), used
    /// by the next typed text instead of the marks of the text before the caret.
    stored_marks: Option<Marks>,
    undo: Vec<Group>,
    redo: Vec<Group>,
    changes: Tracker,
    /// Empty paragraphs that the editor added by itself to have a place to write in, and
    /// that no edit has used yet. They are not saved.
    placeholders: BTreeSet<BlockId>,
    /// Goes up with each edit, undo and redo.
    edits: u64,
    /// How to take the last [`rework`](Self::rework) back.
    before: Option<Box<Reworked>>,
}

/// The document and its history from before a rework.
#[derive(Clone, Debug)]
struct Reworked {
    doc: Document,
    undo: Vec<Group>,
    redo: Vec<Group>,
    placeholders: BTreeSet<BlockId>,
    /// [`Editor::edits`] then: it can only be put back if nothing was edited since.
    edits: u64,
    /// What each changed block was in any state.
    pairs: Pairs,
}

impl Editor {
    /// An editor for `doc`, with the caret at its start and an empty history.
    pub fn new(doc: Document) -> Self {
        let selection = Selection::caret(doc.start());
        Self {
            doc,
            selection,
            stored_marks: None,
            undo: Vec::new(),
            redo: Vec::new(),
            changes: Tracker::default(),
            placeholders: BTreeSet::new(),
            edits: 0,
            before: None,
        }
    }

    pub fn document(&self) -> &Document {
        &self.doc
    }

    /// The document without the empty paragraphs that the user did not ask for: those that
    /// were added before a scene break or raw block that starts the document, or after one,
    /// only to have a place to write in, as long as they are unused.
    pub fn document_to_save(&self) -> Cow<'_, Document> {
        let unused = |id: &&BlockId| self.doc.block(**id).is_some_and(|b| b.text().is_empty());
        let mut doc = Cow::Borrowed(&self.doc);
        for id in self.placeholders.iter().filter(unused) {
            // Refused only for the last block there is, which can stay.
            let _ = doc.to_mut().apply_step(&Step::RemoveBlock { block: *id });
        }
        doc
    }

    pub fn into_document(self) -> Document {
        self.doc
    }

    pub fn selection(&self) -> Selection {
        self.selection
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty() || self.unused_paragraph().is_some()
    }

    /// The marks that text typed now would get. Over a selection they are those of
    /// the first character it replaces, as in Word; at a caret, those of the text
    /// before it. A link does not carry over, unless it goes on at both sides.
    pub fn typing_marks(&self) -> Marks {
        if let Some(marks) = &self.stored_marks {
            return marks.clone();
        }
        let replaced = text_segments(&self.doc, self.selection)
            .ok()
            .and_then(|segments| segments.first().copied());
        if let Some((id, start, _)) = replaced {
            let marks = self.doc.block(id).map(|b| b.marks_at(start));
            let around = match self.doc.selection_range(self.selection) {
                Ok((from, to)) => link_around(&self.doc, from, to),
                Err(_) => Marks::none(),
            };
            return marks.unwrap_or_default().with_link_of(&around);
        }
        // No text is replaced. The new text goes to the selection's start; if there is
        // none before it there (an empty or atomic block), it joins the end block.
        let at = match self.doc.selection_range(self.selection) {
            Ok((from, to))
                if self
                    .doc
                    .block(from.block)
                    .is_none_or(|b| b.end_offset() == 0) =>
            {
                to
            }
            Ok((from, _)) => from,
            Err(_) => self.selection.head,
        };
        inherited_marks(&self.doc, at)
    }

    /// The marks, block kinds and alignments at the selection.
    pub fn selection_state(&self) -> SelectionState {
        let mut state = SelectionState::default();
        for block in text_blocks_in(&self.doc, self.selection).unwrap_or_default() {
            if !state.kinds.contains(&block.kind()) {
                state.kinds.push(block.kind());
            }
            if !state.aligns.contains(&block.align()) {
                state.aligns.push(block.align());
            }
            if block.kind().allows_settings() {
                let paragraph = ParagraphState {
                    format: block.format().clone().with_align(Align::Left),
                    starts_flush: starts_flush(&self.doc, block),
                };
                if !state.settings.contains(&paragraph) {
                    state.settings.push(paragraph);
                }
            }
        }

        let coverage: [Coverage; 4] = if self.selection.is_collapsed() {
            let marks = self.typing_marks();
            MarkKind::ALL.map(|mark| {
                if mark.get(&marks) {
                    Coverage::All
                } else {
                    Coverage::None
                }
            })
        } else {
            let segments = text_segments(&self.doc, self.selection).unwrap_or_default();
            let mut total = 0;
            let mut marked = [0; 4];
            for (id, start, end) in segments {
                total += end - start;
                let runs = self.doc.block(id).map_or(&[][..], |b| b.runs());
                for run in runs.iter().filter(|r| r.start < end && r.end > start) {
                    let len = run.end.min(end) - run.start.max(start);
                    for (sum, mark) in marked.iter_mut().zip(MarkKind::ALL) {
                        *sum += if mark.get(&run.marks) { len } else { 0 };
                    }
                }
            }
            marked.map(|len| match len {
                0 => Coverage::None,
                len if len == total => Coverage::All,
                _ => Coverage::Some,
            })
        };
        [
            state.bold,
            state.italic,
            state.underline,
            state.strikethrough,
        ] = coverage;
        state
    }

    /// The selected text as plain text, for the clipboard: one line per block, so
    /// that [`Editor::paste_text`] gives the same paragraphs back. A scene break is
    /// written `***` and a raw block as its text. A selection that starts or ends on
    /// an atomic block includes it, and so does a caret on one.
    ///
    /// Line breaks inside a paragraph come back as separate paragraphs: plain text
    /// cannot tell them apart. [`Editor::selected_blocks`] keeps them.
    pub fn selected_text(&self) -> String {
        let Ok((from, to)) = self.doc.selection_range(self.selection) else {
            return String::new();
        };
        let (Some(fi), Some(ti)) = (self.doc.index_of(from.block), self.doc.index_of(to.block))
        else {
            return String::new();
        };
        let mut lines: Vec<&str> = Vec::new();
        for (i, block) in (fi..=ti).zip(&self.doc.blocks()[fi..=ti]) {
            if block.kind().is_text() {
                let start = if i == fi { from.offset } else { 0 };
                let end = if i == ti {
                    to.offset
                } else {
                    block.text().len()
                };
                lines.push(&block.text()[start..end]);
            } else {
                lines.push(if block.kind() == BlockKind::SceneBreak {
                    "***"
                } else {
                    block.text()
                });
            }
        }
        lines.join("\n")
    }

    /// The selection as blocks with their formatting, for the clipboard, so that
    /// [`Editor::paste_blocks`] gives them back. It covers the same text as
    /// [`Editor::selected_text`]. A part of a single block is only text: it comes as a
    /// paragraph, and takes the kind of the block it is pasted into.
    pub fn selected_blocks(&self) -> Vec<BlockContent> {
        let Ok((from, to)) = self.doc.selection_range(self.selection) else {
            return Vec::new();
        };
        let blocks = blocks_in(&self.doc, self.selection).unwrap_or_default();
        if from == to && blocks.iter().all(|b| b.kind().is_text()) {
            return Vec::new();
        }
        let single = blocks.len() == 1;
        blocks
            .iter()
            .map(|b| {
                if !b.kind().is_text() {
                    return b.content().clone();
                }
                let start = if b.id() == from.block { from.offset } else { 0 };
                let end = if b.id() == to.block {
                    to.offset
                } else {
                    b.text().len()
                };
                let part = single && (start > 0 || end < b.text().len());
                BlockContent {
                    kind: if part { BlockKind::Paragraph } else { b.kind() },
                    format: if part {
                        Format::default()
                    } else {
                        b.format().clone()
                    },
                    text: b.text()[start..end].to_owned(),
                    runs: runs_in(b.runs(), start, end),
                }
            })
            .collect()
    }

    /// The blocks changed since the last call.
    pub fn take_changes(&mut self) -> Changes {
        let t = std::mem::take(&mut self.changes);
        Changes {
            updated: t
                .updated
                .into_iter()
                .filter(|id| self.doc.block(*id).is_some())
                .collect(),
            removed: t.removed.into_iter().collect(),
            structure: t.structure,
            style: t.style,
            metadata: t.metadata,
        }
    }

    /// Moves the selection. A real move ends the current undo group and forgets
    /// marks chosen at the caret; setting the selection it already has does not.
    pub fn set_selection(&mut self, sel: Selection) -> Result<(), ModelError> {
        self.doc.check_selection(sel)?;
        if sel != self.selection {
            self.selection = sel;
            self.stored_marks = None;
            self.close_group();
        }
        Ok(())
    }

    /// Types `text` over the selection. Line breaks in `text` start new paragraphs.
    /// Replacing a selection starts an undo group that further typing joins. Empty
    /// `text` deletes the selection as the start of such a group: an input method
    /// needs the selection gone before it has text to put there. That text joins
    /// the group whenever it comes, unless the caret moves first.
    pub fn insert_text(&mut self, text: &str, now: f64) -> Result<(), ModelError> {
        let text = clean_text(text);
        let kind = if text.contains('\n') {
            EditKind::Other
        } else {
            EditKind::Typing
        };
        let replaces = !self.selection.is_collapsed();
        if replaces {
            self.close_group();
        }
        let marks = self.typing_marks();
        let first_new = BlockId(self.doc.next_id);
        self.edit(kind, now, |d, sel| insert(d, sel, &text, marks.clone()))?;
        if text.is_empty() {
            self.note_placeholder(first_new);
        }
        if replaces && text.is_empty() {
            // For the text to come, which can no longer see what it replaces.
            self.stored_marks = Some(marks);
            if let Some(group) = self.undo.last_mut() {
                group.awaits_text = group.open;
            }
        }
        Ok(())
    }

    /// Types `text` as [`Editor::insert_text`] does, with the typing aids: straight quotes
    /// become curly, `--` a dash and `...` an ellipsis. The change is an undo group of its
    /// own, so that one undo gives back what was typed.
    pub fn type_text(&mut self, text: &str, now: f64) -> Result<(), ModelError> {
        self.insert_text(text, now)?;
        let caret = self.selection.head;
        if text.contains(['\n', '\r']) || !self.selection.is_collapsed() {
            return Ok(());
        }
        let Some(before) = self
            .doc
            .block(caret.block)
            .filter(|b| b.kind().is_text())
            .and_then(|b| b.text()[..caret.offset].strip_suffix(text))
        else {
            return Ok(());
        };
        let Some((gone, better)) = typing::improve(before, text) else {
            return Ok(());
        };
        let start = before.len() - gone;
        let marks = inherited_marks(&self.doc, caret);
        self.edit(EditKind::Other, now, |d, _| {
            d.apply(Step::DeleteText {
                block: caret.block,
                start,
                end: caret.offset,
            })?;
            insert(
                d,
                Selection::caret(Position::new(caret.block, start)),
                &better,
                marks,
            )
        })
    }

    /// Pastes plain text over the selection. Each line becomes a paragraph. A paste
    /// is always its own undo group.
    pub fn paste_text(&mut self, text: &str, now: f64) -> Result<(), ModelError> {
        let text = clean_text(text);
        let marks = self.typing_marks();
        self.edit(EditKind::Other, now, |d, sel| insert(d, sel, &text, marks))
    }

    /// Pastes blocks with their formatting over the selection, as one undo group.
    ///
    /// One text block goes into the text at the caret; into an empty block, it brings
    /// its kind and format along. Of several, the first joins the text before the
    /// caret and the last the text after it, if they are paragraphs or of the kind of
    /// the block there. A heading or quote stays a block of its own.
    pub fn paste_blocks(&mut self, blocks: Vec<BlockContent>, now: f64) -> Result<(), ModelError> {
        if blocks.is_empty() {
            return Ok(());
        }
        let adds_place = blocks.last().is_some_and(|b| !b.kind.is_text());
        let first_new = BlockId(self.doc.next_id);
        self.edit(EditKind::Other, now, |d, sel| paste_blocks(d, sel, blocks))?;
        if adds_place {
            self.note_placeholder(first_new);
        }
        Ok(())
    }

    /// Replaces matches, which must be in document order and up to date, with `with`, as
    /// one undo group. With `aids`, straight quotes and the like in it are improved for the
    /// place they come to, as in typing. Returns how many were not the same already.
    ///
    /// The new text gets the formatting of the first character it replaces. One match
    /// leaves the caret after it; after several the selection stays where it was.
    pub fn replace_matches(
        &mut self,
        matches: &[Match],
        with: &str,
        aids: bool,
        now: f64,
    ) -> Result<usize, ModelError> {
        // A match is in one paragraph, and so is what replaces it.
        let with = clean_text(with).replace('\n', " ");
        let one = matches.len() == 1;
        let mut replaced = 0;
        self.edit(EditKind::Other, now, |d, mut sel| {
            for matches in matches.chunk_by(|a, b| a.block == b.block) {
                let id = matches[0].block;
                let block = d.doc.block(id).ok_or(ModelError::UnknownBlock(id))?;
                let change = Replacement::new(block.content(), matches, &with, aids)?;
                if one {
                    sel = Selection::caret(Position::new(id, change.after));
                } else {
                    for pos in [&mut sel.anchor, &mut sel.head] {
                        if pos.block == id {
                            pos.offset = change.map(pos.offset);
                        }
                    }
                }
                let Replacement {
                    start,
                    end,
                    text,
                    runs,
                    edits,
                    ..
                } = change;
                if edits.is_empty() {
                    continue;
                }
                replaced += edits.len();
                // In one go: a step for each match would build a long paragraph anew each
                // time.
                d.apply(Step::DeleteText {
                    block: id,
                    start,
                    end,
                })?;
                if !text.is_empty() {
                    d.apply(Step::InsertText {
                        at: Position::new(id, start),
                        text,
                        runs,
                    })?;
                }
            }
            Ok(sel)
        })?;
        Ok(replaced)
    }

    /// Enter: replaces the selection and starts a new paragraph at the caret.
    pub fn split_block(&mut self, now: f64) -> Result<(), ModelError> {
        self.edit(EditKind::Other, now, |d, sel| {
            let caret = clear_for_text(d, sel)?;
            let caret = match caret {
                Cleared::Text(caret) => split_at(d, caret, true)?,
                // On a scene break or raw block, that is the new paragraph.
                Cleared::New(caret) => caret,
            };
            Ok(Selection::caret(caret))
        })
    }

    /// Shift+Enter: a line break inside the paragraph. In a heading, which cannot
    /// hold one, it starts a new paragraph instead.
    pub fn insert_line_break(&mut self, now: f64) -> Result<(), ModelError> {
        let marks = self.typing_marks();
        self.edit(EditKind::Other, now, |d, sel| {
            let caret = clear_for_text(d, sel)?;
            let caret = match caret {
                Cleared::Text(caret) => caret,
                Cleared::New(caret) => return Ok(Selection::caret(caret)),
            };
            let kind = d.block_kind(caret.block);
            if !kind.allows_line_breaks() {
                return Ok(Selection::caret(split_at(d, caret, false)?));
            }
            d.apply(Step::InsertText {
                at: caret,
                text: "\n".into(),
                runs: vec![Run::new(0, 1, marks)],
            })?;
            Ok(Selection::caret(Position::new(
                caret.block,
                caret.offset + 1,
            )))
        })
    }

    /// Adds an empty paragraph before the block the caret is in, and puts the caret there.
    /// This is the way to write before a scene break or raw block that starts the
    /// document.
    ///
    /// Going there is not yet a change to the text, so what could be redone still can,
    /// until the next edit. Redoing it takes the unused paragraph away first.
    pub fn insert_paragraph_before(&mut self, now: f64) -> Result<(), ModelError> {
        let redo = self.redo.clone();
        let first_new = BlockId(self.doc.next_id);
        self.edit(EditKind::Other, now, |d, sel| {
            let index = d.block_index(sel.head.block)?;
            let id = d.doc.new_block_id();
            d.apply(Step::InsertBlock {
                index,
                id,
                content: empty_paragraph(),
            })?;
            Ok(Selection::caret(Position::new(id, 0)))
        })?;
        if let Some(group) = self.undo.last_mut() {
            group.kept_redo = redo;
        }
        self.note_placeholder(first_new);
        Ok(())
    }

    /// If the last edit left the caret in an empty paragraph whose id is not before
    /// `first_new`, that is only a place to write in.
    fn note_placeholder(&mut self, first_new: BlockId) {
        let id = self.selection.head.block;
        let empty = self.doc.block(id).is_some_and(|b| b.text().is_empty());
        // One that was a placeholder already stays one when this edit is undone.
        if id >= first_new
            && empty
            && self.placeholders.insert(id)
            && let Some(group) = self.undo.last_mut()
        {
            group.placeholder = Some(id);
        }
    }

    /// The empty paragraph that the last group added, if there is still something to redo
    /// from before it.
    fn unused_paragraph(&self) -> Option<BlockId> {
        let group = self.undo.last().filter(|g| !g.kept_redo.is_empty())?;
        match group.forward.first()?.steps.first()? {
            Step::InsertBlock { id, .. } => Some(*id),
            _ => None,
        }
    }

    /// Inserts a scene break at the caret, replacing the selection, and puts the
    /// caret after it. Inside a paragraph the paragraph is split around the break,
    /// at its end an empty one starts after the break, and at its start the break
    /// goes before it.
    pub fn insert_scene_break(&mut self, now: f64) -> Result<(), ModelError> {
        self.edit(EditKind::Other, now, |d, sel| {
            let mut caret = clear_for_text(d, sel)?.caret();
            if caret.offset > 0 {
                caret = split_at(d, caret, false)?;
            }
            if d.text_len(caret.block) == 0 && d.block_kind(caret.block) != BlockKind::Paragraph {
                // The new scene does not start in an empty heading or quote.
                d.apply(Step::SetKind {
                    block: caret.block,
                    kind: BlockKind::Paragraph,
                })?;
            }
            let index = d.block_index(caret.block)?;
            let id = d.doc.new_block_id();
            d.apply(Step::InsertBlock {
                index,
                id,
                content: BlockContent::scene_break(),
            })?;
            Ok(Selection::caret(caret))
        })?;
        // Also if the paragraph was there: the break takes its place.
        self.note_placeholder(BlockId(0));
        Ok(())
    }

    /// Backspace: deletes the selection, or the character before the caret. At the
    /// start of a heading or block quote it makes that a paragraph; at the start of
    /// a paragraph it joins it with the block before. An empty paragraph that starts the
    /// document before a scene break or raw block is removed.
    ///
    /// Deletes one Unicode scalar value. The editor view normally passes the exact
    /// range to delete from the webview (which knows grapheme clusters), using
    /// [`Editor::delete_selection`]; this is the fallback.
    pub fn delete_backward(&mut self, now: f64) -> Result<(), ModelError> {
        if self.take_back_unused_paragraph()? {
            return Ok(());
        }
        self.edit(EditKind::Deleting, now, delete_backward)
    }

    /// Delete: deletes the selection, or the character after the caret, or joins
    /// the next block into this one. An empty paragraph that starts the document before a
    /// scene break or raw block is removed, and not that block.
    pub fn delete_forward(&mut self, now: f64) -> Result<(), ModelError> {
        if self.take_back_unused_paragraph()? {
            return Ok(());
        }
        self.edit(EditKind::Deleting, now, delete_forward)
    }

    /// Deleting in the unused paragraph undoes it, so that nothing to redo is lost.
    fn take_back_unused_paragraph(&mut self) -> Result<bool, ModelError> {
        let here = self.selection.head.block;
        if self.selection.is_collapsed() && self.unused_paragraph() == Some(here) {
            return self.undo();
        }
        Ok(false)
    }

    /// Deletes the selection.
    pub fn delete_selection(&mut self, now: f64) -> Result<(), ModelError> {
        self.edit(EditKind::Deleting, now, |d, sel| {
            Ok(Selection::caret(delete_selection(d, sel)?))
        })
    }

    /// Switches a mark on or off. Over a selection, the mark is removed if all the
    /// selected text has it, and added otherwise. At a caret, it applies to the
    /// text typed next.
    pub fn toggle_mark(&mut self, mark: MarkKind, now: f64) -> Result<(), ModelError> {
        if self.selection.is_collapsed() {
            let mut marks = self.typing_marks();
            let on = mark.get(&marks);
            mark.set(&mut marks, !on);
            self.stored_marks = Some(marks);
            return Ok(());
        }
        self.edit(EditKind::Other, now, |d, sel| {
            toggle_mark(d, sel, mark)?;
            Ok(sel)
        })
    }

    /// The link at a place, or the one that ends there if none goes on.
    pub fn link_at(&self, at: Position) -> Option<LinkAt> {
        let block = self.doc.block(at.block)?;
        let links = link_ranges(block.runs());
        let found = links.iter().find(|l| l.contains(&at.offset));
        let link = found.or_else(|| links.iter().find(|l| l.end == at.offset))?;
        Some(LinkAt {
            block: at.block,
            start: link.start,
            end: link.end,
            to: Marks::none().with_link_of(&block.marks_at(link.start)),
        })
    }

    /// Puts words with the link of `to` in the place of `over`, with the other formatting that
    /// text there has. The caret comes after them. Undo gives back what was there.
    pub fn insert_link(
        &mut self,
        over: Selection,
        to: &Marks,
        words: &str,
        now: f64,
    ) -> Result<(), ModelError> {
        let words = clean_text(words).replace('\n', " ");
        self.edit(EditKind::Other, now, |d, _| {
            let (from, _) = d.doc.selection_range(over)?;
            let block = d.doc.block(from.block);
            let len = block.map_or(0, |b| b.text().len());
            let marks = if from.offset < len {
                block.map_or_else(Marks::none, |b| b.marks_at(from.offset))
            } else {
                inherited_marks(d.doc, from)
            };
            insert(d, over, &words, marks.with_link_of(to))
        })
    }

    /// Lets the selected text have the link of `to`, instead of links that it has now.
    pub fn link_selection(&mut self, to: &Marks, now: f64) -> Result<(), ModelError> {
        self.edit(EditKind::Other, now, |d, sel| {
            for (id, start, end) in text_segments(d.doc, sel)? {
                set_link(d, id, start..end, to)?;
            }
            Ok(sel)
        })
    }

    /// Takes away the links that the selection touches, or the one at the caret. The words
    /// stay.
    pub fn remove_links(&mut self, now: f64) -> Result<(), ModelError> {
        let links = self.links_at_selection();
        self.edit(EditKind::Other, now, |d, sel| {
            for link in links {
                set_link(d, link.block, link.start..link.end, &Marks::none())?;
            }
            Ok(sel)
        })
    }

    /// The links that the selection touches, or the one at the caret.
    pub fn links_at_selection(&self) -> Vec<LinkAt> {
        if self.selection.is_collapsed() {
            return self.link_at(self.selection.head).into_iter().collect();
        }
        let segments = text_segments(&self.doc, self.selection).unwrap_or_default();
        let links = segments.into_iter().flat_map(|(id, start, end)| {
            let runs = self.doc.block(id).map_or(&[][..], |b| b.runs());
            let links = link_ranges(runs).into_iter();
            links
                .filter(move |l| l.start < end && l.end > start)
                .filter_map(move |l| self.link_at(Position::new(id, l.start)))
        });
        links.collect()
    }

    /// Changes every text block the selection touches into `kind`. Line breaks
    /// become spaces in a heading, and it loses the settings of the paragraph.
    pub fn set_block_kind(&mut self, kind: BlockKind, now: f64) -> Result<(), ModelError> {
        if !kind.is_text() {
            return Err(ModelError::NotTextKind(kind));
        }
        self.edit(EditKind::Other, now, |d, sel| {
            for id in text_block_ids(d.doc, sel)? {
                if !kind.allows_line_breaks() {
                    flatten_line_breaks(d, id)?;
                }
                set_kind_and_format(d, id, kind, d.block_format(id))?;
            }
            Ok(sel)
        })
    }

    /// Aligns every text block the selection touches.
    pub fn set_align(&mut self, align: Align, now: f64) -> Result<(), ModelError> {
        self.edit(EditKind::Other, now, |d, sel| {
            for id in text_block_ids(d.doc, sel)? {
                set_format(d, id, d.block_format(id).with_align(align))?;
            }
            Ok(sel)
        })
    }

    /// Changes the settings of every paragraph and block quote the selection touches, as one
    /// undo group.
    pub fn change_settings(
        &mut self,
        change: impl Fn(&mut Format),
        now: f64,
    ) -> Result<(), ModelError> {
        self.edit(EditKind::Other, now, |d, sel| {
            for id in text_block_ids(d.doc, sel)? {
                if d.block_kind(id).allows_settings() {
                    let mut format = d.block_format(id);
                    change(&mut format);
                    set_format(d, id, format)?;
                }
            }
            Ok(sel)
        })
    }

    /// Sets the style of the file. Each change is its own undo group.
    pub fn set_style(&mut self, style: Style, now: f64) -> Result<(), ModelError> {
        self.edit(EditKind::Other, now, |d, sel| {
            if d.doc.style != style {
                d.apply(Step::SetStyle { style })?;
            }
            Ok(sel)
        })
    }

    /// Those of the headings that the document does not have, whatever their level.
    pub fn missing_headings<'a>(&self, headings: &[(u8, &'a str)]) -> Vec<(u8, &'a str)> {
        let blocks = self.doc.blocks.iter().map(Block::content);
        let blocks = blocks.filter(|b| matches!(b.kind, BlockKind::Heading(_)));
        let there: BTreeSet<String> = blocks.map(|b| b.text.trim().to_lowercase()).collect();
        let missing = headings.iter().copied();
        missing
            .filter(|(_, text)| !there.contains(&text.to_lowercase()))
            .collect()
    }

    /// Adds those headings at the end, as one undo group, and puts the caret in the first.
    pub fn add_missing_headings(
        &mut self,
        headings: &[(u8, &str)],
        now: f64,
    ) -> Result<(), ModelError> {
        let missing = self.missing_headings(headings);
        if missing.is_empty() {
            return Ok(());
        }
        let blocks = missing.into_iter();
        let blocks = blocks.map(|(level, text)| BlockContent::heading(level, text));
        let blocks = blocks.collect::<Result<Vec<_>, _>>()?;
        self.edit(EditKind::Other, now, |d, _| {
            // The empty paragraph of an empty page, or one that waits at the end.
            let last = d.doc.blocks.last();
            let last = last.filter(|b| b.kind() == BlockKind::Paragraph && b.text().is_empty());
            let empty = last.map(|b| b.id);
            let mut first = None;
            for content in blocks {
                let (id, index) = (d.doc.new_block_id(), d.doc.blocks.len());
                d.apply(Step::InsertBlock { index, id, content })?;
                first.get_or_insert(id);
            }
            if let Some(block) = empty {
                d.apply(Step::RemoveBlock { block })?;
            }
            let first = first.expect("there is one");
            Ok(Selection::caret(Position::new(first, 0)))
        })
    }

    /// Sets what the file says about itself. Each change is its own undo group.
    pub fn set_metadata(&mut self, metadata: Metadata, now: f64) -> Result<(), ModelError> {
        self.edit(EditKind::Other, now, |d, sel| {
            if d.doc.metadata != metadata {
                d.apply(Step::SetMetadata { metadata })?;
            }
            Ok(sel)
        })
    }

    /// The files that the links in the text name now, each once, in their order.
    pub fn text_links(&self) -> Vec<String> {
        relink::links_in(&self.doc.blocks)
    }

    /// The files that links in the document name, now or in its undo history.
    pub fn link_names(&self) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        for block in &self.doc.blocks {
            relink::names_in(&block.content, &mut names);
        }
        relink::names_of_metadata(&self.doc.metadata, &mut names);
        let link = self.stored_marks.as_ref().and_then(|m| m.link.as_deref());
        names.extend(link.map(|target| relink::link_name(target).0));
        for group in self.undo.iter().chain(&self.redo) {
            group.each_step(&mut |step| relink::names_in_step(step, &mut names));
        }
        names
    }

    /// Lets links follow the files that they lead to, as was done in the file on disk. That is
    /// no edit: it changes the undo history too, so that no undo brings an old name back.
    pub fn follow_links(&mut self, to: &Relink) {
        if to.is_empty() {
            return;
        }
        let mut resized = Resized::default();
        for block in &mut self.doc.blocks {
            if resized.block(to, block.id, &mut block.content) {
                self.changes.update(block.id);
            }
        }
        if to.metadata(&mut self.doc.metadata) > 0 {
            self.changes.metadata = true;
        }
        if let Some(link) = self.stored_marks.as_mut().and_then(|m| m.link.as_mut())
            && let Some(new) = to.target(link)
        {
            *link = new;
        }
        for group in self.undo.iter_mut().chain(&mut self.redo) {
            group.each_mut(&mut |tx| {
                for step in &mut tx.steps {
                    resized.step(to, step);
                }
            });
        }
        self.follow_lengths(&resized);
    }

    /// Changes the words of links or removes them, and what the header says about the entry's
    /// names and fields, as was done in the file on disk. That is no edit: each state in the
    /// undo history changes too, so that no undo brings an old name back.
    ///
    /// # Errors
    /// Nothing has changed.
    pub fn rework(&mut self, rework: &Rework) -> Result<(), ModelError> {
        self.before = None;
        if !self.concerns(rework) {
            return Ok(());
        }
        let change = Change { rework, back: None };
        let before = Reworked {
            doc: self.doc.clone(),
            undo: self.undo.clone(),
            redo: self.redo.clone(),
            placeholders: self.placeholders.clone(),
            edits: self.edits,
            pairs: Pairs::default(),
        };
        let pairs = self.rebase(&change)?;
        self.before = Some(Box::new(Reworked { pairs, ..before }));
        Ok(())
    }

    /// Takes the last [`rework`](Self::rework) back, and `links` with it, which followed it.
    /// If something was edited since, or this document was not there, it is done with what
    /// each part was then, and otherwise with `rework`, which says the reverse.
    ///
    /// # Errors
    /// Nothing has changed but the links.
    pub fn rework_back(&mut self, rework: &Rework, links: &Relink) -> Result<(), ModelError> {
        let Some(before) = self.before.take() else {
            self.follow_links(links);
            return self.rework(rework);
        };
        if before.edits != self.edits {
            self.follow_links(links);
            let back = Some(&before.pairs);
            self.rebase(&Change { rework, back })?;
            return Ok(());
        }
        let selection = self.selection;
        let at = |p: Position| {
            let mut position = Position::new(p.block, p.offset);
            if let Some(content) = self.doc.block(p.block).map(Block::content)
                && let Some(old) = before.doc.block(p.block).map(Block::content)
                && old != content
            {
                let offset = before.pairs.offset_before(p.block, old, p.offset);
                position.offset = offset.min(old.text().len());
                while old.check_offset(position.offset).is_err() && position.offset > 0 {
                    position.offset -= 1;
                }
            }
            position
        };
        let selection = Selection::new(at(selection.anchor), at(selection.head));
        self.take_document(before.doc, selection);
        self.undo = before.undo;
        self.redo = before.redo;
        self.placeholders = before.placeholders;
        Ok(())
    }

    /// The last rework cannot be taken back any more.
    pub fn keep_rework(&mut self) {
        self.before = None;
    }

    fn concerns(&self, rework: &Rework) -> bool {
        let names = self.link_names();
        rework.has_header() || names.iter().any(|name| rework.of(name).is_some())
    }

    /// Puts another document with the same blocks in the place of this one.
    fn take_document(&mut self, doc: Document, selection: Selection) {
        for (old, new) in self.doc.blocks.iter().zip(&doc.blocks) {
            if old.content != new.content {
                self.changes.update(old.id);
            }
        }
        self.changes.metadata |= self.doc.metadata != doc.metadata;
        self.doc = doc;
        self.selection = selection;
        self.stored_marks = None;
    }

    fn rebase(&mut self, change: &Change) -> Result<Pairs, ModelError> {
        let mut rebase = Rebase::new(&self.doc, change);
        let mut doc = self.doc.clone();
        doc.blocks.clone_from(&rebase.document().blocks);
        doc.metadata.clone_from(&rebase.document().metadata);
        let selection = rebase.selection(self.selection);
        let now = rebase.place();
        let mut undo = self.undo.clone();
        for group in undo.iter_mut().rev() {
            for (forward, inverse) in group.forward.iter_mut().zip(&mut group.inverse).rev() {
                (*inverse, *forward) = rebase.follow(inverse)?;
            }
            if !group.kept_redo.is_empty() {
                let here = rebase.place();
                redone(&mut group.kept_redo, &mut rebase)?;
                rebase.go_to(here);
            }
        }
        let mut redo = self.redo.clone();
        if !redo.is_empty() {
            rebase.go_to(now);
            redone(&mut redo, &mut rebase)?;
        }
        let pairs = std::mem::take(&mut rebase.pairs);
        self.take_document(doc, selection);
        (self.undo, self.redo) = (undo, redo);
        Ok(pairs)
    }

    /// Gives a moment another name, as was done in the files on disk. That is no edit, as with
    /// [`follow_links`](Self::follow_links).
    pub fn follow_moment(&mut self, from: &str, to: &str) {
        if self.doc.metadata.has_moment(from, true) {
            self.doc.metadata.rename_moment(from, to);
            self.changes.metadata = true;
        }
        for group in self.undo.iter_mut().chain(&mut self.redo) {
            group.each_mut(&mut |tx| {
                for step in &mut tx.steps {
                    if let Step::SetMetadata { metadata } = step {
                        metadata.rename_moment(from, to);
                    }
                }
            });
        }
    }

    /// Lets the links lead where those of `other` lead, which is this document as it is on
    /// disk now, or before something was written in it. That is no edit, as with
    /// [`follow_links`](Self::follow_links), and the undo history stays as it is. Returns
    /// false, and changes nothing, if it cannot be told which link is which.
    pub fn take_links(&mut self, other: &Document) -> bool {
        let (links, theirs) = (&self.doc.metadata.links, &other.metadata.links);
        if self.doc.blocks.len() != other.blocks.len() || links.len() != theirs.len() {
            return false;
        }
        let blocks = self.doc.blocks.iter().zip(&other.blocks);
        let new = blocks.map(|(a, b)| relink::with_links_of(&a.content, &b.content));
        let Some(new) = new.collect::<Option<Vec<_>>>() else {
            return false;
        };
        let mut resized = Resized::default();
        for (block, new) in self.doc.blocks.iter_mut().zip(new) {
            if block.content != new {
                resized.note(block.id, block.content.text.len(), new.text.len());
                block.content = new;
                self.changes.update(block.id);
            }
        }
        for (link, other) in self
            .doc
            .metadata
            .links
            .iter_mut()
            .zip(&other.metadata.links)
        {
            if link.target() != other.target() {
                link.set_target(other.target());
                self.changes.metadata = true;
            }
        }
        self.follow_lengths(&resized);
        true
    }

    /// Selections can end in a block that has another length now.
    fn follow_lengths(&mut self, resized: &Resized) {
        resized.selection(&mut self.selection);
        for group in self.undo.iter_mut().chain(&mut self.redo) {
            group.each_mut(&mut |tx| {
                resized.selection(&mut tx.selection_before);
                resized.selection(&mut tx.selection_after);
            });
        }
    }

    /// Undoes the last undo group. Returns false when there is nothing to undo.
    ///
    /// The whole group is undone or none of it: if a transaction fails, those
    /// already applied are rolled back, the group stays on the undo stack and the
    /// error is returned.
    pub fn undo(&mut self) -> Result<bool, ModelError> {
        let Some(group) = self.undo.last() else {
            return Ok(false);
        };
        let txs: Vec<Transaction> = group.inverse.iter().rev().cloned().collect();
        let selection = group.forward[0].selection_before;
        self.apply_group(&txs)?;
        if let Some(mut group) = self.undo.pop() {
            group.open = false;
            self.placeholders.extend(&group.used);
            if let Some(id) = group.placeholder {
                self.placeholders.remove(&id);
            }
            if group.kept_redo.is_empty() {
                self.redo.push(group);
            } else {
                // Nothing was written in the paragraph: what came before it is redone.
                self.redo = group.kept_redo;
            }
        }
        self.selection = selection;
        self.stored_marks = None;
        self.edits += 1;
        Ok(true)
    }

    /// Redoes the last undone group. Returns false when there is nothing to redo.
    /// Like [`Editor::undo`], all or nothing.
    pub fn redo(&mut self) -> Result<bool, ModelError> {
        if self.unused_paragraph().is_some() {
            self.undo()?;
        }
        let Some(group) = self.redo.last() else {
            return Ok(false);
        };
        let txs = group.forward.clone();
        let selection = group.forward.last().map(|tx| tx.selection_after);
        self.apply_group(&txs)?;
        if let Some(group) = self.redo.pop() {
            self.placeholders.extend(group.placeholder);
            for id in &group.used {
                self.placeholders.remove(id);
            }
            self.undo.push(group);
        }
        if let Some(selection) = selection {
            self.selection = selection;
        }
        self.stored_marks = None;
        self.edits += 1;
        Ok(true)
    }

    /// Applies the transactions of an undo group in order, all or none. Changes are
    /// recorded only when all of them applied.
    fn apply_group(&mut self, txs: &[Transaction]) -> Result<(), ModelError> {
        let mut undo_these: Vec<Transaction> = Vec::with_capacity(txs.len());
        let mut maps = Vec::with_capacity(txs.len());
        for tx in txs {
            match self.doc.apply(tx) {
                Ok(applied) => {
                    undo_these.push(applied.inverse);
                    maps.push(applied.mapping);
                }
                Err(e) => {
                    for inverse in undo_these.iter().rev() {
                        if let Err(e) = self.doc.apply(inverse) {
                            unreachable!("rolling back a transaction just applied failed: {e}");
                        }
                    }
                    return Err(e);
                }
            }
        }
        for (tx, mapping) in txs.iter().zip(&maps) {
            for (step, map) in tx.steps.iter().zip(&mapping.0) {
                self.changes.note(step, map);
            }
        }
        Ok(())
    }

    /// Runs one command as one transaction: `f` applies steps through the draft and
    /// returns the selection after. On error, the steps already applied are undone.
    fn edit<F>(&mut self, kind: EditKind, now: f64, f: F) -> Result<(), ModelError>
    where
        F: FnOnce(&mut Draft<'_>, Selection) -> Result<Selection, ModelError>,
    {
        let before = self.selection;
        let mut draft = Draft::new(&mut self.doc);
        let after = match f(&mut draft, before) {
            Ok(after) => after,
            Err(e) => {
                draft.roll_back();
                return Err(e);
            }
        };
        if let Err(e) = draft.doc.check_selection(after) {
            draft.roll_back();
            return Err(e);
        }
        let Draft {
            steps,
            mut inverses,
            maps,
            ..
        } = draft;

        // Marks chosen at the caret last until something changes or the caret moves.
        if !steps.is_empty() || after != before {
            self.stored_marks = None;
        }
        self.selection = after;
        if steps.is_empty() {
            return Ok(());
        }
        let mut touched = Tracker::default();
        for (step, map) in steps.iter().zip(&maps) {
            self.changes.note(step, map);
            touched.note(step, map);
        }
        let used: Vec<BlockId> = self
            .placeholders
            .intersection(&touched.updated)
            .copied()
            .collect();
        for id in &used {
            self.placeholders.remove(id);
        }
        inverses.reverse();
        let forward = Transaction {
            steps,
            selection_before: before,
            selection_after: after,
        };
        let inverse = Transaction {
            steps: inverses,
            selection_before: after,
            selection_after: before,
        };
        self.record(forward, inverse, kind, now);
        if let Some(group) = self.undo.last_mut() {
            group.used.extend(used);
        }
        Ok(())
    }

    fn record(&mut self, forward: Transaction, inverse: Transaction, kind: EditKind, now: f64) {
        self.edits += 1;
        self.redo.clear();
        if let Some(group) = self.undo.last_mut() {
            group.kept_redo.clear();
        }
        if let Some(group) = self.undo.last_mut()
            && group.open
            && kind != EditKind::Other
            && group.kind == kind
            && (group.awaits_text
                || (now >= group.last_time && now - group.last_time <= GROUP_PAUSE_MS))
        {
            group.forward.push(forward);
            group.inverse.push(inverse);
            group.last_time = now;
            group.awaits_text = false;
            return;
        }
        self.close_group();
        self.undo.push(Group {
            forward: vec![forward],
            inverse: vec![inverse],
            kind,
            last_time: now,
            open: kind != EditKind::Other,
            awaits_text: false,
            kept_redo: Vec::new(),
            placeholder: None,
            used: Vec::new(),
        });
        if self.undo.len() > HISTORY_LIMIT {
            self.undo.remove(0);
        }
    }

    fn close_group(&mut self) {
        if let Some(group) = self.undo.last_mut() {
            group.open = false;
        }
    }
}

/// What replacing some matches in one paragraph makes of the text from the first match to
/// the last.
struct Replacement {
    start: usize,
    end: usize,
    text: String,
    runs: Vec<Run>,
    /// The matches that change, and where their new text is in the paragraph.
    edits: Vec<(Range<usize>, Range<usize>)>,
    /// The end of the last match in the new paragraph.
    after: usize,
}

impl Replacement {
    /// `matches` are in order and not empty. See [`Editor::replace_matches`].
    fn new(
        old: &BlockContent,
        matches: &[Match],
        with: &str,
        aids: bool,
    ) -> Result<Self, ModelError> {
        let (start, end) = (matches[0].start, matches[matches.len() - 1].end);
        // The new paragraph up to the match at hand, and how far the old one is used.
        let mut text = String::new();
        let mut runs = Vec::new();
        let mut used = 0;
        let mut edits = Vec::new();
        let mut old_runs = old.runs();
        let mut after = 0;
        for m in matches {
            check_range(old, m.start, m.end)?;
            check_range(old, used, m.start)?;
            // The formatting between the matches moves with its text.
            let base = text.len();
            text.push_str(&old.text()[used..m.start]);
            while let [run, rest @ ..] = old_runs {
                let (from, to) = (run.start.max(used), run.end.min(m.start));
                if from < to {
                    let place = base + from - used..base + to - used;
                    runs.push(Run::new(place.start, place.end, run.marks.clone()));
                }
                if run.end > m.start {
                    break;
                }
                old_runs = rest;
            }
            used = m.start;

            let better = aids
                .then(|| typing::improve(&text, with))
                .flatten()
                // Only the match itself is replaced.
                .filter(|(gone, _)| *gone == 0)
                .map(|(_, text)| text);
            let new = better.as_deref().unwrap_or(with);
            let place = text.len()..text.len() + new.len();
            after = place.end;
            if old.text()[m.start..m.end] == *new {
                continue;
            }
            let marks_at = |offset| {
                let run = old_runs.iter().take_while(|r| r.start <= offset);
                run.last()
                    .filter(|r| offset < r.end)
                    .map(|r| r.marks.clone())
                    .unwrap_or_default()
            };
            let mut marks = marks_at(m.start);
            if !marks.same_link(&marks_at(m.end.saturating_sub(1))) {
                marks = marks.without_link();
            }
            text.push_str(new);
            runs.push(Run::new(place.start, place.end, marks));
            used = m.end;
            edits.push((m.start..m.end, place));
        }
        // A last match that stays as it is.
        text.push_str(&old.text()[used..end]);
        let base = text.len() - (end - used);
        for run in runs_in(old_runs, used, end) {
            runs.push(Run::new(base + run.start, base + run.end, run.marks));
        }
        Ok(Self {
            start,
            end,
            text: text.split_off(start),
            runs: runs_in(&runs, start, usize::MAX),
            edits,
            after,
        })
    }

    /// Where an offset in the old paragraph is in the new one. One inside a match comes to
    /// the start of its new text.
    fn map(&self, offset: usize) -> usize {
        match self.edits.iter().rev().find(|(old, _)| old.start < offset) {
            Some((old, new)) if offset >= old.end => new.end + (offset - old.end),
            Some((_, new)) => new.start,
            None => offset,
        }
    }
}

/// Steps applied to the document while a command is being built, so the command
/// can look at the document as it changes. Rolled back if the command fails.
struct Draft<'a> {
    doc: &'a mut Document,
    steps: Vec<Step>,
    inverses: Vec<Step>,
    maps: Vec<StepMap>,
}

impl<'a> Draft<'a> {
    fn new(doc: &'a mut Document) -> Self {
        Self {
            doc,
            steps: Vec::new(),
            inverses: Vec::new(),
            maps: Vec::new(),
        }
    }

    fn apply(&mut self, step: Step) -> Result<(), ModelError> {
        let (inverse, map) = self.doc.apply_step(&step)?;
        self.steps.push(step);
        self.inverses.push(inverse);
        self.maps.push(map);
        Ok(())
    }

    fn roll_back(self) {
        for inverse in self.inverses.iter().rev() {
            if let Err(e) = self.doc.apply_step(inverse) {
                unreachable!("undoing a step that was just applied failed: {e}");
            }
        }
    }

    fn block_kind(&self, id: BlockId) -> BlockKind {
        self.doc
            .block(id)
            .map_or(BlockKind::Paragraph, |b| b.kind())
    }

    fn block_format(&self, id: BlockId) -> Format {
        self.doc
            .block(id)
            .map_or_else(Format::default, |b| b.format().clone())
    }

    fn block_index(&self, id: BlockId) -> Result<usize, ModelError> {
        self.doc.index_of(id).ok_or(ModelError::UnknownBlock(id))
    }

    fn text_len(&self, id: BlockId) -> usize {
        self.doc.block(id).map_or(0, |b| b.text().len())
    }
}

// The commands, written against a draft.

fn set_format(d: &mut Draft<'_>, block: BlockId, format: Format) -> Result<(), ModelError> {
    if d.block_format(block) != format {
        d.apply(Step::SetFormat { block, format })?;
    }
    Ok(())
}

/// Gives a text block another kind, and as much of a format as that kind can have.
fn set_kind_and_format(
    d: &mut Draft<'_>,
    block: BlockId,
    kind: BlockKind,
    format: Format,
) -> Result<(), ModelError> {
    // In the order in which both kinds can have the format in between.
    if !kind.allows_settings() {
        set_format(d, block, format.clone().for_kind(kind))?;
    }
    if d.block_kind(block) != kind {
        d.apply(Step::SetKind { block, kind })?;
    }
    set_format(d, block, format.for_kind(kind))
}

fn insert(
    d: &mut Draft<'_>,
    sel: Selection,
    text: &str,
    marks: Marks,
) -> Result<Selection, ModelError> {
    let mut caret = clear_for_text(d, sel)?.caret();
    for (i, piece) in text.split('\n').enumerate() {
        if i > 0 {
            caret = split_at(d, caret, false)?;
        }
        if !piece.is_empty() {
            d.apply(Step::InsertText {
                at: caret,
                text: piece.to_owned(),
                runs: vec![Run::new(0, piece.len(), marks.clone())],
            })?;
            caret.offset += piece.len();
        }
    }
    Ok(Selection::caret(caret))
}

fn paste_blocks(
    d: &mut Draft<'_>,
    sel: Selection,
    mut blocks: Vec<BlockContent>,
) -> Result<Selection, ModelError> {
    let (from, to) = d.doc.selection_range(sel)?;
    // Deleting joins the block the selection ends in to the first one. If other blocks
    // come between the two, it stays what it was.
    let ending = d
        .doc
        .block(to.block)
        .filter(|b| b.id() != from.block && b.kind().is_text())
        .map(|b| {
            let rest = &b.text()[to.offset..];
            let breaks: Vec<usize> = rest.match_indices('\n').map(|(o, _)| o).collect();
            (b.kind(), b.format().clone(), breaks)
        });
    let caret = clear_for_text(d, sel)?.caret();
    let here = caret.block;
    let kind = d.block_kind(here);
    let len = d.text_len(here);

    if let [block] = &blocks[..]
        && block.kind.is_text()
    {
        if len == 0 {
            let kind = match block.kind {
                BlockKind::Paragraph => kind,
                other => other,
            };
            let format = if block.format == Format::default() {
                d.block_format(here)
            } else {
                block.format.clone()
            };
            set_kind_and_format(d, here, kind, format)?;
        }
        return Ok(Selection::caret(insert_content(d, caret, block)?));
    }

    let before = caret.offset > 0;
    let after = caret.offset < len;
    /// Whether text of the block may run on in one of `kind`.
    fn joins(block: &BlockContent, kind: BlockKind) -> bool {
        block.kind == BlockKind::Paragraph || block.kind == kind
    }
    // The block with the text after the caret.
    let mut tail = after.then_some(here);
    if before && after {
        let format = d.block_format(here);
        let new_id = d.doc.new_block_id();
        d.apply(Step::SplitBlock {
            at: caret,
            new_id,
            kind,
            format,
        })?;
        tail = Some(new_id);
    }
    let mut tail_kind = kind;
    if let (Some(tail), Some((kind, format, breaks))) = (tail, ending) {
        if !kind.allows_line_breaks() {
            flatten_line_breaks(d, tail)?;
        }
        set_kind_and_format(d, tail, kind, format)?;
        // Joining it to a heading made spaces of them.
        replace_characters(d, tail, breaks, "\n")?;
        tail_kind = kind;
    }
    if before && blocks.first().is_some_and(|b| joins(b, kind)) {
        insert_content(d, caret, &blocks.remove(0))?;
    }
    let mut end = None;
    if let Some(tail) = tail
        && blocks.last().is_some_and(|b| joins(b, tail_kind))
        && let Some(last) = blocks.pop()
    {
        end = Some(insert_content(d, Position::new(tail, 0), &last)?);
    }
    if tail.is_none() && blocks.last().is_some_and(|b| !b.kind.is_text()) {
        // Somewhere to go on writing, as after inserting a scene break.
        blocks.push(empty_paragraph());
    }

    let start = d.block_index(here)? + usize::from(before);
    let mut last_new = None;
    for (index, content) in (start..).zip(blocks) {
        let id = d.doc.new_block_id();
        let text = content.kind.is_text().then_some(content.text.len());
        d.apply(Step::InsertBlock { index, id, content })?;
        last_new = text.map(|len| Position::new(id, len));
    }
    if len == 0 {
        // The new blocks take the place of the empty one.
        d.apply(Step::RemoveBlock { block: here })?;
    }
    let end = end
        .or(last_new)
        .or(tail.map(|id| Position::new(id, 0)))
        .unwrap_or_else(|| d.doc.end());
    Ok(Selection::caret(end))
}

/// Inserts the text of a block with its formatting. Its line breaks become spaces in a
/// heading. Returns the position after the text.
fn insert_content(
    d: &mut Draft<'_>,
    at: Position,
    content: &BlockContent,
) -> Result<Position, ModelError> {
    if content.text.is_empty() {
        return Ok(at);
    }
    let text = if d.block_kind(at.block).allows_line_breaks() {
        content.text.clone()
    } else {
        content.text.replace('\n', " ")
    };
    d.apply(Step::InsertText {
        at,
        text,
        runs: content.runs.clone(),
    })?;
    Ok(Position::new(at.block, at.offset + content.text.len()))
}

fn delete_backward(d: &mut Draft<'_>, sel: Selection) -> Result<Selection, ModelError> {
    if !sel.is_collapsed() {
        return Ok(Selection::caret(delete_selection(d, sel)?));
    }
    let pos = sel.head;
    let i = d.block_index(pos.block)?;
    let kind = d.block_kind(pos.block);

    if kind.is_text() && pos.offset > 0 {
        let text = d.doc.blocks()[i].text();
        let width = text[..pos.offset]
            .chars()
            .next_back()
            .map_or(0, char::len_utf8);
        let start = pos.offset - width;
        d.apply(Step::DeleteText {
            block: pos.block,
            start,
            end: pos.offset,
        })?;
        return Ok(Selection::caret(Position::new(pos.block, start)));
    }
    if !kind.is_text() {
        // The caret is on a scene break or raw block: remove it and go to the end
        // of the text before it, if there is any.
        let prev = i
            .checked_sub(1)
            .map(|p| &d.doc.blocks()[p])
            .filter(|b| b.kind().is_text())
            .map(|b| Position::new(b.id(), b.text().len()));
        let landing = remove_whole(d, pos.block)?;
        return Ok(Selection::caret(prev.unwrap_or(landing)));
    }
    if kind != BlockKind::Paragraph {
        d.apply(Step::SetKind {
            block: pos.block,
            kind: BlockKind::Paragraph,
        })?;
        return Ok(sel);
    }
    if i == 0 {
        if let Some(next) = empty_start(d, pos.block) {
            d.apply(Step::RemoveBlock { block: pos.block })?;
            return Ok(Selection::caret(Position::new(next, 0)));
        }
        return Ok(sel);
    }
    let prev = &d.doc.blocks()[i - 1];
    let (prev_id, prev_len) = (prev.id(), prev.text().len());
    if prev.kind().is_text() {
        join_into(d, prev_id)?;
        Ok(Selection::caret(Position::new(prev_id, prev_len)))
    } else {
        remove_whole(d, prev_id)?;
        Ok(sel)
    }
}

/// If the block is an empty paragraph that starts the document before a scene break or raw
/// block, that block. Up or Left puts such a paragraph there, so it must be easy to remove.
fn empty_start(d: &Draft<'_>, id: BlockId) -> Option<BlockId> {
    let [first, next, ..] = d.doc.blocks() else {
        return None;
    };
    let empty = first.kind() == BlockKind::Paragraph && first.text().is_empty();
    (first.id() == id && empty && !next.kind().is_text()).then(|| next.id())
}

fn delete_forward(d: &mut Draft<'_>, sel: Selection) -> Result<Selection, ModelError> {
    if !sel.is_collapsed() {
        return Ok(Selection::caret(delete_selection(d, sel)?));
    }
    let pos = sel.head;
    let i = d.block_index(pos.block)?;
    let kind = d.block_kind(pos.block);
    let len = d.text_len(pos.block);

    if kind.is_text() && pos.offset < len {
        let text = d.doc.blocks()[i].text();
        let width = text[pos.offset..].chars().next().map_or(0, char::len_utf8);
        d.apply(Step::DeleteText {
            block: pos.block,
            start: pos.offset,
            end: pos.offset + width,
        })?;
        return Ok(sel);
    }
    if !kind.is_text() {
        return Ok(Selection::caret(remove_whole(d, pos.block)?));
    }
    if let Some(next) = empty_start(d, pos.block) {
        d.apply(Step::RemoveBlock { block: pos.block })?;
        return Ok(Selection::caret(Position::new(next, 0)));
    }
    let Some(next) = d.doc.blocks().get(i + 1) else {
        return Ok(sel);
    };
    let (next_id, next_is_text) = (next.id(), next.kind().is_text());
    if next_is_text {
        join_into(d, pos.block)?;
    } else {
        remove_whole(d, next_id)?;
    }
    Ok(sel)
}

/// Deletes the selected text, removing blocks that lie wholly inside it and joining
/// the first and last block. Returns where the caret goes.
///
/// Scene breaks and raw blocks are atomic, with offset 0 as their only position. A
/// selection that starts or ends at one covers it, so it is removed. (With nothing
/// selected, a caret on one deletes nothing here: that is for
/// [`Editor::delete_backward`] and [`Editor::delete_forward`].)
fn delete_selection(d: &mut Draft<'_>, sel: Selection) -> Result<Position, ModelError> {
    let (from, to) = d.doc.selection_range(sel)?;
    if from == to {
        return Ok(from);
    }
    let fi = d.block_index(from.block)?;
    let ti = d.block_index(to.block)?;
    let first_is_text = d.block_kind(from.block).is_text();
    let last_is_text = d.block_kind(to.block).is_text();

    if fi == ti {
        // Different positions in one block: only a text block has more than one.
        d.apply(Step::DeleteText {
            block: from.block,
            start: from.offset,
            end: to.offset,
        })?;
        return Ok(from);
    }

    let middle: Vec<BlockId> = d.doc.blocks()[fi + 1..ti].iter().map(|b| b.id()).collect();
    if last_is_text {
        d.apply(Step::DeleteText {
            block: to.block,
            start: 0,
            end: to.offset,
        })?;
    }
    if first_is_text {
        let end = d.text_len(from.block);
        d.apply(Step::DeleteText {
            block: from.block,
            start: from.offset,
            end,
        })?;
    }
    for id in middle {
        d.apply(Step::RemoveBlock { block: id })?;
    }
    match (first_is_text, last_is_text) {
        (true, true) => {
            join_into(d, from.block)?;
            Ok(from)
        }
        (true, false) => {
            d.apply(Step::RemoveBlock { block: to.block })?;
            Ok(from)
        }
        (false, true) => {
            d.apply(Step::RemoveBlock { block: from.block })?;
            Ok(Position::new(to.block, 0))
        }
        (false, false) => {
            d.apply(Step::RemoveBlock { block: from.block })?;
            remove_whole(d, to.block)
        }
    }
}

/// Removes a block. If it is the only block, an empty paragraph takes its place.
/// Returns where the caret goes: the start of the next block, or else the end of the
/// one before. That can be another scene break or raw block, so that the caret stays
/// where the user is looking.
fn remove_whole(d: &mut Draft<'_>, id: BlockId) -> Result<Position, ModelError> {
    if d.doc.len() == 1 {
        let new_id = d.doc.new_block_id();
        d.apply(Step::InsertBlock {
            index: 1,
            id: new_id,
            content: empty_paragraph(),
        })?;
    }
    let index = d.block_index(id)?;
    d.apply(Step::RemoveBlock { block: id })?;
    Ok(match d.doc.blocks().get(index) {
        Some(next) => Position::new(next.id(), 0),
        None => d.doc.end(),
    })
}

/// Joins the text block after `id` into it. A heading cannot hold line breaks, so
/// those of the joined text become spaces first.
fn join_into(d: &mut Draft<'_>, id: BlockId) -> Result<(), ModelError> {
    if !d.block_kind(id).allows_line_breaks() {
        let i = d.block_index(id)?;
        if let Some(next) = d.doc.blocks().get(i + 1) {
            let next_id = next.id();
            flatten_line_breaks(d, next_id)?;
        }
    }
    d.apply(Step::JoinBlocks { block: id })
}

/// Replaces every line break in a text block with a space of the same formatting.
fn flatten_line_breaks(d: &mut Draft<'_>, id: BlockId) -> Result<(), ModelError> {
    let Some(block) = d.doc.block(id) else {
        return Ok(());
    };
    let breaks = block.text().match_indices('\n').map(|(o, _)| o).collect();
    replace_characters(d, id, breaks, " ")
}

/// Puts `by` in the place of the one-byte characters at `offsets`, with their formatting.
/// `by` is one byte long too.
fn replace_characters(
    d: &mut Draft<'_>,
    id: BlockId,
    offsets: Vec<usize>,
    by: &str,
) -> Result<(), ModelError> {
    for o in offsets {
        let Some(block) = d.doc.block(id) else {
            return Ok(());
        };
        if block.text()[o..].starts_with(by) {
            continue;
        }
        let marks = block.marks_at(o);
        d.apply(Step::DeleteText {
            block: id,
            start: o,
            end: o + 1,
        })?;
        d.apply(Step::InsertText {
            at: Position::new(id, o),
            text: by.into(),
            runs: vec![Run::new(0, 1, marks)],
        })?;
    }
    Ok(())
}

/// Where text can go once the selection is deleted.
enum Cleared {
    /// In a block that was there.
    Text(Position),
    /// In an empty paragraph added for it, as only scene breaks and raw blocks were.
    New(Position),
}

impl Cleared {
    fn caret(self) -> Position {
        match self {
            Self::Text(caret) | Self::New(caret) => caret,
        }
    }
}

/// Deletes the selection to put something in its place.
fn clear_for_text(d: &mut Draft<'_>, sel: Selection) -> Result<Cleared, ModelError> {
    let (from, to) = d.doc.selection_range(sel)?;
    let is_atomic = |d: &Draft<'_>, pos: Position| !d.block_kind(pos.block).is_text();
    if from != to && is_atomic(d, from) && is_atomic(d, to) {
        // Neither end leaves a block for the text to go in.
        let index = d.block_index(from.block)?;
        let id = d.doc.new_block_id();
        d.apply(Step::InsertBlock {
            index,
            id,
            content: empty_paragraph(),
        })?;
        delete_selection(d, sel)?;
        return Ok(Cleared::New(Position::new(id, 0)));
    }
    let caret = delete_selection(d, sel)?;
    let text = ensure_text_block(d, caret)?;
    Ok(if text == caret {
        Cleared::Text(text)
    } else {
        Cleared::New(text)
    })
}

/// If the caret is on a scene break or raw block, adds an empty paragraph after it
/// and returns the caret there. Otherwise returns the caret unchanged.
fn ensure_text_block(d: &mut Draft<'_>, caret: Position) -> Result<Position, ModelError> {
    if d.block_kind(caret.block).is_text() {
        return Ok(caret);
    }
    let index = d.block_index(caret.block)? + 1;
    let id = d.doc.new_block_id();
    d.apply(Step::InsertBlock {
        index,
        id,
        content: empty_paragraph(),
    })?;
    Ok(Position::new(id, 0))
}

/// Splits the text block at the caret and returns the caret at the start of the
/// new block. Enter at the end of a heading starts a paragraph; other blocks carry
/// on as they are. With `enter`, Enter in an empty block quote paragraph leaves the
/// quote instead of adding another empty one.
fn split_at(d: &mut Draft<'_>, caret: Position, enter: bool) -> Result<Position, ModelError> {
    let block = d
        .doc
        .block(caret.block)
        .ok_or(ModelError::UnknownBlock(caret.block))?;
    let (kind, format, len) = (block.kind(), block.format().clone(), block.text().len());
    if enter && kind == BlockKind::BlockQuote && len == 0 {
        d.apply(Step::SetKind {
            block: caret.block,
            kind: BlockKind::Paragraph,
        })?;
        return Ok(caret);
    }
    let (new_kind, new_format) = match kind {
        BlockKind::Heading(_) if caret.offset == len => (BlockKind::Paragraph, Format::default()),
        _ => (kind, format),
    };
    let new_id = d.doc.new_block_id();
    d.apply(Step::SplitBlock {
        at: caret,
        new_id,
        kind: new_kind,
        format: new_format,
    })?;
    Ok(Position::new(new_id, 0))
}

fn toggle_mark(d: &mut Draft<'_>, sel: Selection, mark: MarkKind) -> Result<(), ModelError> {
    let segments = text_segments(d.doc, sel)?;
    let covers: Vec<Vec<Run>> = segments
        .iter()
        .map(|&(id, start, end)| {
            let block = d.doc.block(id).map(|b| b.content().clone());
            block.map_or_else(Vec::new, |b| full_cover(b.runs(), start, end))
        })
        .collect();
    let all_on = covers.iter().flatten().all(|run| mark.get(&run.marks));
    for ((id, start, end), mut cover) in segments.into_iter().zip(covers) {
        for run in &mut cover {
            mark.set(&mut run.marks, !all_on);
        }
        d.apply(Step::SetRuns {
            block: id,
            start,
            end,
            runs: cover,
        })?;
    }
    Ok(())
}

/// The runs over `start..end` with the gaps filled by unformatted runs, relative to
/// `start`, so that every character is in exactly one run.
fn full_cover(runs: &[Run], start: usize, end: usize) -> Vec<Run> {
    let mut out = Vec::new();
    let mut at = 0;
    for run in runs_in(runs, start, end) {
        if run.start > at {
            out.push(Run::new(at, run.start, Marks::none()));
        }
        at = run.end;
        out.push(run);
    }
    if at < end - start {
        out.push(Run::new(at, end - start, Marks::none()));
    }
    out
}

/// The non-empty pieces of text blocks inside the selection: (block, start, end).
fn text_segments(
    doc: &Document,
    sel: Selection,
) -> Result<Vec<(BlockId, usize, usize)>, ModelError> {
    let (from, to) = doc.selection_range(sel)?;
    Ok(blocks_in(doc, sel)?
        .iter()
        .filter(|b| b.kind().is_text())
        .map(|b| {
            let start = if b.id() == from.block { from.offset } else { 0 };
            let end = if b.id() == to.block {
                to.offset
            } else {
                b.text().len()
            };
            (b.id(), start, end)
        })
        .filter(|&(_, start, end)| start < end)
        .collect())
}

/// The text blocks the selection touches. One that ends at the start of a block has
/// not reached it: a triple click or Shift+Down selects a paragraph that way, and
/// only that paragraph looks selected.
fn text_blocks_in(doc: &Document, sel: Selection) -> Result<Vec<&Block>, ModelError> {
    let (from, to) = doc.selection_range(sel)?;
    Ok(blocks_in(doc, sel)?
        .iter()
        .filter(|b| b.kind().is_text())
        .filter(|b| b.id() == from.block || b.id() != to.block || to.offset > 0)
        .collect())
}

/// Whether the first line of a paragraph or quote without an indent of its own has none: in
/// a quote, if it is centred or to the right, and as in printed novels at a new start. The
/// editor view draws it so (Editor.svelte).
fn starts_flush(doc: &Document, block: &Block) -> bool {
    let before = doc.index_of(block.id()).and_then(|i| i.checked_sub(1));
    block.kind() == BlockKind::BlockQuote
        || matches!(block.align(), Align::Center | Align::Right)
        || before.is_none_or(|i| {
            let kind = doc.blocks()[i].kind();
            matches!(kind, BlockKind::Heading(_) | BlockKind::SceneBreak)
        })
}

fn text_block_ids(doc: &Document, sel: Selection) -> Result<Vec<BlockId>, ModelError> {
    Ok(text_blocks_in(doc, sel)?.iter().map(|b| b.id()).collect())
}

/// All blocks from the one the selection starts in to the one it ends in.
fn blocks_in(doc: &Document, sel: Selection) -> Result<&[Block], ModelError> {
    let (from, to) = doc.selection_range(sel)?;
    let fi = doc.index_of(from.block).unwrap_or(0);
    let ti = doc.index_of(to.block).unwrap_or(0);
    Ok(&doc.blocks()[fi..=ti])
}

/// The marks typed text gets at `pos`: those of the character before it, or at the
/// start of a block those of the first character. A link does not carry over, unless it goes
/// on after `pos`.
fn inherited_marks(doc: &Document, pos: Position) -> Marks {
    let Some(block) = doc.block(pos.block) else {
        return Marks::none();
    };
    let text = block.text();
    let at = text[..pos.offset.min(text.len())]
        .char_indices()
        .next_back()
        .map_or(0, |(i, _)| i);
    block.marks_at(at).with_link_of(&link_around(doc, pos, pos))
}

/// Where each link in some runs is. One can go on with other formatting.
fn link_ranges(runs: &[Run]) -> Vec<Range<usize>> {
    runs.chunk_by(|a, b| a.end == b.start && a.marks.same_link(&b.marks))
        .filter(|link| link[0].marks.is_link())
        .map(|link| link[0].start..link[link.len() - 1].end)
        .collect()
}

/// The link that goes on at both sides of `from..to`, if there is one.
fn link_around(doc: &Document, from: Position, to: Position) -> Marks {
    let block = doc.block(from.block).filter(|_| from.block == to.block);
    let Some(block) = block else {
        return Marks::none();
    };
    let links = link_ranges(block.runs());
    let around = links
        .iter()
        .find(|l| l.start < from.offset && to.offset < l.end);
    around.map_or_else(Marks::none, |l| block.marks_at(l.start))
}

/// Lets the text in a range of a block have the link of `to`, or none.
fn set_link(
    d: &mut Draft<'_>,
    block: BlockId,
    range: Range<usize>,
    to: &Marks,
) -> Result<(), ModelError> {
    let content = d.doc.block(block).ok_or(ModelError::UnknownBlock(block))?;
    let mut runs = full_cover(content.runs(), range.start, range.end);
    if runs.iter().all(|run| run.marks.same_link(to)) {
        return Ok(());
    }
    for run in &mut runs {
        run.marks = std::mem::take(&mut run.marks).with_link_of(to);
    }
    d.apply(Step::SetRuns {
        block,
        start: range.start,
        end: range.end,
        runs,
    })
}

/// Text from outside, such as the clipboard, as the model takes it: every kind of line
/// break is `\n`, also a page break and Word's vertical tab inside a paragraph, and control
/// characters and byte order marks, which nobody sees, are gone.
pub fn clean_text(text: &str) -> String {
    text.replace("\r\n", "\n")
        .chars()
        .filter_map(|c| match c {
            '\n' | '\t' => Some(c),
            '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}' => Some('\n'),
            // Word's hyphen that keeps a word on one line.
            '\u{1e}' => Some('-'),
            '\u{feff}' => None,
            _ if c.is_control() => None,
            _ => Some(c),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A group whose second transaction cannot apply. The public commands never
    /// record one; this stands in for a fault elsewhere.
    fn broken_group(ed: &Editor) -> Group {
        let block = ed.doc.blocks()[0].id();
        let caret = Selection::caret(Position::new(block, 0));
        let good = Transaction {
            steps: vec![Step::InsertText {
                at: Position::new(block, 0),
                text: "x".into(),
                runs: vec![],
            }],
            selection_before: caret,
            selection_after: caret,
        };
        let bad = Transaction {
            steps: vec![Step::RemoveBlock {
                block: BlockId(999),
            }],
            selection_before: caret,
            selection_after: caret,
        };
        Group {
            forward: vec![good.clone(), bad.clone()],
            inverse: vec![bad, good],
            kind: EditKind::Other,
            last_time: 0.0,
            open: false,
            awaits_text: false,
            kept_redo: Vec::new(),
            placeholder: None,
            used: Vec::new(),
        }
    }

    #[test]
    fn a_failing_undo_or_redo_changes_nothing_and_keeps_the_group() {
        let mut ed = Editor::new(
            Document::from_contents(vec![BlockContent::paragraph("ab").unwrap()]).unwrap(),
        );
        let before = ed.doc.blocks().to_vec();

        let group = broken_group(&ed);
        ed.redo.push(group.clone());
        assert_eq!(ed.redo(), Err(ModelError::UnknownBlock(BlockId(999))));
        assert_eq!(ed.doc.blocks(), &before[..]);
        assert_eq!(ed.redo.len(), 1);
        assert!(ed.undo.is_empty());
        assert_eq!(ed.take_changes(), Changes::default());

        ed.undo.push(group);
        assert_eq!(ed.undo(), Err(ModelError::UnknownBlock(BlockId(999))));
        assert_eq!(ed.doc.blocks(), &before[..]);
        assert_eq!(ed.undo.len(), 1);
        assert_eq!(ed.take_changes(), Changes::default());
    }
}
