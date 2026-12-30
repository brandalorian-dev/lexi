//! Inline formatting: marks and the runs of text that carry them.

use crate::error::ModelError;

/// The inline formatting of a piece of text.
///
/// Two pieces of text with equal `Marks` are formatted the same way, so runs with
/// equal marks that touch are always merged (see [`normalize_runs`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Marks {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    /// The target of an explicit link, as written in the file (for example a file name).
    pub link: Option<String>,
    /// A link to a web address. No text has both.
    pub web: Option<Web>,
}

/// Where a link such as `[words](https://example.org "title")` leads.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Web {
    pub address: String,
    /// Empty if there is none.
    pub title: String,
}

impl Web {
    /// Whether a link with this address can be edited; others stay as they are in the file
    /// (ADR-0018).
    pub fn is_address(text: &str) -> bool {
        ["http:", "https:", "mailto:"].iter().any(|scheme| {
            let start = text.get(..scheme.len());
            start.is_some_and(|s| s.eq_ignore_ascii_case(scheme)) && text.len() > scheme.len()
        })
    }

    /// Whether Markdown can say it: everything in it can be escaped but a NUL.
    pub fn is_writable(&self) -> bool {
        Self::is_address(&self.address)
            && ![&self.address, &self.title]
                .iter()
                .any(|t| t.contains('\0'))
    }
}

impl Marks {
    /// The text is in a link.
    pub fn is_link(&self) -> bool {
        self.link.is_some() || self.web.is_some()
    }

    /// Whether both lead to the same place, or neither is a link.
    pub fn same_link(&self, other: &Self) -> bool {
        self.link == other.link && self.web == other.web
    }

    /// With the link of `other`, or none if it has none.
    #[must_use]
    pub fn with_link_of(self, other: &Self) -> Self {
        Self {
            link: other.link.clone(),
            web: other.web.clone(),
            ..self
        }
    }

    /// The other formatting.
    #[must_use]
    pub fn without_link(self) -> Self {
        Self {
            link: None,
            web: None,
            ..self
        }
    }

    /// No formatting at all.
    pub fn none() -> Self {
        Self::default()
    }

    /// True when the text carries no formatting.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Bold and nothing else.
    pub fn bold() -> Self {
        Self {
            bold: true,
            ..Self::default()
        }
    }

    /// Italic and nothing else.
    pub fn italic() -> Self {
        Self {
            italic: true,
            ..Self::default()
        }
    }
}

/// A range of a block's text, in UTF-8 byte offsets, with its marks.
///
/// `start` is inclusive and `end` exclusive. Text outside every run has no marks.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Run {
    pub start: usize,
    pub end: usize,
    pub marks: Marks,
}

impl Run {
    pub fn new(start: usize, end: usize, marks: Marks) -> Self {
        Self { start, end, marks }
    }
}

/// Brings a list of runs into the one canonical form the model stores.
///
/// Runs are sorted, empty ranges and runs without marks are dropped, and runs with
/// equal marks that touch are merged. Overlapping runs are an error, as are offsets
/// past `text_len`. Character boundaries are checked by the block, which has the text.
pub fn normalize_runs(mut runs: Vec<Run>, text_len: usize) -> Result<Vec<Run>, ModelError> {
    runs.retain(|r| r.start != r.end && !r.marks.is_empty());
    runs.sort_by_key(|r| (r.start, r.end));

    let mut out: Vec<Run> = Vec::with_capacity(runs.len());
    for run in runs {
        if run.start > run.end || run.end > text_len {
            return Err(ModelError::RunOutOfRange {
                start: run.start,
                end: run.end,
                len: text_len,
            });
        }
        match out.last_mut() {
            Some(last) if run.start < last.end => {
                return Err(ModelError::OverlappingRuns {
                    first: last.start..last.end,
                    second: run.start..run.end,
                });
            }
            Some(last) if run.start == last.end && run.marks == last.marks => {
                last.end = run.end;
            }
            _ => out.push(run),
        }
    }
    Ok(out)
}

/// True when `runs` is already in canonical form for text of length `text_len`.
pub(crate) fn runs_are_canonical(runs: &[Run], text_len: usize) -> bool {
    normalize_runs(runs.to_vec(), text_len).is_ok_and(|n| n == runs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_empty_and_unmarked_runs() {
        let runs = vec![
            Run::new(0, 0, Marks::bold()),
            Run::new(1, 3, Marks::none()),
            Run::new(3, 5, Marks::italic()),
        ];
        assert_eq!(
            normalize_runs(runs, 10).unwrap(),
            vec![Run::new(3, 5, Marks::italic())]
        );
    }

    #[test]
    fn sorts_and_merges_touching_equal_runs() {
        let runs = vec![
            Run::new(4, 6, Marks::bold()),
            Run::new(0, 2, Marks::bold()),
            Run::new(2, 4, Marks::bold()),
            Run::new(6, 8, Marks::italic()),
        ];
        assert_eq!(
            normalize_runs(runs, 8).unwrap(),
            vec![
                Run::new(0, 6, Marks::bold()),
                Run::new(6, 8, Marks::italic())
            ]
        );
    }

    #[test]
    fn keeps_a_gap_between_equal_runs() {
        let runs = vec![Run::new(0, 2, Marks::bold()), Run::new(3, 4, Marks::bold())];
        assert_eq!(normalize_runs(runs.clone(), 4).unwrap(), runs);
    }

    #[test]
    fn rejects_overlap_and_out_of_range() {
        let overlap = vec![
            Run::new(0, 3, Marks::bold()),
            Run::new(2, 4, Marks::italic()),
        ];
        assert!(matches!(
            normalize_runs(overlap, 4),
            Err(ModelError::OverlappingRuns { .. })
        ));
        let past_end = vec![Run::new(2, 5, Marks::bold())];
        assert!(matches!(
            normalize_runs(past_end, 4),
            Err(ModelError::RunOutOfRange { .. })
        ));
    }

    #[test]
    fn knows_web_addresses() {
        for address in ["http://a", "HTTPS://a.org/b c", "mailto:mara@example.org"] {
            assert!(Web::is_address(address), "{address}");
        }
        for other in [
            "",
            "http:",
            "ftp://a",
            "a.md",
            "javascript:alert(1)",
            "/http:",
            "httpé:a",
        ] {
            assert!(!Web::is_address(other), "{other}");
        }
    }

    #[test]
    fn links_with_different_targets_do_not_merge() {
        let a = Marks {
            link: Some("A".into()),
            ..Marks::none()
        };
        let b = Marks {
            link: Some("B".into()),
            ..Marks::none()
        };
        let runs = vec![Run::new(0, 1, a), Run::new(1, 2, b)];
        assert_eq!(normalize_runs(runs.clone(), 2).unwrap(), runs);
    }
}
