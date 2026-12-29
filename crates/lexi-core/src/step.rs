//! Edits as invertible steps, and the mapping of positions through them
//! (M1_PLAN section 3.2).
//!
//! Every change to a document is made of steps. Applying a step either changes the
//! document and returns the step that undoes it, or fails and leaves the document as
//! it was. Every step also says how positions move, so a selection or a bookmark
//! can follow the text it pointed at.

use crate::block::{Block, BlockContent, BlockId, BlockKind};
use crate::document::Document;
use crate::error::ModelError;
use crate::format::Format;
use crate::marks::{Run, normalize_runs};
use crate::metadata::Metadata;
use crate::position::Position;
use crate::style::Style;

/// One invertible change to a document.
///
/// Offsets are UTF-8 byte offsets on character boundaries. Text steps work on
/// paragraphs, headings and block quotes only: raw blocks are never edited.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Inserts `text` at `at`. `runs` give the inserted text's formatting, with
    /// offsets relative to the start of `text`.
    InsertText {
        at: Position,
        text: String,
        runs: Vec<Run>,
    },
    /// Deletes the text between `start` and `end` in one block.
    DeleteText {
        block: BlockId,
        start: usize,
        end: usize,
    },
    /// Sets the formatting of the text between `start` and `end` to exactly `runs`
    /// (offsets relative to `start`). Text in the range outside every run loses
    /// its formatting.
    SetRuns {
        block: BlockId,
        start: usize,
        end: usize,
        runs: Vec<Run>,
    },
    /// Splits a block at `at`. The text after `at` moves into a new block with id
    /// `new_id`, kind `kind` and format `format`, placed right after.
    SplitBlock {
        at: Position,
        new_id: BlockId,
        kind: BlockKind,
        format: Format,
    },
    /// Appends the next block's text to `block` and removes the next block. The
    /// joined block keeps `block`'s kind and format.
    JoinBlocks { block: BlockId },
    /// Changes a text block into another kind of text block. One with settings that the new
    /// kind cannot have must lose them first.
    SetKind { block: BlockId, kind: BlockKind },
    /// Changes a text block's format.
    SetFormat { block: BlockId, format: Format },
    /// Inserts a block so that it ends up at `index`.
    InsertBlock {
        index: usize,
        id: BlockId,
        content: BlockContent,
    },
    /// Removes a block. The last remaining block cannot be removed.
    RemoveBlock { block: BlockId },
    /// Sets the style of the file.
    SetStyle { style: Style },
    /// Sets what the file says about itself.
    SetMetadata { metadata: Metadata },
}

/// Which way a position goes when text is inserted, or a block split, exactly
/// where it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bias {
    /// Stay before the inserted text (or at the end of the first half of a split).
    Before,
    /// Move after the inserted text (or to the start of the second half).
    After,
}

/// How one applied step moved positions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepMap {
    /// Nothing moved.
    Identity,
    Insert {
        block: BlockId,
        at: usize,
        len: usize,
    },
    Delete {
        block: BlockId,
        start: usize,
        end: usize,
    },
    Split {
        block: BlockId,
        at: usize,
        new_block: BlockId,
    },
    Join {
        first: BlockId,
        second: BlockId,
        first_len: usize,
    },
    /// A block was removed; positions in it move to `to`.
    Remove { block: BlockId, to: Position },
}

impl StepMap {
    /// Where `pos`, a position before the step, is after it.
    pub fn map(&self, pos: Position, bias: Bias) -> Position {
        match *self {
            Self::Insert { block, at, len }
                if pos.block == block
                    && (pos.offset > at || (pos.offset == at && bias == Bias::After)) =>
            {
                Position::new(block, pos.offset + len)
            }
            Self::Delete { block, start, end } if pos.block == block && pos.offset > start => {
                let offset = if pos.offset <= end {
                    start
                } else {
                    pos.offset - (end - start)
                };
                Position::new(block, offset)
            }
            Self::Split {
                block,
                at,
                new_block,
            } if pos.block == block
                && (pos.offset > at || (pos.offset == at && bias == Bias::After)) =>
            {
                Position::new(new_block, pos.offset - at)
            }
            Self::Join {
                first,
                second,
                first_len,
            } if pos.block == second => Position::new(first, first_len + pos.offset),
            Self::Remove { block, to } if pos.block == block => to,
            _ => pos,
        }
    }
}

