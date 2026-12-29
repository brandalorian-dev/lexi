//! The style of a file (ADR-0012): font, size, first-line indent and spacing.
//!
//! A [`Style`] holds only what was set; everything else has its default. Numbers are
//! kept as decimals with three places, so they are written as they were typed.

use std::fmt;

/// A decimal number, in thousandths.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Decimal(pub i32);

impl Decimal {
    /// Reads "12", "0.25" or ".5", without a sign. More than three places are rounded.
    pub fn parse(text: &str) -> Option<Self> {
        let (whole, places) = text.split_once('.').unwrap_or((text, ""));
        let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
        if (whole.is_empty() && places.is_empty()) || !digits(whole) || !digits(places) {
            return None;
        }
        let whole: i32 = if whole.is_empty() {
            0
        } else {
            whole.parse().ok()?
        };
        let place = |i: usize| places.as_bytes().get(i).map_or(0, |b| i32::from(b - b'0'));
        let round = i32::from(place(3) >= 5);
        let thousandths = place(0) * 100 + place(1) * 10 + place(2) + round;
        Some(Self(whole.checked_mul(1000)?.checked_add(thousandths)?))
    }

    pub fn value(self) -> f64 {
        f64::from(self.0) / 1000.0
    }
}

impl fmt::Display for Decimal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let thousandths = self.0.unsigned_abs();
        let places = format!("{:03}", thousandths % 1000);
        let places = places.trim_end_matches('0');
        let point = if places.is_empty() { "" } else { "." };
        write!(f, "{sign}{}{point}{places}", thousandths / 1000)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Unit {
    Pt,
    In,
    Cm,
    Mm,
}

impl Unit {
    pub const ALL: [Self; 4] = [Self::Pt, Self::In, Self::Cm, Self::Mm];

    pub fn name(self) -> &'static str {
        match self {
            Self::Pt => "pt",
            Self::In => "in",
            Self::Cm => "cm",
            Self::Mm => "mm",
        }
    }

    fn points(self) -> f64 {
        match self {
            Self::Pt => 1.0,
            Self::In => 72.0,
            Self::Cm => 72.0 / 2.54,
            Self::Mm => 72.0 / 25.4,
        }
    }
}

/// A length in the unit it was given in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Length {
    pub value: Decimal,
    pub unit: Unit,
}

impl Length {
    pub const fn pt(thousandths: i32) -> Self {
        Self {
            value: Decimal(thousandths),
            unit: Unit::Pt,
        }
    }

    /// Reads "0.2in", "5 mm", "-1cm" or "12" (points).
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let (sign, text) = match text.strip_prefix('-') {
            Some(rest) => (-1, rest.trim_start()),
            None => (1, text),
        };
        let (number, unit) = Unit::ALL
            .into_iter()
            .find_map(|unit| Some((text.strip_suffix(unit.name())?.trim_end(), unit)))
            .unwrap_or((text, Unit::Pt));
        // It takes no sign, so a second one is refused.
        let value = Decimal(sign * Decimal::parse(number)?.0);
        Some(Self { value, unit })
    }

    pub fn points(self) -> f64 {
        self.value.value() * self.unit.points()
    }
}

impl fmt::Display for Length {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.value, self.unit.name())
    }
}

/// One of the settings of a [`Style`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    Font,
    Size,
    Indent,
    LineSpacing,
    ParagraphSpacing,
}

impl Setting {
    /// All settings, in the order they are written.
    pub const ALL: [Self; 5] = [
        Self::Font,
        Self::Size,
        Self::Indent,
        Self::LineSpacing,
        Self::ParagraphSpacing,
    ];

    /// The name under `style` in the YAML header.
    pub fn key(self) -> &'static str {
        match self {
            Self::Font => "font",
            Self::Size => "size",
            Self::Indent => "indent",
            Self::LineSpacing => "line-spacing",
            Self::ParagraphSpacing => "paragraph-spacing",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.key() == key)
    }
}

/// The default font family.
pub const DEFAULT_FONT: &str = "Georgia";
pub const DEFAULT_SIZE: Length = Length::pt(12_000);
pub const DEFAULT_INDENT: Length = Length {
    value: Decimal(200),
    unit: Unit::In,
};
pub const DEFAULT_LINE_SPACING: Decimal = Decimal(1250);
pub const DEFAULT_PARAGRAPH_SPACING: Length = Length::pt(0);

/// The longest font name accepted, in characters (Claude's choice).
const MAX_FONT_NAME: usize = 200;

/// What a file, or a project for its files, sets of the style. `None` means the default.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Style {
    font: Option<String>,
    size: Option<Length>,
    indent: Option<Length>,
    line_spacing: Option<Decimal>,
    paragraph_spacing: Option<Length>,
    /// The settings that were taken out, in the order of [`Setting::ALL`].
    dropped: [bool; 5],
}

