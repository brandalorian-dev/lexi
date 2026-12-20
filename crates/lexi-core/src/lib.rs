//! Lexi's editor engine: the document model, edits as invertible transactions,
//! undo and redo, and the Markdown dialect (ADR-0004).
//!
//! This crate must stay free of file, thread and network access so that it builds
//! both natively and for `wasm32-unknown-unknown`.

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
