//! The kinds of relationships between entries (M4_PLAN 3.6, ADR-0018): the ready-made ones
//! (`docs/profiles`), and a project's own in its `lexi.yaml`.

use lexi_core::metadata::Relationship;

use crate::details::EntryType::{self, Character, Organization, Period, Place, System, Theme};
use crate::names::folded;
use crate::project::{Project, ProjectError};

/// A kind of relationship.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kind {
    /// As seen from the first of the two entries.
    pub name: String,
    /// Its name for the other side, if that is another one.
    pub other: Option<String>,
    /// Under what it stands in a menu, if there are many.
    pub heading: Option<&'static str>,
    /// The types of the first and the second entry; empty for any two.
    pub between: &'static [(EntryType, EntryType)],
}

/// Under a heading and between these types, the names from both sides, "" where the second is
/// the same.
type Section = (
    Option<&'static str>,
    &'static [(EntryType, EntryType)],
    &'static [(&'static str, &'static str)],
);

const READY_MADE: &[Section] = &[
    (
        Some("Family"),
        &[(Character, Character)],
        &[
            ("parent of", "child of"),
            ("sibling of", ""),
            ("grandparent of", "grandchild of"),
            ("aunt or uncle of", "niece or nephew of"),
            ("cousin of", ""),
            ("guardian of", "ward of"),
            ("ancestor of", "descendant of"),
        ],
    ),
    (
        Some("Love"),
        &[(Character, Character)],
        &[
            ("partner of", ""),
            ("married to", ""),
            ("engaged to", ""),
            ("former partner of", ""),
            ("in love with", "loved by"),
        ],
    ),
    (
        Some("Social"),
        &[(Character, Character)],
        &[
            ("friend of", ""),
            ("rival of", ""),
            ("enemy of", ""),
            ("confidant of", ""),
            ("neighbor of", ""),
        ],
    ),
    (
        Some("Work and duty"),
        &[(Character, Character)],
        &[
            ("mentor of", "student of"),
            ("employs", "works for"),
            ("commands", "serves under"),
            ("colleague of", ""),
        ],
    ),
    (
        Some("Story"),
        &[(Character, Character)],
        &[
            ("protects", "protected by"),
            ("hunts", "hunted by"),
            ("owes", "is owed by"),
            ("betrayed", "betrayed by"),
            ("killed", "killed by"),
        ],
    ),
    (
        None,
        &[(Character, Organization)],
        &[
            ("member of", "has member"),
            ("leads", "led by"),
            ("founded", "founded by"),
            ("former member of", "has former member"),
            ("enemy of", ""),
        ],
    ),
    (
        None,
        &[(Character, Place)],
        &[
            ("lives in", "home of"),
            ("born in", "birthplace of"),
            ("rules", "ruled by"),
        ],
    ),
    (
        None,
        &[(Character, Period)],
        &[("lives in", "time of"), ("born in", "time of birth of")],
    ),
    (
        None,
        &[(Character, System)],
        &[("uses", "used by"), ("bound by", "binds")],
    ),
    (
        None,
        &[(Place, Place)],
        &[
            ("part of", "has part"),
            ("near", ""),
            ("borders on", ""),
            ("connected to", ""),
            ("trades with", ""),
            ("at war with", ""),
        ],
    ),
    (None, &[(Place, Period)], &[("exists in", "time of")]),
    (
        None,
        &[(Period, Period)],
        &[("before", "after"), ("part of", "has part")],
    ),
    (
        None,
        &[(Organization, Organization)],
        &[
            ("part of", "has part"),
            ("allied with", ""),
            ("rival of", ""),
            ("at war with", ""),
            ("trades with", ""),
            ("controls", "controlled by"),
            ("successor of", "succeeded by"),
        ],
    ),
    (
        None,
        &[(Organization, Place)],
        &[
            ("based in", "seat of"),
            ("active in", "has active in it"),
            ("governs", "governed by"),
            ("founded in", "founding place of"),
        ],
    ),
    (
        None,
        &[(Organization, Period)],
        &[("active in", "has active in it")],
    ),
    (
        None,
        &[(System, System)],
        &[
            ("part of", "has part"),
            ("depends on", "needed by"),
            ("conflicts with", ""),
            ("replaces", "replaced by"),
        ],
    ),
    (
        None,
        &[(System, Place)],
        &[("holds in", "has in force"), ("comes from", "origin of")],
    ),
    (None, &[(System, Period)], &[("holds in", "has in force")]),
    (
        None,
        &[(System, Organization)],
        &[
            ("enforced by", "enforces"),
            ("used by", "uses"),
            ("created by", "created"),
            ("forbidden by", "forbids"),
        ],
    ),
    (
        None,
        &[(Theme, Theme)],
        &[("contrasts with", ""), ("part of", "has part")],
    ),
    (
        None,
        &[
            (Theme, Character),
            (Theme, Place),
            (Theme, Period),
            (Theme, Organization),
            (Theme, System),
        ],
        &[("embodied by", "embodies")],
    ),
    (None, &[], &[("related to", "")]),
];

