//! Errors raised when a document or block would break the model's rules.

use std::fmt;
use std::ops::Range;

use crate::block::{BlockId, BlockKind};

/// A rule of the document model that a requested value would break.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelError {
    /// A document must hold at least one block.
    EmptyDocument,
    /// The document's id index does not match its blocks: two blocks share an id,
    /// or an id was not handed out by the document (an internal fault).
    IndexMismatch,
    /// No block with this id is in the document.
    UnknownBlock(BlockId),
    /// Heading levels run from 1 to 6.
    BadHeadingLevel(u8),
    /// Only paragraphs, headings and block quotes can be aligned.
    AlignNotAllowed,
    /// Only paragraphs and block quotes have settings of their own.
    SettingsNotAllowed,
    /// Scene breaks hold no text.
    TextNotAllowed,
    /// A raw block's source is empty or only whitespace.
    BlankRaw,
    /// A carriage return, or a line break where none is allowed (headings).
    BadCharacter(char),
    /// An offset falls inside a multi-byte character.
    NotCharBoundary(usize),
    /// A position inside a scene break or raw block other than offset 0: those
    /// blocks are atomic.
    InsideAtomicBlock(BlockId),
    /// An offset is past the end of the block's text.
    OffsetOutOfRange { offset: usize, len: usize },
    /// A run extends past the end of the block's text.
    RunOutOfRange {
        start: usize,
        end: usize,
        len: usize,
    },
    /// Two runs cover the same text.
    OverlappingRuns {
        first: Range<usize>,
        second: Range<usize>,
    },
    /// Raw and scene-break blocks carry no inline formatting.
    RunsNotAllowed,
    /// A text step was aimed at a scene break or a raw block.
    NotTextBlock(BlockId),
    /// A block can only be split into, or changed into, a text kind.
    NotTextKind(BlockKind),
    /// There is no block after this one to join.
    NoNextBlock(BlockId),
    /// A block id the document did not hand out with `new_block_id`.
    IdNotIssued(BlockId),
    /// A new block was given an id that another block already has.
    IdInUse(BlockId),
    /// A block index is past the end of the document.
    BlockIndexOutOfRange { index: usize, len: usize },
    /// The last block of a document cannot be removed.
    LastBlock,
    /// A range ends before it starts.
    BackwardRange { start: usize, end: usize },
    /// The stored runs are not in canonical form (an internal fault).
    RunsNotCanonical,
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDocument => write!(f, "a document needs at least one block"),
            Self::IndexMismatch => write!(f, "block ids do not match the document's index"),
            Self::UnknownBlock(id) => write!(f, "no block with id {id}"),
            Self::BadHeadingLevel(level) => {
                write!(f, "heading level {level} is not between 1 and 6")
            }
            Self::AlignNotAllowed => write!(f, "only text blocks can be aligned"),
            Self::SettingsNotAllowed => {
                write!(
                    f,
                    "only paragraphs and block quotes have settings of their own"
                )
            }
            Self::TextNotAllowed => write!(f, "a scene break holds no text"),
            Self::BlankRaw => write!(f, "a raw block needs source text"),
            Self::BadCharacter(c) => write!(f, "character {c:?} is not allowed here"),
            Self::NotCharBoundary(offset) => {
                write!(f, "offset {offset} is inside a character")
            }
            Self::InsideAtomicBlock(id) => {
                write!(
                    f,
                    "block {id} is atomic: the only position in it is offset 0"
                )
            }
            Self::OffsetOutOfRange { offset, len } => {
                write!(f, "offset {offset} is past the end of the text ({len})")
            }
            Self::RunOutOfRange { start, end, len } => {
                write!(f, "run {start}..{end} does not fit text of length {len}")
            }
            Self::OverlappingRuns { first, second } => {
                write!(f, "runs {first:?} and {second:?} overlap")
            }
            Self::RunsNotAllowed => write!(f, "this block carries no inline formatting"),
            Self::NotTextBlock(id) => write!(f, "block {id} holds no editable text"),
            Self::NotTextKind(kind) => write!(f, "{kind:?} is not a text block kind"),
            Self::NoNextBlock(id) => write!(f, "no block follows {id}"),
            Self::IdNotIssued(id) => write!(f, "block id {id} was not handed out by this document"),
            Self::IdInUse(id) => write!(f, "block id {id} is already in use"),
            Self::BlockIndexOutOfRange { index, len } => {
                write!(f, "block index {index} is past the end ({len} blocks)")
            }
            Self::LastBlock => write!(f, "the last block cannot be removed"),
            Self::BackwardRange { start, end } => {
                write!(f, "range {start}..{end} ends before it starts")
            }
            Self::RunsNotCanonical => write!(f, "runs are not in canonical form"),
        }
    }
}

impl std::error::Error for ModelError {}
