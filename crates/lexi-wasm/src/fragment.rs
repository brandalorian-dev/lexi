//! Blocks on their way from the clipboard to the document, built piece by piece from the
//! interface, so that the package needs no JSON parser.

use lexi_core::markdown;
use lexi_core::{Align, BlockContent, BlockKind, Marks, ParagraphSetting, Run, Web, clean_text};

use crate::session::Result;

#[derive(Default)]
pub struct Fragment {
    blocks: Vec<BlockContent>,
    /// Where the text added next leads.
    web: Option<Web>,
}

/// A link to a web address on one line each.
pub fn web(address: &str, title: &str) -> Web {
    let line = |text: &str| clean_text(text).replace('\n', " ").trim().to_owned();
    Web {
        address: line(address),
        title: line(title),
    }
}

impl Fragment {
    /// Starts a block. `kind`: "paragraph", "quote", "heading" (with `level` 1–6) or
    /// "sceneBreak".
    pub fn start_block(&mut self, kind: &str, level: u8, align: &str) -> Result<()> {
        let kind = match kind {
            "paragraph" => BlockKind::Paragraph,
            "quote" => BlockKind::BlockQuote,
            "heading" => BlockKind::Heading(level),
            "sceneBreak" => {
                self.blocks.push(BlockContent::scene_break());
                return Ok(());
            }
            other => return Err(format!("unknown block kind {other:?}")),
        };
        let block = BlockContent::new(kind, "")
            .and_then(|b| b.with_align(Align::from_name(align).unwrap_or_default()))
            .map_err(|e| e.to_string())?;
        self.blocks.push(block);
        Ok(())
    }

    /// Gives the last block a setting by its name (ADR-0016). Returns false, and changes
    /// nothing, if there is no such setting, the value cannot be used or the block cannot
    /// have it.
    pub fn set_setting(&mut self, name: &str, value: &str) -> bool {
        let (Some(last), Some(setting)) =
            (self.blocks.last_mut(), ParagraphSetting::from_key(name))
        else {
            return false;
        };
        let mut format = last.format().clone();
        format.set(setting, value) && last.set_format(format).is_ok()
    }

    /// The text added next leads to a web address, if it is one.
    pub fn lead_to_web(&mut self, address: &str, title: &str) {
        self.web = Some(web(address, title)).filter(|w| Web::is_address(&w.address));
    }

    /// Adds formatted text at the end of the last block.
    pub fn add_text(&mut self, text: &str, mut marks: Marks) -> Result<()> {
        let web = self.web.take();
        if !marks.is_link() {
            marks.web = web;
        }
        let last = self
            .blocks
            .pop_if(|b| b.kind().is_text())
            .ok_or("no block to add text to")?;
        let text = clean_text(text);
        let text = if last.kind().allows_line_breaks() {
            text
        } else {
            text.replace('\n', " ")
        };
        let start = last.text().len();
        let mut runs = last.runs().to_vec();
        runs.push(Run::new(start, start + text.len(), marks));
        let block = BlockContent::new(last.kind(), format!("{}{text}", last.text()))
            .and_then(|b| b.with_runs(runs))
            .and_then(|b| b.with_format(last.format().clone()))
            .map_err(|e| e.to_string())?;
        self.blocks.push(block);
        Ok(())
    }

    /// Adds the source of a raw block. A web page could offer any text as one, so it is
    /// read as Markdown first: what would not be a raw block becomes paragraphs.
    pub fn add_raw(&mut self, source: &str) {
        if let Some(blocks) = markdown::read_raw(source) {
            self.blocks.extend(blocks);
            return;
        }
        let lines = source.split(['\n', '\r']).filter(|l| !l.trim().is_empty());
        self.blocks
            .extend(lines.filter_map(|l| BlockContent::paragraph(l).ok()));
    }

    pub fn blocks(&self) -> &[BlockContent] {
        &self.blocks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_blocks_piece_by_piece() {
        let mut f = Fragment::default();
        assert!(f.add_text("x", Marks::none()).is_err());
        f.start_block("heading", 2, "center").unwrap();
        f.add_text("é\n", Marks::none()).unwrap();
        f.add_text("two", Marks::bold()).unwrap();
        f.start_block("sceneBreak", 0, "left").unwrap();
        assert!(f.add_text("x", Marks::none()).is_err());
        let [title, brk] = f.blocks() else {
            panic!("{:?}", f.blocks())
        };
        assert_eq!(
            (title.kind(), title.text()),
            (BlockKind::Heading(2), "é two")
        );
        assert_eq!(title.runs(), [Run::new(3, 6, Marks::bold())]);
        assert_eq!(brk.kind(), BlockKind::SceneBreak);
        assert!(!f.set_setting("indent", "1in"));
        f.start_block("quote", 0, "right").unwrap();
        assert!(f.set_setting("indent", "-1in") && f.set_setting("line-spacing", "2"));
        assert!(!f.set_setting("indent", "9in") && !f.set_setting("weight", "700"));
        f.add_text("x", Marks::none()).unwrap();
        let format = f.blocks()[2].format().to_string();
        assert_eq!(format, "right; indent: -1in; line-spacing: 2");
        f.start_block("heading", 1, "left").unwrap();
        assert!(!f.set_setting("indent", "1in"));
        f.lead_to_web(" https://a\nb ", "c");
        f.add_text("x", Marks::none()).unwrap();
        f.lead_to_web("javascript:a", "");
        f.add_text("y", Marks::none()).unwrap();
        let web = web("https://a b", "c");
        let web = Marks {
            web: Some(web),
            ..Marks::none()
        };
        assert_eq!(f.blocks()[3].runs(), [Run::new(0, 1, web)]);
        assert!(f.start_block("heading", 9, "left").is_err());
        assert!(f.start_block("shape", 0, "left").is_err());
    }

    #[test]
    fn takes_only_real_raw_blocks() {
        let shape = |source: &str| {
            let mut f = Fragment::default();
            f.add_raw(source);
            f.blocks()
                .iter()
                .map(|b| (b.kind(), b.text().to_owned()))
                .collect::<Vec<_>>()
        };
        let raw = |t: &str| (BlockKind::Raw, t.to_owned());
        let para = |t: &str| (BlockKind::Paragraph, t.to_owned());
        assert_eq!(shape("- a\n- b"), [raw("- a\n- b")]);
        assert_eq!(shape("```\na\n\nb\n```"), [raw("```\na\n\nb\n```")]);
        // Their definitions may have stayed in the file.
        for text in [
            "He left.[^1]",
            "See [the\nmap][m] now.",
            "A [map] and\n[^two].",
            "> a[^1]",
        ] {
            assert_eq!(shape(text), [raw(text)]);
        }
        assert_eq!(shape("a [ ] \\[b\\]"), [para("a [ ] \\[b\\]")]);
        assert_eq!(shape("one\n\ntwo"), [para("one"), para("two")]);
        assert_eq!(
            shape("---\na: b\n---"),
            [para("---"), para("a: b"), para("---")]
        );
        assert!(shape(" ").is_empty());
    }
}