/// How a sequence of applied steps moved positions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mapping(pub Vec<StepMap>);

impl Mapping {
    /// Where `pos`, a position before the steps, is after all of them.
    pub fn map(&self, pos: Position, bias: Bias) -> Position {
        self.0.iter().fold(pos, |p, m| m.map(p, bias))
    }
}

impl Document {
    /// Applies one step. On success, returns the step that undoes it and how it
    /// moved positions. On failure, the document is unchanged.
    pub fn apply_step(&mut self, step: &Step) -> Result<(Step, StepMap), ModelError> {
        match step {
            Step::InsertText { at, text, runs } => self.insert_text(*at, text, runs),
            Step::DeleteText { block, start, end } => self.delete_text(*block, *start, *end),
            Step::SetRuns {
                block,
                start,
                end,
                runs,
            } => self.set_runs(*block, *start, *end, runs),
            Step::SplitBlock {
                at,
                new_id,
                kind,
                format,
            } => self.split_block(*at, *new_id, *kind, format.clone()),
            Step::JoinBlocks { block } => self.join_blocks(*block),
            Step::SetKind { block, kind } => self.set_kind(*block, *kind),
            Step::SetFormat { block, format } => self.set_block_format(*block, format.clone()),
            Step::InsertBlock { index, id, content } => {
                self.insert_block(*index, *id, content.clone())
            }
            Step::RemoveBlock { block } => self.remove_block(*block),
            Step::SetStyle { style } => {
                let style = std::mem::replace(&mut self.style, style.clone());
                Ok((Step::SetStyle { style }, StepMap::Identity))
            }
            Step::SetMetadata { metadata } => {
                let metadata = std::mem::replace(&mut self.metadata, metadata.clone());
                Ok((Step::SetMetadata { metadata }, StepMap::Identity))
            }
        }
    }

    fn insert_text(
        &mut self,
        at: Position,
        text: &str,
        runs: &[Run],
    ) -> Result<(Step, StepMap), ModelError> {
        let i = self.text_block_index(at.block)?;
        let old = &self.blocks[i].content;
        old.check_offset(at.offset)?;
        let inserted = normalize_runs(runs.to_vec(), text.len())?;
        for run in &inserted {
            for offset in [run.start, run.end] {
                if !text.is_char_boundary(offset) {
                    return Err(ModelError::NotCharBoundary(offset));
                }
            }
        }

        let o = at.offset;
        let len = text.len();
        let mut new_text = String::with_capacity(old.text.len() + len);
        new_text.push_str(&old.text[..o]);
        new_text.push_str(text);
        new_text.push_str(&old.text[o..]);
        let mut new_runs = open_gap(&old.runs, o, len);
        new_runs.extend(shifted(&inserted, o));
        let content = rebuild(old, new_text, new_runs)?;

        self.blocks[i].content = content;
        Ok((
            Step::DeleteText {
                block: at.block,
                start: o,
                end: o + len,
            },
            StepMap::Insert {
                block: at.block,
                at: o,
                len,
            },
        ))
    }

    fn delete_text(
        &mut self,
        block: BlockId,
        start: usize,
        end: usize,
    ) -> Result<(Step, StepMap), ModelError> {
        let i = self.text_block_index(block)?;
        let old = &self.blocks[i].content;
        check_range(old, start, end)?;

        let deleted = old.text[start..end].to_owned();
        let deleted_runs = runs_in(&old.runs, start, end);
        let mut new_text = String::with_capacity(old.text.len() - deleted.len());
        new_text.push_str(&old.text[..start]);
        new_text.push_str(&old.text[end..]);
        let content = rebuild(old, new_text, cut(&old.runs, start, end))?;

        self.blocks[i].content = content;
        Ok((
            Step::InsertText {
                at: Position::new(block, start),
                text: deleted,
                runs: deleted_runs,
            },
            StepMap::Delete { block, start, end },
        ))
    }

