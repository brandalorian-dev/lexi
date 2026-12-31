//! Lexi's editor engine: the document model, edits as invertible transactions,
//! undo and redo, and the Markdown dialect (ADR-0004).
//!
//! This crate must stay free of file, thread and network access so that it builds
//! both natively and for `wasm32-unknown-unknown`.
//!
//! # Model
//!
//! A [`Document`] is a flat list of [`Block`]s, each with a stable [`BlockId`]. A
//! block has a [`BlockKind`], a [`Format`], its text as one string, and a sorted
//! list of formatting [`Run`]s carrying [`Marks`]. Offsets are UTF-8 byte offsets on
//! character boundaries; the WebAssembly binding converts them for the webview.
//!
//! Every change is a [`Transaction`] of [`Step`]s. Applying one returns its inverse,
//! which undoes it exactly, and a [`Mapping`] that moves positions along with the
//! text. An [`Editor`] turns the user's commands into transactions and keeps the
//! undo history.
//!
//! The model holds every state the editor passes through while the user types,
//! including some that Markdown cannot store: a trailing space before the next
//! word, a line break at the end of a paragraph. Saving
//! reduces a document to its *saved form* first (M1_PLAN section 3.5), and the
//! Markdown round-trip guarantees are stated against that form.
//!
//! # Markdown
//!
//! The [`markdown`] module reads and writes the Lexi Markdown dialect (ADR-0010),
//! with the file's [`Style`] in its YAML header (ADR-0012) and the [`Format`] of a
//! paragraph in a comment before it (ADR-0016).

mod block;
mod document;
mod editor;
mod error;
pub mod find;
mod format;
pub mod keywords;
pub mod markdown;
mod marks;
pub mod metadata;
mod position;
mod relink;
mod rework;
mod step;
pub mod style;
mod transaction;
mod typing;
pub mod words;
pub mod yaml;

pub use block::{Align, Block, BlockContent, BlockId, BlockKind};
pub use document::Document;
pub use editor::{
    Changes, Coverage, Editor, GROUP_PAUSE_MS, HISTORY_LIMIT, LinkAt, MarkKind, ParagraphState,
    SelectionState, clean_text,
};
pub use error::ModelError;
pub use format::{Format, ParagraphSetting};
pub use marks::{Marks, Run, Web, normalize_runs};
pub use metadata::Metadata;
pub use position::{Position, Selection};
pub use relink::{Relink, link_name};
pub use rework::{LinkWords, Rework, follow_header};
pub use step::{Bias, Mapping, Step, StepMap};
pub use style::Style;
pub use transaction::{Applied, Transaction};

/// The version of this crate, shown by the CLI and the app.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_set() {
        assert!(!super::version().is_empty());
    }
}
