//! Blocks: the paragraphs, headings, block quotes, scene breaks and raw blocks a
//! document is made of.

use std::fmt;

use crate::error::ModelError;
use crate::format::Format;
use crate::marks::{Marks, Run, normalize_runs, runs_are_canonical};

/// A block's identity within one document. It stays the same while the block is
/// edited, so the editor view can redraw only the blocks that changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlockId(pub u64);

impl BlockId {
    /// The largest block id: 2^53 − 1, the largest integer JavaScript numbers
    /// hold exactly, because the editor view receives ids as numbers. Documents
    /// refuse larger ids, so counting up from a valid id never overflows.
    pub const MAX: BlockId = BlockId((1 << 53) - 1);
}

impl fmt::Display for BlockId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{}", self.0)
    }
}

/// What a block is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlockKind {
    Paragraph,
    /// A heading of level 1 to 6.
    Heading(u8),
    /// One paragraph of a block quote. A quote of several paragraphs is several
    /// `BlockQuote` blocks in a row.
    BlockQuote,
    SceneBreak,
    /// Markdown the editor cannot edit (a list, a table, a code block, an image…).
    /// Its text is the source, kept exactly and written back unchanged.
    Raw,
}

impl BlockKind {
    /// True for the kinds whose text the user edits and formats.
    pub fn is_text(self) -> bool {
        matches!(self, Self::Paragraph | Self::Heading(_) | Self::BlockQuote)
    }

    /// True for the kinds whose text may contain a line break (`'\n'`).
    pub fn allows_line_breaks(self) -> bool {
        matches!(self, Self::Paragraph | Self::BlockQuote | Self::Raw)
    }

    /// True for the kinds that can have settings of their own besides the alignment.
    pub fn allows_settings(self) -> bool {
        matches!(self, Self::Paragraph | Self::BlockQuote)
    }
}

/// Paragraph alignment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

impl Align {
    pub const ALL: [Self; 4] = [Self::Left, Self::Center, Self::Right, Self::Justify];

    pub fn name(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Center => "center",
            Self::Right => "right",
            Self::Justify => "justify",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.name() == name)
    }
}

/// Everything about a block except its id.
///
/// Values are always valid: every constructor and setter checks the model's rules.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BlockContent {
    pub(crate) kind: BlockKind,
    pub(crate) format: Format,
    pub(crate) text: String,
    pub(crate) runs: Vec<Run>,
}

impl BlockContent {
    /// A block of the given kind with plain text.
    pub fn new(kind: BlockKind, text: impl Into<String>) -> Result<Self, ModelError> {
        let content = Self {
            kind,
            format: Format::default(),
            text: text.into(),
            runs: Vec::new(),
        };
        content.validate()?;
        Ok(content)
    }

    pub fn paragraph(text: impl Into<String>) -> Result<Self, ModelError> {
        Self::new(BlockKind::Paragraph, text)
    }

    pub fn heading(level: u8, text: impl Into<String>) -> Result<Self, ModelError> {
        Self::new(BlockKind::Heading(level), text)
    }

    pub fn quote(text: impl Into<String>) -> Result<Self, ModelError> {
        Self::new(BlockKind::BlockQuote, text)
    }

    pub fn scene_break() -> Self {
        Self {
            kind: BlockKind::SceneBreak,
            format: Format::default(),
            text: String::new(),
            runs: Vec::new(),
        }
    }

    /// A raw block. Raw blocks only come from reading Markdown, so their source
    /// is never empty or blank.
    pub fn raw(source: impl Into<String>) -> Result<Self, ModelError> {
        Self::new(BlockKind::Raw, source)
    }

    /// The same block with these runs, brought into canonical form.
    pub fn with_runs(mut self, runs: Vec<Run>) -> Result<Self, ModelError> {
        self.set_runs(runs)?;
        Ok(self)
    }

    /// The same block with this alignment.
    pub fn with_align(self, align: Align) -> Result<Self, ModelError> {
        let format = self.format.clone().with_align(align);
        self.with_format(format)
    }

    /// The same block with this format.
    pub fn with_format(mut self, format: Format) -> Result<Self, ModelError> {
        self.set_format(format)?;
        Ok(self)
    }

    pub fn kind(&self) -> BlockKind {
        self.kind
    }

    pub fn align(&self) -> Align {
        self.format.align
    }