    fn set_runs(
        &mut self,
        block: BlockId,
        start: usize,
        end: usize,
        runs: &[Run],
    ) -> Result<(Step, StepMap), ModelError> {
        let i = self.text_block_index(block)?;
        let old = &self.blocks[i].content;
        check_range(old, start, end)?;
        let wanted = normalize_runs(runs.to_vec(), end - start)?;

        let previous = runs_in(&old.runs, start, end);
        let mut new_runs = clear(&old.runs, start, end);
        new_runs.extend(shifted(&wanted, start));
        let content = rebuild(old, old.text.clone(), new_runs)?;

        self.blocks[i].content = content;
        Ok((
            Step::SetRuns {
                block,
                start,
                end,
                runs: previous,
            },
            StepMap::Identity,
        ))
    }

    fn split_block(
        &mut self,
        at: Position,
        new_id: BlockId,
        kind: BlockKind,
        format: Format,
    ) -> Result<(Step, StepMap), ModelError> {
        let i = self.text_block_index(at.block)?;
        if !kind.is_text() {
            return Err(ModelError::NotTextKind(kind));
        }
        self.check_id_free(new_id)?;
        let old = &self.blocks[i].content;
        old.check_offset(at.offset)?;

        let o = at.offset;
        let len = old.text.len();
        let head = BlockContent {
            kind: old.kind,
            format: old.format.clone(),
            text: old.text[..o].to_owned(),
            runs: runs_in(&old.runs, 0, o),
        };
        let tail = BlockContent {
            kind,
            format,
            text: old.text[o..].to_owned(),
            runs: runs_in(&old.runs, o, len),
        };
        head.validate()?;
        tail.validate()?;

        self.blocks[i].content = head;
        self.insert_at(i + 1, Block::new(new_id, tail));
        Ok((
            Step::JoinBlocks { block: at.block },
            StepMap::Split {
                block: at.block,
                at: o,
                new_block: new_id,
            },
        ))
    }

    fn join_blocks(&mut self, block: BlockId) -> Result<(Step, StepMap), ModelError> {
        let i = self.text_block_index(block)?;
        let next = self
            .blocks
            .get(i + 1)
            .ok_or(ModelError::NoNextBlock(block))?;
        if !next.content.kind.is_text() {
            return Err(ModelError::NotTextBlock(next.id));
        }
        let first = &self.blocks[i].content;
        let second = &next.content;
        let first_len = first.text.len();

        let mut text = first.text.clone();
        text.push_str(&second.text);
        let mut runs = first.runs.clone();
        runs.extend(shifted(&second.runs, first_len));
        let joined = rebuild(first, text, runs)?;

        let inverse = Step::SplitBlock {
            at: Position::new(block, first_len),
            new_id: next.id,
            kind: second.kind,
            format: second.format.clone(),
        };
        let map = StepMap::Join {
            first: block,
            second: next.id,
            first_len,
        };
        self.blocks[i].content = joined;
        self.remove_at(i + 1);
        Ok((inverse, map))
    }

    fn set_kind(&mut self, block: BlockId, kind: BlockKind) -> Result<(Step, StepMap), ModelError> {
        let i = self.text_block_index(block)?;
        if !kind.is_text() {
            return Err(ModelError::NotTextKind(kind));
        }
        let old = &self.blocks[i].content;
        let previous = old.kind;
        let content = BlockContent {
            kind,
            ..old.clone()
        };
        content.validate()?;

        self.blocks[i].content = content;
        Ok((
            Step::SetKind {
                block,
                kind: previous,
            },
            StepMap::Identity,
        ))
    }

