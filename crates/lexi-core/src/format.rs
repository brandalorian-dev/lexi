//! The format of a paragraph (ADR-0010, ADR-0016, ADR-0017): its alignment, and the settings
//! it has in place of those of the file's style.

use std::fmt;
use std::sync::Arc;

use crate::block::{Align, BlockKind};
use crate::style::{
    Decimal, Length, Style, font_from, length_within, line_spacing_from, size_from,
};

/// One of the settings of a [`Format`] besides the alignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParagraphSetting {
    /// A font family.
    Font,
    /// Of the text.
    Size,
    /// Of the first line. Below zero, it starts further out than the others.
    Indent,
    LeftIndent,
    RightIndent,
    LineSpacing,
    /// Space after the paragraph.
    ParagraphSpacing,
}

impl ParagraphSetting {
    /// All settings, in the order they are written.
    pub const ALL: [Self; 7] = [
        Self::Font,
        Self::Size,
        Self::Indent,
        Self::LeftIndent,
        Self::RightIndent,
        Self::LineSpacing,
        Self::ParagraphSpacing,
    ];

    /// The name in the comment before the paragraph.
    pub fn key(self) -> &'static str {
        match self {
            Self::Font => "font",
            Self::Size => "size",
            Self::Indent => "indent",
            Self::LeftIndent => "left-indent",
            Self::RightIndent => "right-indent",
            Self::LineSpacing => "line-spacing",
            Self::ParagraphSpacing => "paragraph-spacing",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.key() == key)
    }
}

/// How a paragraph is laid out. A setting that is `None` comes from the file's style, and
/// for the indents of the whole paragraph is zero.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Format {
    pub align: Align,
    /// Shared, as each paragraph of a passage has the same.
    font: Option<Arc<str>>,
    size: Option<Length>,
    indent: Option<Length>,
    left_indent: Option<Length>,
    right_indent: Option<Length>,
    line_spacing: Option<Decimal>,
    paragraph_spacing: Option<Length>,
}

impl From<Align> for Format {
    fn from(align: Align) -> Self {
        Self {
            align,
            ..Self::default()
        }
    }
}

impl Format {
    /// Reads what a comment before a paragraph holds, such as `center; indent: 0in`.
    /// `None` if anything in it is unknown, out of range or there twice.
    pub fn parse(text: &str) -> Option<Self> {
        let mut format = Self::default();
        let mut aligned = false;
        for part in text.split(';') {
            if let Some((name, value)) = part.split_once(':') {
                let setting = ParagraphSetting::from_key(&name.trim().to_ascii_lowercase())?;
                // Only in the name of a font the case is kept.
                let lower = value.to_ascii_lowercase();
                let is_font = setting == ParagraphSetting::Font;
                let value = if is_font { value } else { &lower };
                if format.text(setting).is_some() || !format.set(setting, value) {
                    return None;
                }
            } else {
                if aligned {
                    return None;
                }
                aligned = true;
                format.align = Align::from_name(&part.trim().to_ascii_lowercase())?;
            }
        }
        Some(format)
    }

    /// Sets a setting from its text. Returns false, and changes nothing, if Lexi cannot use
    /// the value.
    #[must_use]
    pub fn set(&mut self, setting: ParagraphSetting, text: &str) -> bool {
        let (field, value) = match setting {
            ParagraphSetting::Font => {
                // Either would end the setting or the comment too early.
                let name = font_from(text).filter(|n| !n.contains(';') && !n.contains("--"));
                self.font = name.map(Arc::from).or(self.font.take());
                return name.is_some();
            }
            ParagraphSetting::Size => (&mut self.size, size_from(text)),
            ParagraphSetting::Indent => (&mut self.indent, length_within(text, -144.0, 144.0)),
            ParagraphSetting::LeftIndent => {
                (&mut self.left_indent, length_within(text, 0.0, 288.0))
            }
            ParagraphSetting::RightIndent => {
                (&mut self.right_indent, length_within(text, 0.0, 288.0))
            }
            ParagraphSetting::ParagraphSpacing => {
                (&mut self.paragraph_spacing, length_within(text, 0.0, 72.0))
            }
            ParagraphSetting::LineSpacing => {
                let value = line_spacing_from(text);
                self.line_spacing = value.or(self.line_spacing);
                return value.is_some();
            }
        };
        *field = value.or(*field);
        value.is_some()
    }

