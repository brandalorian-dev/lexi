//! Imports Markdown, plain text, ODT and DOCX files into a Lexi project
//! (PROJECT_PLAN 4.5). Built in M7.

#[cfg(test)]
mod tests {
    #[test]
    fn links_against_core() {
        assert!(!lexi_core::version().is_empty());
    }
}