    pub fn format(&self) -> &Format {
        &self.format
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// The formatted runs, sorted, non-overlapping and merged. Text outside every
    /// run has no marks.
    pub fn runs(&self) -> &[Run] {
        &self.runs
    }

    /// The marks of the character that starts at `offset`. At or past the end of
    /// the text there is no character, and the result is empty.
    pub fn marks_at(&self, offset: usize) -> Marks {
        self.runs
            .iter()
            .find(|r| r.start <= offset && offset < r.end)
            .map(|r| r.marks.clone())
            .unwrap_or_default()
    }

    /// Checks that `offset` is a valid caret offset in this block's text.
    pub fn check_offset(&self, offset: usize) -> Result<(), ModelError> {
        if offset > self.text.len() {
            return Err(ModelError::OffsetOutOfRange {
                offset,
                len: self.text.len(),
            });
        }
        if !self.text.is_char_boundary(offset) {
            return Err(ModelError::NotCharBoundary(offset));
        }
        Ok(())
    }

    /// Replaces the runs, bringing them into canonical form.
    pub fn set_runs(&mut self, runs: Vec<Run>) -> Result<(), ModelError> {
        if !self.kind.is_text() && runs.iter().any(|r| r.start != r.end && !r.marks.is_empty()) {
            return Err(ModelError::RunsNotAllowed);
        }
        let runs = normalize_runs(runs, self.text.len())?;
        for run in &runs {
            self.check_offset(run.start)?;
            self.check_offset(run.end)?;
        }
        self.runs = runs;
        Ok(())
    }

    /// Changes the format. Only text blocks can be aligned other than left, and of those
    /// a heading has no settings.
    pub fn set_format(&mut self, format: Format) -> Result<(), ModelError> {
        check_format(self.kind, &format)?;
        self.format = format;
        Ok(())
    }

    /// Checks every rule of the model for this block.
    pub fn validate(&self) -> Result<(), ModelError> {
        if let BlockKind::Heading(level) = self.kind
            && !(1..=6).contains(&level)
        {
            return Err(ModelError::BadHeadingLevel(level));
        }
        match self.kind {
            BlockKind::SceneBreak if !self.text.is_empty() => {
                return Err(ModelError::TextNotAllowed);
            }
            BlockKind::Raw if self.text.trim().is_empty() => {
                return Err(ModelError::BlankRaw);
            }
            BlockKind::Raw => {}
            kind => {
                if let Some(c) = self
                    .text
                    .chars()
                    .find(|&c| c == '\r' || (c == '\n' && !kind.allows_line_breaks()))
                {
                    return Err(ModelError::BadCharacter(c));
                }
            }
        }
        check_format(self.kind, &self.format)?;
        if !self.kind.is_text() && !self.runs.is_empty() {
            return Err(ModelError::RunsNotAllowed);
        }
        if !runs_are_canonical(&self.runs, self.text.len()) {
            return Err(ModelError::RunsNotCanonical);
        }
        for run in &self.runs {
            self.check_offset(run.start)?;
            self.check_offset(run.end)?;
        }
        Ok(())
    }
}

fn check_format(kind: BlockKind, format: &Format) -> Result<(), ModelError> {
    if format.align != Align::Left && !kind.is_text() {
        return Err(ModelError::AlignNotAllowed);
    }
    if format.has_settings() && !kind.allows_settings() {
        return Err(ModelError::SettingsNotAllowed);
    }
    Ok(())
}

/// A block in a document: an id plus its content.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Block {
    pub(crate) id: BlockId,
    pub(crate) content: BlockContent,
}

impl Block {
    pub(crate) fn new(id: BlockId, content: BlockContent) -> Self {
        Self { id, content }
    }

    pub fn id(&self) -> BlockId {
        self.id
    }

    pub fn content(&self) -> &BlockContent {
        &self.content
    }

    pub fn kind(&self) -> BlockKind {
        self.content.kind
    }

    pub fn align(&self) -> Align {
        self.content.align()
    }

    pub fn format(&self) -> &Format {
        &self.content.format
    }

    pub fn text(&self) -> &str {
        &self.content.text
    }

    pub fn runs(&self) -> &[Run] {
        &self.content.runs
    }

    pub fn marks_at(&self, offset: usize) -> Marks {
        self.content.marks_at(offset)
    }

