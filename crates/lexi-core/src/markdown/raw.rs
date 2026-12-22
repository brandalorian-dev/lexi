//! What a raw block holds, for the label the editor view shows on it (M2_PLAN
//! section 3.6).

use pulldown_cmark::{Event, LinkType, Parser, Tag, TagEnd};

use super::read::options;

/// The kinds of Markdown Lexi keeps but cannot edit, as far as it names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RawKind {
    List,
    Table,
    Code,
    /// One or more pictures with no text around them.
    Image,
    Other,
}

/// The file name endings of pictures. An Obsidian embed (`![[name]]`) of anything
/// else is a note, not a picture.
const PICTURES: [&str; 9] = [
    "avif", "bmp", "gif", "jpeg", "jpg", "png", "svg", "tiff", "webp",
];

impl RawKind {
    /// The kind of a raw block with this source. Its first construct decides.
    pub fn of(source: &str) -> Self {
        let mut events = Parser::new_ext(source, options());
        match events.next() {
            Some(Event::Start(Tag::List(_))) => Self::List,
            Some(Event::Start(Tag::Table(_))) => Self::Table,
            Some(Event::Start(Tag::CodeBlock(_))) => Self::Code,
            Some(Event::Start(Tag::Paragraph)) if only_pictures(events) => Self::Image,
            Some(Event::Start(Tag::HtmlBlock)) if is_img(source.trim_start()) => Self::Image,
            _ => Self::Other,
        }
    }
}

fn is_img(html: &str) -> bool {
    let tag = html.as_bytes().get(..4);
    tag.is_some_and(|tag| tag.eq_ignore_ascii_case(b"<img"))
}

/// Whether the paragraph that `events` continues holds pictures and nothing else.
fn only_pictures<'a>(events: impl Iterator<Item = Event<'a>>) -> bool {
    let mut found = false;
    let mut depth = 0;
    for event in events {
        match event {
            Event::End(TagEnd::Paragraph) => break,
            Event::Start(Tag::Image {
                link_type,
                dest_url,
                ..
            }) => {
                if matches!(link_type, LinkType::WikiLink { .. }) && !is_picture(&dest_url) {
                    return false;
                }
                found = true;
                depth += 1;
            }
            Event::End(TagEnd::Image) => depth -= 1,
            // The description of a picture.
            _ if depth > 0 => {}
            Event::SoftBreak | Event::HardBreak => {}
            Event::Text(text) if text.trim().is_empty() => {}
            Event::InlineHtml(html) if is_img(&html) => found = true,
            _ => return false,
        }
    }
    found
}

fn is_picture(name: &str) -> bool {
    let ending = name.rsplit_once('.').map(|(_, ending)| ending);
    ending.is_some_and(|e| PICTURES.iter().any(|p| p.eq_ignore_ascii_case(e)))
}

#[cfg(test)]
mod tests {
    use super::RawKind::{self, *};

    #[test]
    fn names_what_a_raw_block_holds() {
        for (source, kind) in [
            ("- one\n- two", List),
            ("3. three", List),
            ("- [ ] task", List),
            ("| a | b |\n|---|---|\n| 1 | 2 |", Table),
            ("```rust\nfn main() {}\n```", Code),
            ("    indented", Code),
            ("![a *map*](map.png)", Image),
            ("![[map.PNG]]", Image),
            ("![[map.png|300]]\n![b](b.jpg)", Image),
            ("<img src=\"map.png\">", Image),
            ("![[Another note]]", Other),
            ("See ![a map](map.png)", Other),
            ("With `code` in it", Other),
            ("> [!note] Callout\n> - list", Other),
            ("<div>\nHTML\n</div>", Other),
            ("[ref]: https://example.com", Other),
            ("", Other),
        ] {
            assert_eq!(RawKind::of(source), kind, "{source:?}");
        }
    }
}