    fn set_block_format(
        &mut self,
        block: BlockId,
        format: Format,
    ) -> Result<(Step, StepMap), ModelError> {
        let i = self.text_block_index(block)?;
        let content = &mut self.blocks[i].content;
        let previous = content.format.clone();
        content.set_format(format)?;
        Ok((
            Step::SetFormat {
                block,
                format: previous,
            },
            StepMap::Identity,
        ))
    }

    fn insert_block(
        &mut self,
        index: usize,
        id: BlockId,
        content: BlockContent,
    ) -> Result<(Step, StepMap), ModelError> {
        if index > self.blocks.len() {
            return Err(ModelError::BlockIndexOutOfRange {
                index,
                len: self.blocks.len(),
            });
        }
        self.check_id_free(id)?;
        content.validate()?;

        self.insert_at(index, Block::new(id, content));
        Ok((Step::RemoveBlock { block: id }, StepMap::Identity))
    }

    fn remove_block(&mut self, block: BlockId) -> Result<(Step, StepMap), ModelError> {
        let i = self.block_index(block)?;
        if self.blocks.len() == 1 {
            return Err(ModelError::LastBlock);
        }
        let to = self.landing_after_removal(i);
        let removed = self.remove_at(i);
        Ok((
            Step::InsertBlock {
                index: i,
                id: block,
                content: removed.content,
            },
            StepMap::Remove { block, to },
        ))
    }

    // Helpers for the steps above.

    /// Where positions inside block `i` go when it is removed: the start of the
    /// next text block, else the end of the previous text block, so the caret can
    /// still type. Only when no other text block is left do they go to the
    /// neighbouring block, whatever its kind.
    fn landing_after_removal(&self, i: usize) -> Position {
        let start_of = |b: &Block| Position::new(b.id, 0);
        let end_of = |b: &Block| Position::new(b.id, b.end_offset());
        let is_text = |b: &&Block| b.content.kind.is_text();
        self.blocks[i + 1..]
            .iter()
            .find(is_text)
            .map(start_of)
            .or_else(|| self.blocks[..i].iter().rev().find(is_text).map(end_of))
            .unwrap_or_else(|| match self.blocks.get(i + 1) {
                Some(next) => start_of(next),
                None => end_of(&self.blocks[i - 1]),
            })
    }

    fn block_index(&self, id: BlockId) -> Result<usize, ModelError> {
        self.index_of(id).ok_or(ModelError::UnknownBlock(id))
    }

    fn text_block_index(&self, id: BlockId) -> Result<usize, ModelError> {
        let i = self.block_index(id)?;
        if self.blocks[i].content.kind.is_text() {
            Ok(i)
        } else {
            Err(ModelError::NotTextBlock(id))
        }
    }

    /// A step may bring back a block id that was handed out before (when it undoes
    /// a removal), but never one that is in use, nor one it did not hand out.
    /// Ids from [`Document::new_block_id`] are the only new ids, so the id counter
    /// cannot be pushed past [`BlockId::MAX`] by a step.
    fn check_id_free(&self, id: BlockId) -> Result<(), ModelError> {
        if id.0 >= self.next_id {
            Err(ModelError::IdNotIssued(id))
        } else if self.index.contains_key(&id) {
            Err(ModelError::IdInUse(id))
        } else {
            Ok(())
        }
    }

    fn insert_at(&mut self, i: usize, block: Block) {
        self.blocks.insert(i, block);
        self.reindex_from(i);
    }

    fn remove_at(&mut self, i: usize) -> Block {
        let block = self.blocks.remove(i);
        self.index.remove(&block.id);
        self.reindex_from(i);
        block
    }

    fn reindex_from(&mut self, from: usize) {
        for (j, block) in self.blocks.iter().enumerate().skip(from) {
            self.index.insert(block.id, j);
        }
    }
}