fn ready_made() -> impl Iterator<Item = Kind> {
    READY_MADE.iter().flat_map(|(heading, between, kinds)| {
        kinds.iter().map(move |(name, other)| Kind {
            name: (*name).to_owned(),
            other: (!other.is_empty()).then(|| (*other).to_owned()),
            heading: *heading,
            between,
        })
    })
}

/// Whether one of the two sides of a kind has this name.
fn has_name(name_of: &str, other: Option<&str>, name: &str) -> bool {
    let is = |n: &str| folded(n) == folded(name);
    is(name_of) || other.is_some_and(is)
}

impl Project {
    /// The ready-made kinds and those of the project. If its own cannot be read, only the
    /// ready-made ones. Two that fit different types can have a name in common.
    #[must_use]
    pub fn relationships(&self) -> Vec<Kind> {
        let own = self.settings().ok().and_then(|s| s.relationships().ok());
        let mut all: Vec<Kind> = ready_made().collect();
        for kind in own.unwrap_or_default() {
            let is_one = |k: &Kind| has_name(&k.name, k.other.as_deref(), &kind.name);
            if !all.iter().any(is_one) {
                all.push(Kind {
                    name: kind.name,
                    other: kind.other,
                    heading: None,
                    between: &[],
                });
            }
        }
        all
    }

    /// Adds a kind to those of the project. `other` is its name for the other side, if that
    /// is another one. If another program changes `lexi.yaml` meanwhile, it is done again.
    ///
    /// # Errors
    /// [`ProjectError::Exists`] if a kind has one of the names already,
    /// [`ProjectError::BadValue`] without a name, [`ProjectError::Damaged`] or why the file
    /// could not be written. Nothing has changed then.
    pub fn add_relationship(&self, name: &str, other: Option<&str>) -> Result<(), ProjectError> {
        let name = name.trim();
        let other = other.map(str::trim).filter(|o| !o.is_empty());
        let other = other.filter(|o| folded(o) != folded(name));
        if name.is_empty() {
            return Err(ProjectError::BadValue);
        }
        self.change_settings(|settings| {
            let own = settings.relationships();
            let mut own = own.map_err(|_| ProjectError::Damaged)?;
            let is_taken = |n: &str| {
                ready_made().any(|k| has_name(&k.name, k.other.as_deref(), n))
                    || own.iter().any(|k| has_name(&k.name, k.other.as_deref(), n))
            };
            if is_taken(name) || other.is_some_and(is_taken) {
                return Err(ProjectError::Exists);
            }
            own.push(Relationship {
                name: name.to_owned(),
                other: other.map(str::to_owned),
                ..Relationship::default()
            });
            let set = settings.set_relationships(&own);
            set.map_err(|_| ProjectError::Damaged)
        })
    }
}
