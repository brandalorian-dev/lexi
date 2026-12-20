//! Compiles a manuscript into one document and writes it as TXT, ODT, EPUB or PDF
//! (PROJECT_PLAN 4.5). Built in M6.

#[cfg(test)]
mod tests {
    #[test]
    fn links_against_core() {
        assert!(!lexi_core::version().is_empty());
    }
}
