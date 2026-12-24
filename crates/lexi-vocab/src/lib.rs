//! Vocabulary packs: word libraries organized by topic (ADR-0015). An author writes a
//! folder of YAML files; [`folder::read`] checks it and turns it into a [`Pack`], which
//! is kept as one file. Lexi reads only that file.
//!
//! The bundled dictionary comes later in M8.

pub mod folder;
pub mod pack;
pub mod source;
mod yaml;

pub use pack::{Group, Pack, PackError, Topic, Word};

/// Something wrong in the files of a pack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// The file or folder, from the top of the pack, with `/` on every system.
    pub file: String,
    /// Counted from 1. `None` if the problem is not in one line.
    pub line: Option<usize>,
    pub severity: Severity,
    /// What is wrong and what to do, for the author.
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    /// The pack cannot be built.
    Error,
    /// Probably a mistake, but the pack can be built.
    Warning,
}

impl Problem {
    #[must_use]
    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }
}