impl Style {
    /// The font family.
    pub fn font(&self) -> &str {
        self.font.as_deref().unwrap_or(DEFAULT_FONT)
    }

    pub fn size(&self) -> Length {
        self.size.unwrap_or(DEFAULT_SIZE)
    }

    pub fn indent(&self) -> Length {
        self.indent.unwrap_or(DEFAULT_INDENT)
    }

    /// A multiple of single spacing, which is 1.2 times the size.
    pub fn line_spacing(&self) -> Decimal {
        self.line_spacing.unwrap_or(DEFAULT_LINE_SPACING)
    }

    pub fn paragraph_spacing(&self) -> Length {
        self.paragraph_spacing.unwrap_or(DEFAULT_PARAGRAPH_SPACING)
    }

    /// Sets a setting from its text, as in the header. Returns false, and changes
    /// nothing, if Lexi cannot use the value.
    #[must_use]
    pub fn set(&mut self, setting: Setting, text: &str) -> bool {
        let usable = self.set_value(setting, text);
        self.dropped[setting as usize] &= !usable;
        usable
    }

    fn set_value(&mut self, setting: Setting, text: &str) -> bool {
        let length = |min: f64, max: f64| length_within(text, min, max);
        match setting {
            Setting::Font => replace(&mut self.font, font_from(text).map(str::to_owned)),
            Setting::Size => replace(&mut self.size, size_from(text)),
            Setting::Indent => replace(&mut self.indent, length(0.0, 144.0)),
            Setting::LineSpacing => replace(&mut self.line_spacing, line_spacing_from(text)),
            Setting::ParagraphSpacing => replace(&mut self.paragraph_spacing, length(0.0, 72.0)),
        }
    }

    /// The text of a setting that was set, as written in the header.
    pub fn text(&self, setting: Setting) -> Option<String> {
        match setting {
            Setting::Font => self.font.clone(),
            Setting::Size => self.size.map(|l| l.to_string()),
            Setting::Indent => self.indent.map(|l| l.to_string()),
            Setting::LineSpacing => self.line_spacing.map(|n| n.to_string()),
            Setting::ParagraphSpacing => self.paragraph_spacing.map(|l| l.to_string()),
        }
    }

    /// Takes a setting out of the file, so that it follows the defaults: unlike one that
    /// was never set, this replaces what the header holds.
    pub fn drop_setting(&mut self, setting: Setting) {
        match setting {
            Setting::Font => self.font = None,
            Setting::Size => self.size = None,
            Setting::Indent => self.indent = None,
            Setting::LineSpacing => self.line_spacing = None,
            Setting::ParagraphSpacing => self.paragraph_spacing = None,
        }
        self.dropped[setting as usize] = true;
    }

    /// Whether [`Style::drop_setting`] took the setting out.
    pub fn is_dropped(&self, setting: Setting) -> bool {
        self.dropped[setting as usize]
    }

    /// Whether nothing is set.
    pub fn is_empty(&self) -> bool {
        Setting::ALL.iter().all(|s| self.text(*s).is_none())
    }

    /// This style with the settings of `defaults` where it has none of its own.
    #[must_use]
    pub fn over(&self, defaults: &Self) -> Self {
        Self {
            font: self.font.clone().or_else(|| defaults.font.clone()),
            size: self.size.or(defaults.size),
            indent: self.indent.or(defaults.indent),
            line_spacing: self.line_spacing.or(defaults.line_spacing),
            paragraph_spacing: self.paragraph_spacing.or(defaults.paragraph_spacing),
            dropped: [false; 5],
        }
    }

    /// Whether a setting has the same value in both, set or not, and in any unit.
    pub fn is_same(&self, other: &Self, setting: Setting) -> bool {
        let same = |a: Length, b: Length| (a.points() - b.points()).abs() < 1e-6;
        match setting {
            Setting::Font => self.font() == other.font(),
            Setting::Size => same(self.size(), other.size()),
            Setting::Indent => same(self.indent(), other.indent()),
            Setting::LineSpacing => self.line_spacing() == other.line_spacing(),
            Setting::ParagraphSpacing => same(self.paragraph_spacing(), other.paragraph_spacing()),
        }
    }

    /// Sets a setting as [`Style::set`] does, or drops it if that is its value in
    /// `defaults` anyway (ADR-0012).
    #[must_use]
    pub fn choose(&mut self, setting: Setting, text: &str, defaults: &Self) -> bool {
        let usable = self.set(setting, text);
        if usable && self.is_same(defaults, setting) {
            self.drop_setting(setting);
        }
        usable
    }
}

/// A length from its text, if it lies between two lengths in points.
pub(crate) fn length_within(text: &str, min: f64, max: f64) -> Option<Length> {
    // The tolerance lets a metric length equal a limit given in inches.
    Length::parse(text).filter(|l| (min - 0.01..=max + 0.01).contains(&l.points()))
}