    /// Sets a setting as [`Format::set`] does, or drops it if the paragraph looks the same
    /// without it in a file of this style. An indent of the first line always stays: without
    /// it, the place of the paragraph and its alignment would count.
    #[must_use]
    pub fn choose(&mut self, setting: ParagraphSetting, text: &str, file: &Style) -> bool {
        let usable = self.set(setting, text);
        let same = |own: Option<Length>, other: f64| {
            own.is_some_and(|l| (l.points() - other).abs() < 1e-6)
        };
        let is_needless = match setting {
            ParagraphSetting::Font => self
                .font
                .as_deref()
                .is_some_and(|name| name.to_lowercase() == file.font().to_lowercase()),
            ParagraphSetting::Size => same(self.size, file.size().points()),
            ParagraphSetting::Indent => false,
            ParagraphSetting::LeftIndent => same(self.left_indent, 0.0),
            ParagraphSetting::RightIndent => same(self.right_indent, 0.0),
            ParagraphSetting::LineSpacing => self.line_spacing == Some(file.line_spacing()),
            ParagraphSetting::ParagraphSpacing => {
                same(self.paragraph_spacing, file.paragraph_spacing().points())
            }
        };
        if usable && is_needless {
            self.drop_setting(setting);
        }
        usable
    }

    pub fn drop_setting(&mut self, setting: ParagraphSetting) {
        match setting {
            ParagraphSetting::Font => self.font = None,
            ParagraphSetting::Size => self.size = None,
            ParagraphSetting::Indent => self.indent = None,
            ParagraphSetting::LeftIndent => self.left_indent = None,
            ParagraphSetting::RightIndent => self.right_indent = None,
            ParagraphSetting::LineSpacing => self.line_spacing = None,
            ParagraphSetting::ParagraphSpacing => self.paragraph_spacing = None,
        }
    }

    /// The text of a setting that was set, as written in the comment.
    pub fn text(&self, setting: ParagraphSetting) -> Option<String> {
        let length = |l: Option<Length>| l.map(|l| l.to_string());
        match setting {
            ParagraphSetting::Font => self.font.as_deref().map(str::to_owned),
            ParagraphSetting::Size => length(self.size),
            ParagraphSetting::Indent => length(self.indent),
            ParagraphSetting::LeftIndent => length(self.left_indent),
            ParagraphSetting::RightIndent => length(self.right_indent),
            ParagraphSetting::LineSpacing => self.line_spacing.map(|n| n.to_string()),
            ParagraphSetting::ParagraphSpacing => length(self.paragraph_spacing),
        }
    }

    /// The same format with another alignment.
    #[must_use]
    pub fn with_align(self, align: Align) -> Self {
        Self { align, ..self }
    }

    /// Whether it sets more than the alignment.
    pub fn has_settings(&self) -> bool {
        *self != Self::from(self.align)
    }

    /// Whether a block of this kind can have all of it.
    pub fn fits(&self, kind: BlockKind) -> bool {
        self.clone().for_kind(kind) == *self
    }

    /// The part of it that a block of this kind can have: a heading only the alignment.
    #[must_use]
    pub fn for_kind(self, kind: BlockKind) -> Self {
        if kind.allows_settings() {
            self
        } else if kind.is_text() {
            Self::from(self.align)
        } else {
            Self::default()
        }
    }
}

