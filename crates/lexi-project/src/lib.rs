//! Lexi project folders: the on-disk format, ordering, the index, the file watcher,
//! snapshots and project-wide search (PROJECT_PLAN 4.4, ADR-0014). So far it creates,
//! opens and reads projects ([`project`]) and reads and writes single files ([`file`]).

pub mod file;
pub mod names;
pub mod project;
pub mod settings;
