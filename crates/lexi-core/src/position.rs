//! Positions in a document and the selection between two of them.

use crate::block::BlockId;

/// A caret position: a block and a UTF-8 byte offset into its text, on a
/// character boundary. Offset 0 is before the first character.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Position {
    pub block: BlockId,
    pub offset: usize,
}

impl Position {
    pub fn new(block: BlockId, offset: usize) -> Self {
        Self { block, offset }
    }
}

/// A selection: where it started (`anchor`) and where it ends now (`head`, the
/// caret). When both are equal the selection is collapsed to a caret.
///
/// The head may come before the anchor, when the user selected backwards. Use
/// [`Document::selection_range`](crate::Document::selection_range) for the two ends
/// in document order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Selection {
    pub anchor: Position,
    pub head: Position,
}

impl Selection {
    pub fn new(anchor: Position, head: Position) -> Self {
        Self { anchor, head }
    }

    /// A caret at `pos`, with nothing selected.
    pub fn caret(pos: Position) -> Self {
        Self {
            anchor: pos,
            head: pos,
        }
    }

    pub fn is_collapsed(&self) -> bool {
        self.anchor == self.head
    }
}