    /// The caret offset at the end of this block: the end of the text in a text
    /// block, and 0 in a scene break or raw block, which are atomic.
    pub fn end_offset(&self) -> usize {
        if self.content.kind.is_text() {
            self.content.text.len()
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heading_levels_are_checked() {
        assert!(BlockContent::heading(1, "One").is_ok());
        assert!(BlockContent::heading(6, "Six").is_ok());
        assert_eq!(
            BlockContent::heading(0, "Zero"),
            Err(ModelError::BadHeadingLevel(0))
        );
        assert_eq!(
            BlockContent::heading(7, "Seven"),
            Err(ModelError::BadHeadingLevel(7))
        );
    }

    #[test]
    fn line_breaks_only_where_allowed() {
        assert!(BlockContent::paragraph("one\ntwo").is_ok());
        assert!(BlockContent::quote("one\ntwo").is_ok());
        assert_eq!(
            BlockContent::heading(2, "one\ntwo"),
            Err(ModelError::BadCharacter('\n'))
        );
        assert_eq!(
            BlockContent::paragraph("one\r\ntwo"),
            Err(ModelError::BadCharacter('\r'))
        );
    }

    #[test]
    fn raw_blocks_keep_any_source() {
        assert_eq!(BlockContent::raw(""), Err(ModelError::BlankRaw));
        assert_eq!(BlockContent::raw(" \n\t"), Err(ModelError::BlankRaw));
        let raw = BlockContent::raw("- one\r\n- two\n").unwrap();
        assert_eq!(raw.text(), "- one\r\n- two\n");
        assert!(raw.validate().is_ok());
        assert_eq!(
            raw.clone().with_runs(vec![Run::new(0, 1, Marks::bold())]),
            Err(ModelError::RunsNotAllowed)
        );
        assert_eq!(
            raw.with_align(Align::Center),
            Err(ModelError::AlignNotAllowed)
        );
    }

    #[test]
    fn scene_breaks_hold_nothing() {
        assert_eq!(
            BlockContent::new(BlockKind::SceneBreak, "x"),
            Err(ModelError::TextNotAllowed)
        );
        assert!(BlockContent::scene_break().validate().is_ok());
    }

    #[test]
    fn runs_must_fall_on_character_boundaries() {
        // "é" is two bytes in UTF-8.
        let block = BlockContent::paragraph("café au lait").unwrap();
        assert_eq!(
            block.clone().with_runs(vec![Run::new(0, 4, Marks::bold())]),
            Err(ModelError::NotCharBoundary(4))
        );
        let bold = block
            .with_runs(vec![Run::new(0, 5, Marks::bold())])
            .unwrap();
        assert_eq!(bold.runs(), &[Run::new(0, 5, Marks::bold())]);
    }

    #[test]
    fn marks_at_reads_the_character_after_the_offset() {
        let block = BlockContent::paragraph("plain bold")
            .unwrap()
            .with_runs(vec![Run::new(6, 10, Marks::bold())])
            .unwrap();
        assert_eq!(block.marks_at(5), Marks::none());
        assert_eq!(block.marks_at(6), Marks::bold());
        assert_eq!(block.marks_at(9), Marks::bold());
        assert_eq!(block.marks_at(10), Marks::none());
    }

    #[test]
    fn offsets_are_checked() {
        let block = BlockContent::paragraph("né").unwrap();
        assert!(block.check_offset(0).is_ok());
        assert!(block.check_offset(1).is_ok());
        assert_eq!(block.check_offset(2), Err(ModelError::NotCharBoundary(2)));
        assert!(block.check_offset(3).is_ok());
        assert_eq!(
            block.check_offset(4),
            Err(ModelError::OffsetOutOfRange { offset: 4, len: 3 })
        );
    }

    #[test]
    fn text_blocks_can_be_aligned() {
        for content in [
            BlockContent::paragraph("p").unwrap(),
            BlockContent::heading(1, "h").unwrap(),
            BlockContent::quote("q").unwrap(),
        ] {
            assert_eq!(
                content.with_align(Align::Center).unwrap().align(),
                Align::Center
            );
        }
        assert_eq!(
            BlockContent::scene_break().with_align(Align::Right),
            Err(ModelError::AlignNotAllowed)
        );
    }

    #[test]
    fn paragraphs_and_quotes_have_settings() {
        let format = Format::parse("right; left-indent: 1in").unwrap();
        for (content, allowed) in [
            (BlockContent::paragraph("p").unwrap(), true),
            (BlockContent::quote("q").unwrap(), true),
            (BlockContent::heading(1, "h").unwrap(), false),
        ] {
            let result = content
                .with_format(format.clone())
                .map(|c| c.format().clone());
            let expected = allowed.then(|| format.clone());
            assert_eq!(result, expected.ok_or(ModelError::SettingsNotAllowed));
        }
    }
}
