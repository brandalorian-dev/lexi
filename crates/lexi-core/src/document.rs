//! The document: an ordered list of blocks with unique ids.

use std::cmp::Ordering;
use std::collections::HashMap;

use crate::block::{Block, BlockContent, BlockId};
use crate::error::ModelError;
use crate::metadata::Metadata;
use crate::position::{Position, Selection};
use crate::style::Style;

/// An open document.
///
/// A document always holds at least one block, every block id is unique, and every
/// block obeys the rules checked by [`BlockContent::validate`]. Ids are handed out
/// by the document and never reused within it.
#[derive(Clone, Debug)]
pub struct Document {
    pub(crate) blocks: Vec<Block>,
    /// Block id → index in `blocks`.
    pub(crate) index: HashMap<BlockId, usize>,
    pub(crate) next_id: u64,
    pub(crate) style: Style,
    pub(crate) metadata: Metadata,
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

impl Document {
    /// A document with one empty paragraph.
    pub fn new() -> Self {
        Self::from_contents(vec![empty_paragraph()])
            .unwrap_or_else(|_| unreachable!("one empty paragraph is a valid document"))
    }

    /// A document made of these blocks, in order, with fresh ids.
    pub fn from_contents(contents: Vec<BlockContent>) -> Result<Self, ModelError> {
        if contents.is_empty() {
            return Err(ModelError::EmptyDocument);
        }
        let mut doc = Self {
            blocks: Vec::with_capacity(contents.len()),
            index: HashMap::with_capacity(contents.len()),
            next_id: 1,
            style: Style::default(),
            metadata: Metadata::default(),
        };
        for content in contents {
            content.validate()?;
            let id = doc.new_block_id();
            doc.index.insert(id, doc.blocks.len());
            doc.blocks.push(Block::new(id, content));
        }
        Ok(doc)
    }

    /// The style of the file (ADR-0012).
    pub fn style(&self) -> &Style {
        &self.style
    }

    /// What the file says about itself (ADR-0018).
    pub fn metadata(&self) -> &Metadata {
        &self.metadata
    }

    /// The blocks in order.
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    pub fn len(&self) -> usize {
        self.blocks.len()
    }

    /// Always false: a document holds at least one block.
    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    pub fn block(&self, id: BlockId) -> Option<&Block> {
        self.index.get(&id).map(|&i| &self.blocks[i])
    }

    /// The index of a block in document order.
    pub fn index_of(&self, id: BlockId) -> Option<usize> {
        self.index.get(&id).copied()
    }

    /// The caret position before the first character of the document.
    pub fn start(&self) -> Position {
        Position::new(self.blocks[0].id(), 0)
    }

    /// The caret position after the last character of the document.
    pub fn end(&self) -> Position {
        let last = &self.blocks[self.blocks.len() - 1];
        Position::new(last.id(), last.end_offset())
    }

    /// Checks that a position names a block in this document and a valid offset in it.
    ///
    /// Scene breaks and raw blocks are atomic: the only position in one is offset 0,
    /// and a caret there stands for the whole block. A selection that starts or ends
    /// there includes the block.
    pub fn check_position(&self, pos: Position) -> Result<(), ModelError> {
        let block = self
            .block(pos.block)
            .ok_or(ModelError::UnknownBlock(pos.block))?;
        if !block.kind().is_text() && pos.offset != 0 {
            return Err(ModelError::InsideAtomicBlock(pos.block));
        }
        block.content().check_offset(pos.offset)
    }

    pub fn check_selection(&self, sel: Selection) -> Result<(), ModelError> {
        self.check_position(sel.anchor)?;
        self.check_position(sel.head)
    }

    /// Compares two positions in document order.
    pub fn cmp_positions(&self, a: Position, b: Position) -> Result<Ordering, ModelError> {
        self.check_position(a)?;
        self.check_position(b)?;
        let ia = self.index[&a.block];
        let ib = self.index[&b.block];
        Ok(ia.cmp(&ib).then(a.offset.cmp(&b.offset)))
    }

    /// The two ends of a selection in document order: (start, end).
    pub fn selection_range(&self, sel: Selection) -> Result<(Position, Position), ModelError> {
        Ok(match self.cmp_positions(sel.anchor, sel.head)? {
            Ordering::Greater => (sel.head, sel.anchor),
            _ => (sel.anchor, sel.head),
        })
    }

    /// True when both documents hold the same blocks in the same order, whatever
    /// their ids. Two documents read from the same text compare equal this way.
    pub fn same_content(&self, other: &Document) -> bool {
        self.blocks.len() == other.blocks.len()
            && self
                .blocks
                .iter()
                .zip(&other.blocks)
                .all(|(a, b)| a.content() == b.content())
    }

