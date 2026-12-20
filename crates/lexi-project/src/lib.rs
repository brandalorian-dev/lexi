//! Lexi project folders: the on-disk format, ordering, the index, the file watcher,
//! snapshots and project-wide search (PROJECT_PLAN 4.4). Built from M3.

#[cfg(test)]
mod tests {
    #[test]
    fn links_against_core() {
        assert!(!lexi_core::version().is_empty());
    }
}