/// Checks that `start..end` is a valid range of the block's text.
pub(crate) fn check_range(
    content: &BlockContent,
    start: usize,
    end: usize,
) -> Result<(), ModelError> {
    content.check_offset(start)?;
    content.check_offset(end)?;
    if start > end {
        return Err(ModelError::BackwardRange { start, end });
    }
    Ok(())
}

/// The same block with new text and runs, brought into canonical form and checked.
fn rebuild(old: &BlockContent, text: String, runs: Vec<Run>) -> Result<BlockContent, ModelError> {
    let runs = normalize_runs(runs, text.len())?;
    let content = BlockContent {
        kind: old.kind,
        format: old.format.clone(),
        text,
        runs,
    };
    content.validate()?;
    Ok(content)
}

/// The runs over `start..end`, clipped to it, with offsets relative to `start`.
pub(crate) fn runs_in(runs: &[Run], start: usize, end: usize) -> Vec<Run> {
    runs.iter()
        .filter_map(|r| {
            let s = r.start.max(start);
            let e = r.end.min(end);
            (s < e).then(|| Run::new(s - start, e - start, r.marks.clone()))
        })
        .collect()
}

/// The runs with `start..end` left unformatted.
fn clear(runs: &[Run], start: usize, end: usize) -> Vec<Run> {
    let mut out = Vec::with_capacity(runs.len() + 1);
    for r in runs {
        if r.start < start {
            out.push(Run::new(r.start, r.end.min(start), r.marks.clone()));
        }
        if r.end > end {
            out.push(Run::new(r.start.max(end), r.end, r.marks.clone()));
        }
    }
    out
}

/// The runs after removing the text `start..end`.
fn cut(runs: &[Run], start: usize, end: usize) -> Vec<Run> {
    let len = end - start;
    let mut out = clear(runs, start, end);
    for r in &mut out {
        if r.start >= end {
            r.start -= len;
            r.end -= len;
        }
    }
    out
}

/// The runs after inserting `len` bytes of unformatted text at `at`.
fn open_gap(runs: &[Run], at: usize, len: usize) -> Vec<Run> {
    let mut out = Vec::with_capacity(runs.len() + 1);
    for r in runs {
        if r.end <= at {
            out.push(r.clone());
        } else if r.start >= at {
            out.push(Run::new(r.start + len, r.end + len, r.marks.clone()));
        } else {
            out.push(Run::new(r.start, at, r.marks.clone()));
            out.push(Run::new(at + len, r.end + len, r.marks.clone()));
        }
    }
    out
}

