//! The Lexi Markdown dialect (ADR-0010): reading a file into a [`Document`] and
//! writing a document back.
//!
//! Reading also returns a [`Source`]: the exact text of every block as read, the
//! blank lines between blocks, the YAML header, the byte order mark and the line
//! ending. Writing uses it to give back exactly what was read wherever nothing was
//! edited, so opening and saving a file changes nothing.
//!
//! Blocks that were edited, or are new, are written in Lexi's form after being
//! reduced to their [saved form](saved_form).

mod header;
mod links;
mod metadata;
mod raw;
mod read;
mod rework;
mod saved;
mod title;
mod write;

use std::collections::HashMap;

use crate::block::{BlockContent, BlockId};
use crate::document::Document;
use crate::metadata::Metadata;
use crate::relink::Relink;
use crate::style::Style;

pub use header::{HeaderProblem, HeaderStyle, with_yaml_style, yaml_style};
pub use links::{
    TextLink, differs_in_links, links, same_but_title, with_links, with_moment, with_targets,
};
pub use metadata::{
    HeaderMetadata, with_yaml_metadata, with_yaml_name_kinds, with_yaml_relationships,
    yaml_metadata, yaml_name_kinds, yaml_relationships,
};
pub use raw::RawKind;
pub(crate) use rework::raw_with_rework;
pub use rework::{mentions, taken_back, with_rework};
pub use saved::{link_target_is_writable, saved_form};
pub use title::{
    metadata_of, title_of, unread_links, unread_moment, with_metadata, with_title,
    yaml_unread_moment,
};

/// A Markdown file read into a document.
#[derive(Clone, Debug)]
pub struct MarkdownFile {
    pub document: Document,
    pub source: Source,
}

/// What reading kept besides the document (see the module documentation).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Source {
    bom: bool,
    crlf: bool,
    header: Option<String>,
    header_style: HeaderStyle,
    header_metadata: HeaderMetadata,
    /// The title the file has got since it was read, or that it has none any more.
    title: Option<Option<String>>,
    groups: Vec<Group>,
    /// The blank text after the last group.
    trailing: String,
    /// The group that starts with each block.
    starts: HashMap<BlockId, usize>,
    /// For each paragraph of a block quote: its group and its part in it.
    parts: HashMap<BlockId, (usize, usize)>,
}

/// Blocks read from one piece of source: usually one block, a whole block quote,
/// or a block with its format comment.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Group {
    /// The blank text between the previous group (or the header, or the start of
    /// the file) and this one.
    gap: String,
    /// The exact source of the group, without the line breaks that end it.
    text: String,
    blocks: Vec<(BlockId, BlockContent)>,
    /// For a block quote, one entry per block: the text between the previous
    /// part (or the start of the group) and this one, such as `\n>\n`, and the
    /// part's own source, `>` markers and format comment included. Empty for
    /// other groups.
    parts: Vec<(String, String)>,
}

impl Source {
    /// The YAML header, including its `---` lines, exactly as read. Line breaks
    /// are `\n`.
    pub fn header(&self) -> Option<&str> {
        self.header.as_deref()
    }

    /// What the header says about the style.
    pub fn header_style(&self) -> &HeaderStyle {
        &self.header_style
    }

    /// What the header says about the file.
    pub fn header_metadata(&self) -> &HeaderMetadata {
        &self.header_metadata
    }

    /// Whether [`write()`] can put `metadata` in the header. If not, the header would stay as
    /// it was read.
    pub fn check_metadata(&self, metadata: &Metadata) -> Result<(), HeaderProblem> {
        self.with_metadata(self.header(), metadata).map(|_| ())
    }

    /// `header`, which came from this file, with `metadata` in it.
    fn with_metadata(
        &self,
        header: Option<&str>,
        metadata: &Metadata,
    ) -> Result<Option<String>, HeaderProblem> {
        if self.header_metadata.metadata == *metadata {
            return Ok(header.map(str::to_owned));
        }
        header::with_inner(header, |inner| metadata::changed(inner, metadata))
    }