/// As in the comment before the paragraph. Empty if nothing is set.
impl fmt::Display for Format {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut separator = "";
        if self.align != Align::Left {
            f.write_str(self.align.name())?;
            separator = "; ";
        }
        for setting in ParagraphSetting::ALL {
            if let Some(value) = self.text(setting) {
                write!(f, "{separator}{}: {value}", setting.key())?;
                separator = "; ";
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes_the_comment() {
        for (text, written) in [
            ("center", "center"),
            ("Left", ""),
            ("center; indent: 0in", "center; indent: 0in"),
            ("INDENT:-0.50in ;Right", "right; indent: -0.5in"),
            (
                "paragraph-spacing: 6; line-spacing: 1; right-indent: 10mm; left-indent: 1 cm",
                "left-indent: 1cm; right-indent: 10mm; line-spacing: 1; paragraph-spacing: 6pt",
            ),
            ("indent: -0in", "indent: 0in"),
            (
                "SIZE: 11PT; Indent: 1IN; left-indent: 1 Cm; right-indent: 5MM",
                "size: 11pt; indent: 1in; left-indent: 1cm; right-indent: 5mm",
            ),
            (
                "Size: 11; indent: 0in; FONT:  Courier New ",
                "font: Courier New; size: 11pt; indent: 0in",
            ),
            ("font: A \"b\": <c> & -d-", "font: A \"b\": <c> & -d-"),
        ] {
            let format = Format::parse(text).expect(text);
            assert_eq!(format.to_string(), written);
            if !written.is_empty() {
                assert_eq!(Format::parse(written), Some(format));
            }
        }
        for text in [
            "",
            "middle",
            "center;",
            "center; left",
            "indent",
            "indent:",
            "indent: 2.1in",
            "indent: -2.1in",
            "indent: --1in",
            "indent: 1in; indent: 1in",
            "left-indent: -1in",
            "left-indent: 4.1in",
            "line-spacing: 0.9",
            "line-spacing: 1in",
            "paragraph-spacing: 73pt",
            "size: 5pt",
            "size: 73pt",
            "font:",
            "font: a--b",
            "font: a\tb",
            "font: a; font: b",
            "weight: 700",
            "indent: 1in; weight: 700",
        ] {
            assert_eq!(Format::parse(text), None, "{text}");
        }
    }

    #[test]
    fn a_value_that_changes_nothing_is_not_kept() {
        let mut file = Style::default();
        assert!(file.set(crate::style::Setting::LineSpacing, "2"));
        let mut format = Format::default();
        for (setting, same, other) in [
            (ParagraphSetting::Font, "georgia", "Arial"),
            (ParagraphSetting::Size, "12pt", "11pt"),
            (ParagraphSetting::LeftIndent, "0cm", "1cm"),
            (ParagraphSetting::RightIndent, "0", "1cm"),
            (ParagraphSetting::LineSpacing, "2", "1.25"),
            (ParagraphSetting::ParagraphSpacing, "0pt", "1pt"),
        ] {
            assert!(format.choose(setting, other, &file));
            assert_eq!(format.text(setting).as_deref(), Some(other));
            assert!(!format.choose(setting, ";", &file));
            assert_eq!(format.text(setting).as_deref(), Some(other));
            assert!(format.choose(setting, same, &file));
            assert_eq!(format.text(setting), None);
        }
        assert!(format.choose(ParagraphSetting::Indent, "0.2in", &file));
        assert_eq!(format.to_string(), "indent: 0.2in");
    }

    #[test]
    fn a_heading_has_only_the_alignment() {
        let format = Format::parse("center; indent: 1in").unwrap();
        assert!(format.has_settings());
        assert!(!format.fits(BlockKind::Heading(1)));
        let heading = format.clone().for_kind(BlockKind::Heading(1));
        assert_eq!(heading, Format::from(Align::Center));
        assert!(!heading.has_settings());
        assert!(format.fits(BlockKind::BlockQuote));
        assert_eq!(format.for_kind(BlockKind::Raw), Format::default());
    }
}