    /// The contents of all blocks in order, without ids.
    pub fn contents(&self) -> Vec<BlockContent> {
        self.blocks.iter().map(|b| b.content().clone()).collect()
    }

    /// Checks every rule of the model. Documents are kept valid by construction;
    /// this exists for tests, which call it after every change.
    pub fn check_invariants(&self) -> Result<(), ModelError> {
        if self.blocks.is_empty() {
            return Err(ModelError::EmptyDocument);
        }
        // With one index entry per block, and each entry pointing back at its own
        // block, no two blocks can share an id.
        if self.index.len() != self.blocks.len() {
            return Err(ModelError::IndexMismatch);
        }
        for (i, block) in self.blocks.iter().enumerate() {
            if self.index.get(&block.id()) != Some(&i) || block.id().0 >= self.next_id {
                return Err(ModelError::IndexMismatch);
            }
            block.content().validate()?;
        }
        Ok(())
    }

    /// A block id that has never been used in this document, for a new block.
    ///
    /// # Panics
    ///
    /// After [`BlockId::MAX`] ids, which no editing session comes near.
    pub fn new_block_id(&mut self) -> BlockId {
        let id = BlockId(self.next_id);
        assert!(id <= BlockId::MAX, "block ids are used up");
        self.next_id += 1;
        id
    }
}

pub(crate) fn empty_paragraph() -> BlockContent {
    BlockContent::paragraph("").unwrap_or_else(|_| unreachable!("empty text is valid"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::BlockKind;

    fn sample() -> Document {
        Document::from_contents(vec![
            BlockContent::heading(1, "Chapter One").unwrap(),
            BlockContent::paragraph("It was a dark night.").unwrap(),
            BlockContent::scene_break(),
            BlockContent::paragraph("Morning.").unwrap(),
        ])
        .unwrap()
    }

    #[test]
    fn new_document_is_one_empty_paragraph() {
        let doc = Document::new();
        assert_eq!(doc.len(), 1);
        assert_eq!(doc.blocks()[0].kind(), BlockKind::Paragraph);
        assert_eq!(doc.blocks()[0].text(), "");
        assert_eq!(doc.start(), doc.end());
        doc.check_invariants().unwrap();
    }

    #[test]
    fn empty_document_is_refused() {
        assert_eq!(
            Document::from_contents(vec![]).unwrap_err(),
            ModelError::EmptyDocument
        );
    }

    #[test]
    fn ids_are_unique_and_indexed() {
        let doc = sample();
        doc.check_invariants().unwrap();
        for (i, block) in doc.blocks().iter().enumerate() {
            assert_eq!(doc.index_of(block.id()), Some(i));
            assert_eq!(doc.block(block.id()), Some(block));
        }
        assert_eq!(doc.block(BlockId(999)), None);
    }

    #[test]
    fn positions_are_checked() {
        let doc = sample();
        let para = doc.blocks()[1].id();
        assert!(doc.check_position(Position::new(para, 0)).is_ok());
        assert!(doc.check_position(Position::new(para, 20)).is_ok());
        assert!(doc.check_position(Position::new(para, 21)).is_err());
        assert_eq!(
            doc.check_position(Position::new(BlockId(999), 0)),
            Err(ModelError::UnknownBlock(BlockId(999)))
        );
    }

    #[test]
    fn positions_compare_in_document_order() {
        let doc = sample();
        let h = doc.blocks()[0].id();
        let p = doc.blocks()[1].id();
        let a = Position::new(h, 5);
        let b = Position::new(p, 0);
        let c = Position::new(p, 3);
        assert_eq!(doc.cmp_positions(a, b), Ok(Ordering::Less));
        assert_eq!(doc.cmp_positions(c, b), Ok(Ordering::Greater));
        assert_eq!(doc.cmp_positions(b, b), Ok(Ordering::Equal));
    }

    #[test]
    fn backward_selection_is_ordered() {
        let doc = sample();
        let p = doc.blocks()[1].id();
        let sel = Selection::new(Position::new(p, 10), Position::new(p, 2));
        assert!(!sel.is_collapsed());
        assert_eq!(
            doc.selection_range(sel),
            Ok((Position::new(p, 2), Position::new(p, 10)))
        );
    }

    #[test]
    fn start_and_end_span_the_document() {
        let doc = sample();
        assert_eq!(doc.start(), Position::new(doc.blocks()[0].id(), 0));
        assert_eq!(doc.end(), Position::new(doc.blocks()[3].id(), 8));
    }

    #[test]
    fn same_content_ignores_ids() {
        let a = sample();
        let b = Document::from_contents(a.contents()).unwrap();
        assert!(a.same_content(&b));
        let c = Document::new();
        assert!(!a.same_content(&c));
    }
}