    /// Whether [`write()`] can put `style` in the header. If not, the header would stay
    /// as it was read.
    pub fn check_style(&self, style: &Style) -> Result<(), HeaderProblem> {
        header::with_style(self.header(), &self.header_style, style).map(|_| ())
    }

    /// Takes over a title that was changed in the file, from the text `before` to `after`,
    /// so that writing keeps it.
    pub fn follow_title(&mut self, before: &str, after: &str) {
        let title = title_of(after);
        if title != title_of(before) {
            self.title = Some(title);
        }
    }

    /// Lets the links in what was read follow, as [`with_links`] did in the file. The document
    /// follows by [`Editor::follow_links`](crate::Editor::follow_links).
    pub fn follow_links(&mut self, to: &Relink) {
        if to.is_empty() {
            return;
        }
        let mut metadata = self.header_metadata.metadata.clone();
        if to.metadata(&mut metadata) > 0
            && let Ok(header) = self.with_metadata(self.header(), &metadata)
        {
            self.header = header;
            self.header_metadata.metadata = metadata;
        }
        let change = |text: &str| with_targets(text, |target| to.target(target)).0;
        for group in &mut self.groups {
            let mut changed = false;
            for (_, content) in &mut group.blocks {
                changed |= to.content(content);
            }
            if !changed {
                continue;
            }
            if group.parts.is_empty() {
                group.text = change(&group.text);
                continue;
            }
            // The text of a block quote is that of its parts, and what comes after them.
            let len: usize = group.parts.iter().map(|(b, t)| b.len() + t.len()).sum();
            let rest = group.text.get(len..).unwrap_or("").to_owned();
            group.text.clear();
            for (before, text) in &mut group.parts {
                *text = change(text);
                group.text.push_str(before);
                group.text.push_str(text);
            }
            group.text.push_str(&rest);
        }
    }

    /// The same for a document whose blocks have these ids, in their order. `from` are those
    /// of the document that was read with it.
    #[must_use]
    pub fn with_ids(mut self, from: &Document, ids: &[BlockId]) -> Self {
        let from = from.blocks().iter().map(|b| b.id());
        let ids: HashMap<BlockId, BlockId> = from.zip(ids.iter().copied()).collect();
        let new = |id: BlockId| ids.get(&id).copied().unwrap_or(id);
        for group in &mut self.groups {
            for (id, _) in &mut group.blocks {
                *id = new(*id);
            }
        }
        self.starts = self
            .starts
            .into_iter()
            .map(|(id, i)| (new(id), i))
            .collect();
        self.parts = self.parts.into_iter().map(|(id, i)| (new(id), i)).collect();
        self
    }

    /// The same file details (header, byte order mark, line ending) without the
    /// source of any block, so that writing puts every block in Lexi's form.
    pub fn without_blocks(&self) -> Source {
        Source {
            bom: self.bom,
            crlf: self.crlf,
            header: self.header.clone(),
            header_style: self.header_style.clone(),
            header_metadata: self.header_metadata.clone(),
            title: self.title.clone(),
            ..Source::default()
        }
    }
}

/// Reads Markdown. Any text can be read; reading never fails.
pub fn read(text: &str) -> MarkdownFile {
    read::read(text)
}

/// Reads the source of raw blocks that were taken out of their file. `None` if it is
/// something else.
///
/// A footnote (`[^1]`) or reference link (`[text][ref]`) is one only if the text also
/// defines it. The definition may have stayed behind, so the source counts as raw if it
/// is so with every label in it defined.
pub fn read_raw(source: &str) -> Option<Vec<BlockContent>> {
    raw::read_source(source)
}

/// Writes a document as Markdown. Blocks unchanged since `source` was read are
/// written exactly as read; the others are written in Lexi's form. Pass
/// `&Source::default()` for a document that was not read from a file.
pub fn write(doc: &Document, source: &Source) -> String {
    write::write(doc, source)
}
