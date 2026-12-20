//! Vocabulary datapacks (topical word libraries) and the bundled offline dictionary
//! (PROJECT_PLAN 4.5). Built in M8.

#[cfg(test)]
mod tests {
    #[test]
    fn links_against_core() {
        assert!(!lexi_core::version().is_empty());
    }
}