/// The runs moved right by `by`.
fn shifted(runs: &[Run], by: usize) -> impl Iterator<Item = Run> + '_ {
    runs.iter()
        .map(move |r| Run::new(r.start + by, r.end + by, r.marks.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::Align;
    use crate::marks::Marks;

    fn doc() -> Document {
        Document::from_contents(vec![
            BlockContent::heading(1, "Title").unwrap(),
            BlockContent::paragraph("plain bold plain")
                .unwrap()
                .with_runs(vec![Run::new(6, 10, Marks::bold())])
                .unwrap(),
            BlockContent::scene_break(),
            BlockContent::paragraph("one\ntwo").unwrap(),
        ])
        .unwrap()
    }

    fn id(doc: &Document, i: usize) -> BlockId {
        doc.blocks()[i].id()
    }

    /// Applies a step, checks the model, then checks that the inverse restores the
    /// document exactly. Leaves the step applied and returns its map.
    fn apply_and_check(doc: &mut Document, step: Step) -> StepMap {
        let before = doc.blocks().to_vec();
        let (inverse, map) = doc.apply_step(&step).unwrap();
        doc.check_invariants().unwrap();
        let after = doc.blocks().to_vec();
        let (again, _) = doc.apply_step(&inverse).unwrap();
        assert_eq!(doc.blocks(), &before[..], "inverse of {step:?}");
        doc.apply_step(&again).unwrap();
        assert_eq!(
            doc.blocks(),
            &after[..],
            "inverse of the inverse of {step:?}"
        );
        map
    }

    #[test]
    fn typing_inside_a_bold_run_with_bold_merges() {
        let mut d = doc();
        let p = id(&d, 1);
        apply_and_check(
            &mut d,
            Step::InsertText {
                at: Position::new(p, 8),
                text: "XY".into(),
                runs: vec![Run::new(0, 2, Marks::bold())],
            },
        );
        let block = d.block(p).unwrap();
        assert_eq!(block.text(), "plain boXYld plain");
        assert_eq!(block.runs(), &[Run::new(6, 12, Marks::bold())]);
    }

    #[test]
    fn typing_plain_text_inside_a_bold_run_splits_it() {
        let mut d = doc();
        let p = id(&d, 1);
        apply_and_check(
            &mut d,
            Step::InsertText {
                at: Position::new(p, 8),
                text: "x".into(),
                runs: vec![],
            },
        );
        assert_eq!(
            d.block(p).unwrap().runs(),
            &[
                Run::new(6, 8, Marks::bold()),
                Run::new(9, 11, Marks::bold())
            ]
        );
    }

    #[test]
    fn deleting_across_a_run_keeps_the_rest() {
        let mut d = doc();
        let p = id(&d, 1);
        apply_and_check(
            &mut d,
            Step::DeleteText {
                block: p,
                start: 3,
                end: 8,
            },
        );
        let block = d.block(p).unwrap();
        assert_eq!(block.text(), "plald plain");
        assert_eq!(block.runs(), &[Run::new(3, 5, Marks::bold())]);
    }

    #[test]
    fn deleting_inside_a_character_fails() {
        let mut d = Document::from_contents(vec![BlockContent::paragraph("né").unwrap()]).unwrap();
        let p = id(&d, 0);
        let before = d.blocks().to_vec();
        let err = d.apply_step(&Step::DeleteText {
            block: p,
            start: 0,
            end: 2,
        });
        assert_eq!(err, Err(ModelError::NotCharBoundary(2)));
        assert_eq!(d.blocks(), &before[..]);
    }

    #[test]
    fn set_runs_replaces_formatting_in_range() {
        let mut d = doc();
        let p = id(&d, 1);
        apply_and_check(
            &mut d,
            Step::SetRuns {
                block: p,
                start: 0,
                end: 8,
                runs: vec![Run::new(0, 5, Marks::italic())],
            },
        );
        assert_eq!(
            d.block(p).unwrap().runs(),
            &[
                Run::new(0, 5, Marks::italic()),
                Run::new(8, 10, Marks::bold())
            ]
        );
    }

    #[test]
    fn split_and_join_keep_kinds_and_formatting() {
        let mut d = doc();
        let h = id(&d, 0);
        let new_id = d.new_block_id();
        apply_and_check(
            &mut d,
            Step::SplitBlock {
                at: Position::new(h, 5),
                new_id,
                kind: BlockKind::Paragraph,
                format: Align::Center.into(),
            },
        );
        assert_eq!(d.len(), 5);
        let tail = d.block(new_id).unwrap();
        assert_eq!(tail.kind(), BlockKind::Paragraph);
        assert_eq!(tail.align(), Align::Center);
        assert_eq!(tail.text(), "");

        let p = id(&d, 2);
        let second = d.new_block_id();
        apply_and_check(
            &mut d,
            Step::SplitBlock {
                at: Position::new(p, 8),
                new_id: second,
                kind: BlockKind::Paragraph,
                format: Format::default(),
            },
        );
        assert_eq!(d.block(p).unwrap().runs(), &[Run::new(6, 8, Marks::bold())]);
        assert_eq!(
            d.block(second).unwrap().runs(),
            &[Run::new(0, 2, Marks::bold())]
        );

        apply_and_check(&mut d, Step::JoinBlocks { block: p });
        assert_eq!(d.block(p).unwrap().text(), "plain bold plain");
        assert_eq!(
            d.block(p).unwrap().runs(),
            &[Run::new(6, 10, Marks::bold())]
        );
    }

    #[test]
    fn rules_are_kept() {
        let mut d = doc();
        let before = d.blocks().to_vec();
        let (h, p, sb, last) = (id(&d, 0), id(&d, 1), id(&d, 2), id(&d, 3));
        let cases = [
            // A heading cannot hold the line break of the paragraph it would absorb.
            (
                Step::SetKind {
                    block: last,
                    kind: BlockKind::Heading(2),
                },
                ModelError::BadCharacter('\n'),
            ),
            // Scene breaks hold no text and cannot be joined.
            (
                Step::InsertText {
                    at: Position::new(sb, 0),
                    text: "x".into(),
                    runs: vec![],
                },
                ModelError::NotTextBlock(sb),
            ),
            (Step::JoinBlocks { block: p }, ModelError::NotTextBlock(sb)),
            (
                Step::JoinBlocks { block: last },
                ModelError::NoNextBlock(last),
            ),
            (
                Step::SplitBlock {
                    at: Position::new(h, 0),
                    new_id: p,
                    kind: BlockKind::Paragraph,
                    format: Format::default(),
                },
                ModelError::IdInUse(p),
            ),
            (
                Step::SetKind {
                    block: p,
                    kind: BlockKind::Raw,
                },
                ModelError::NotTextKind(BlockKind::Raw),
            ),
            (
                Step::DeleteText {
                    block: p,
                    start: 4,
                    end: 2,
                },
                ModelError::BackwardRange { start: 4, end: 2 },
            ),
        ];
        for (step, expected) in cases {
            assert_eq!(d.apply_step(&step), Err(expected), "{step:?}");
            assert_eq!(d.blocks(), &before[..], "{step:?} changed the document");
        }
    }

    #[test]
    fn only_ids_the_document_handed_out_are_accepted() {
        let mut d = doc();
        let before = d.blocks().to_vec();
        let first = id(&d, 0);
        for bad in [BlockId(u64::MAX), BlockId::MAX, BlockId(1_000)] {
            let insert = Step::InsertBlock {
                index: 0,
                id: bad,
                content: BlockContent::scene_break(),
            };
            assert_eq!(d.apply_step(&insert), Err(ModelError::IdNotIssued(bad)));
            let split = Step::SplitBlock {
                at: Position::new(first, 0),
                new_id: bad,
                kind: BlockKind::Paragraph,
                format: Format::default(),
            };
            assert_eq!(d.apply_step(&split), Err(ModelError::IdNotIssued(bad)));
        }
        assert_eq!(d.blocks(), &before[..]);
        d.check_invariants().unwrap();

        // An id handed out earlier and no longer in use comes back, as undo needs.
        let removed = id(&d, 2);
        let (inverse, _) = d.apply_step(&Step::RemoveBlock { block: removed }).unwrap();
        d.apply_step(&inverse).unwrap();
        assert_eq!(d.blocks(), &before[..]);
    }

    #[test]
    fn positions_in_a_removed_block_land_in_a_text_block() {
        // [P, scene break, Q]: removing P sends the caret past the scene break to Q.
        let mut d = Document::from_contents(vec![
            BlockContent::paragraph("P").unwrap(),
            BlockContent::scene_break(),
            BlockContent::paragraph("Q").unwrap(),
        ])
        .unwrap();
        let (p, q) = (id(&d, 0), id(&d, 2));
        let (_, map) = d.apply_step(&Step::RemoveBlock { block: p }).unwrap();
        assert_eq!(
            map.map(Position::new(p, 1), Bias::After),
            Position::new(q, 0)
        );

        // [Q, raw, scene break, R]: removing R, with no text block after it, goes
        // back to the end of Q.
        let mut d = Document::from_contents(vec![
            BlockContent::paragraph("Q").unwrap(),
            BlockContent::raw("- item").unwrap(),
            BlockContent::scene_break(),
            BlockContent::paragraph("R").unwrap(),
        ])
        .unwrap();
        let (q, r) = (id(&d, 0), id(&d, 3));
        let (_, map) = d.apply_step(&Step::RemoveBlock { block: r }).unwrap();
        assert_eq!(
            map.map(Position::new(r, 0), Bias::After),
            Position::new(q, 1)
        );

        // With no text block left, the neighbouring block is all there is.
        let mut d = Document::from_contents(vec![
            BlockContent::paragraph("P").unwrap(),
            BlockContent::scene_break(),
        ])
        .unwrap();
        let (p, sb) = (id(&d, 0), id(&d, 1));
        let (_, map) = d.apply_step(&Step::RemoveBlock { block: p }).unwrap();
        assert_eq!(
            map.map(Position::new(p, 0), Bias::After),
            Position::new(sb, 0)
        );
    }

    #[test]
    fn the_last_block_cannot_be_removed() {
        let mut d = Document::new();
        let only = id(&d, 0);
        assert_eq!(
            d.apply_step(&Step::RemoveBlock { block: only }),
            Err(ModelError::LastBlock)
        );
    }

    #[test]
    fn insert_and_remove_blocks() {
        let mut d = doc();
        let new_id = d.new_block_id();
        apply_and_check(
            &mut d,
            Step::InsertBlock {
                index: 4,
                id: new_id,
                content: BlockContent::raw("| a | b |").unwrap(),
            },
        );
        assert_eq!(d.index_of(new_id), Some(4));
        let sb = id(&d, 2);
        let map = apply_and_check(&mut d, Step::RemoveBlock { block: sb });
        assert_eq!(
            map,
            StepMap::Remove {
                block: sb,
                to: Position::new(id(&d, 2), 0)
            }
        );
        let map = apply_and_check(&mut d, Step::RemoveBlock { block: new_id });
        let last = id(&d, d.len() - 1);
        assert_eq!(
            map,
            StepMap::Remove {
                block: new_id,
                to: Position::new(last, d.block(last).unwrap().text().len())
            }
        );
    }

    #[test]
    fn positions_follow_the_text() {
        let a = BlockId(1);
        let b = BlockId(2);
        let pos = |block, offset| Position::new(block, offset);

        let insert = StepMap::Insert {
            block: a,
            at: 3,
            len: 2,
        };
        assert_eq!(insert.map(pos(a, 2), Bias::After), pos(a, 2));
        assert_eq!(insert.map(pos(a, 3), Bias::Before), pos(a, 3));
        assert_eq!(insert.map(pos(a, 3), Bias::After), pos(a, 5));
        assert_eq!(insert.map(pos(a, 4), Bias::Before), pos(a, 6));
        assert_eq!(insert.map(pos(b, 4), Bias::After), pos(b, 4));

        let delete = StepMap::Delete {
            block: a,
            start: 2,
            end: 5,
        };
        assert_eq!(delete.map(pos(a, 2), Bias::After), pos(a, 2));
        assert_eq!(delete.map(pos(a, 4), Bias::After), pos(a, 2));
        assert_eq!(delete.map(pos(a, 5), Bias::After), pos(a, 2));
        assert_eq!(delete.map(pos(a, 7), Bias::After), pos(a, 4));

        let split = StepMap::Split {
            block: a,
            at: 3,
            new_block: b,
        };
        assert_eq!(split.map(pos(a, 3), Bias::Before), pos(a, 3));
        assert_eq!(split.map(pos(a, 3), Bias::After), pos(b, 0));
        assert_eq!(split.map(pos(a, 5), Bias::Before), pos(b, 2));

        let join = StepMap::Join {
            first: a,
            second: b,
            first_len: 4,
        };
        assert_eq!(join.map(pos(b, 1), Bias::After), pos(a, 5));
        assert_eq!(join.map(pos(a, 1), Bias::After), pos(a, 1));

        let mapping = Mapping(vec![insert, join]);
        assert_eq!(mapping.map(pos(b, 0), Bias::After), pos(a, 4));
        assert_eq!(mapping.map(pos(a, 4), Bias::After), pos(a, 6));
    }
}
