//! Errors raised when a document or block would break the model's rules.

use std::fmt;
use std::ops::Range;

use crate::block::BlockId;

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
    /// Scene breaks hold no text.
    TextNotAllowed,
    /// A raw block's source is empty or only whitespace.
    BlankRaw,
    /// A carriage return, or a line break where none is allowed (headings).
    BadCharacter(char),
    /// An offset falls inside a multi-byte character.
    NotCharBoundary(usize),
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
            Self::TextNotAllowed => write!(f, "a scene break holds no text"),
            Self::BlankRaw => write!(f, "a raw block needs source text"),
            Self::BadCharacter(c) => write!(f, "character {c:?} is not allowed here"),
            Self::NotCharBoundary(offset) => {
                write!(f, "offset {offset} is inside a character")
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
            Self::RunsNotCanonical => write!(f, "runs are not in canonical form"),
        }
    }
}

impl std::error::Error for ModelError {}
