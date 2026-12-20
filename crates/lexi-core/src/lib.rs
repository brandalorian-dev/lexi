//! Lexi's editor engine: the document model, edits as invertible transactions,
//! undo and redo, and the Markdown dialect (ADR-0004).
//!
//! This crate must stay free of file, thread and network access so that it builds
//! both natively and for `wasm32-unknown-unknown`.
//!
//! # Model
//!
//! A [`Document`] is a flat list of [`Block`]s, each with a stable [`BlockId`]. A
//! block has a [`BlockKind`], an [`Align`]ment, its text as one string, and a sorted
//! list of formatting [`Run`]s carrying [`Marks`]. Offsets are UTF-8 byte offsets on
//! character boundaries; the WebAssembly binding converts them for the webview.
//!
//! The model holds every state the editor passes through while the user types,
//! including some that Markdown cannot store: an empty paragraph, a trailing
//! space before the next word, a line break at the end of a paragraph. Saving
//! reduces a document to its *saved form* first (M1_PLAN section 3.5), and the
//! Markdown round-trip guarantees are stated against that form.

mod block;
mod document;
mod error;
mod marks;
mod position;

pub use block::{Align, Block, BlockContent, BlockId, BlockKind};
pub use document::Document;
pub use error::ModelError;
pub use marks::{Marks, Run, normalize_runs};
pub use position::{Position, Selection};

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
