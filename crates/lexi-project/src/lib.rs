//! Lexi project folders: the on-disk format, ordering, the index, the file watcher,
//! snapshots and project-wide search (PROJECT_PLAN 4.4, ADR-0014). So far it creates,
//! opens and reads projects ([`project`]), creates, renames, moves, archives and deletes
//! what is in them ([`operations`]), knows what the files say about themselves and where
//! their links lead ([`index`]), and reads and writes single files ([`file`]).

pub mod details;
pub mod file;
pub mod index;
pub mod mentions;
pub mod name_kinds;
pub mod names;
pub mod operations;
pub mod project;
mod recycle_bin;
pub mod relationships;
pub mod settings;