/// The name of a font family, if it can be one.
pub(crate) fn font_from(text: &str) -> Option<&str> {
    let name = text.trim();
    let usable = !name.is_empty()
        && name.chars().count() <= MAX_FONT_NAME
        && !name.chars().any(char::is_control);
    usable.then_some(name)
}

pub(crate) fn size_from(text: &str) -> Option<Length> {
    length_within(text, 6.0, 72.0)
}

pub(crate) fn line_spacing_from(text: &str) -> Option<Decimal> {
    Decimal::parse(text.trim()).filter(|n| (1000..=3000).contains(&n.0))
}

fn replace<T>(field: &mut Option<T>, value: Option<T>) -> bool {
    let usable = value.is_some();
    if usable {
        *field = value;
    }
    usable
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_and_write_as_typed() {
        for (text, thousandths, written) in [
            ("12", 12_000, "12"),
            ("0.25", 250, "0.25"),
            (".5", 500, "0.5"),
            ("1.", 1000, "1"),
            ("1.2345", 1235, "1.235"),
            ("0.050", 50, "0.05"),
        ] {
            let n = Decimal::parse(text).unwrap();
            assert_eq!(n, Decimal(thousandths), "{text}");
            assert_eq!(n.to_string(), written);
        }
        for text in ["", ".", "-1", "1e3", "1,5", "x", "99999999999"] {
            assert_eq!(Decimal::parse(text), None, "{text}");
        }
    }

    #[test]
    fn lengths_have_units() {
        let points = |text| Length::parse(text).unwrap().points();
        assert_eq!(points("12"), 12.0);
        assert_eq!(points("12pt"), 12.0);
        assert_eq!(points(" 0.5 in"), 36.0);
        assert!((points("2.54cm") - 72.0).abs() < 1e-9);
        assert!((points("5mm") - 14.173).abs() < 1e-3);
        assert_eq!(Length::parse("5mm").unwrap().to_string(), "5mm");
        assert_eq!(points("-0.5in"), -36.0);
        assert_eq!(Length::parse("-0.25in").unwrap().to_string(), "-0.25in");
        assert_eq!(Length::parse("--1in"), None);
        assert_eq!(Length::parse(&"-".repeat(1_000_000)), None);
        assert_eq!(Length::parse("12px"), None);
        assert_eq!(Length::parse("in"), None);
    }

    #[test]
    fn settings_have_limits() {
        let mut style = Style::default();
        for (setting, good, bad) in [
            (Setting::Size, ["6pt", "72pt"], ["5pt", "73pt"]),
            (Setting::Indent, ["0", "5.08cm"], ["2.1in", "-1in"]),
            (Setting::LineSpacing, ["1", "3"], ["0.9", "3.1"]),
            (Setting::ParagraphSpacing, ["0pt", "72pt"], ["73pt", "x"]),
            (Setting::Font, ["Courier New", "游明朝"], ["", "a\nb"]),
        ] {
            for text in good {
                assert!(style.set(setting, text), "{setting:?} {text}");
            }
            let before = style.clone();
            for text in bad {
                assert!(!style.set(setting, text), "{setting:?} {text}");
            }
            assert_eq!(style, before);
        }
    }

    #[test]
    fn a_default_is_known_in_any_unit_and_not_kept() {
        let mut style = Style::default();
        let mut project = Style::default();
        assert!(style.choose(Setting::Indent, "14.4pt", &project));
        assert!(style.text(Setting::Indent).is_none() && style.is_dropped(Setting::Indent));
        assert!(style.choose(Setting::Indent, "0.51cm", &project));
        assert!(!style.is_dropped(Setting::Indent));
        assert_eq!(style.text(Setting::Indent).as_deref(), Some("0.51cm"));
        // Lexi's default is a value like any other where the project has its own.
        assert!(project.set(Setting::Size, "14pt"));
        assert!(style.choose(Setting::Size, "12pt", &project));
        assert_eq!(style.text(Setting::Size).as_deref(), Some("12pt"));
        assert!(style.choose(Setting::Size, "14pt", &project));
        assert!(style.is_dropped(Setting::Size));
        assert!(!style.choose(Setting::Size, "big", &project));
    }

    #[test]
    fn a_style_lies_over_the_defaults() {
        let (mut style, mut project) = (Style::default(), Style::default());
        assert!(style.is_empty() && project.set(Setting::Font, "Arial"));
        assert!(project.set(Setting::Size, "14pt") && style.set(Setting::Size, "9pt"));
        let shown = style.over(&project);
        assert_eq!((shown.font(), shown.size()), ("Arial", Length::pt(9000)));
        assert_eq!(shown.indent(), DEFAULT_INDENT);
        assert!(!style.is_empty());
    }
}
