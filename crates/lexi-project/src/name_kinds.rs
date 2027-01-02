//! The kinds of names that entries can have (`docs/profiles`, ADR-0019): the ready-made ones,
//! and a project's own in its `lexi.yaml`.

use std::collections::HashSet;

use lexi_core::metadata::NameKind;

use crate::details::Group;
use crate::names::folded;
use crate::project::{Project, ProjectError};

/// How a name of some kind is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Usage {
    /// Stands for the entry by itself.
    Alone,
    /// A further part, which only means something within a longer name.
    Within,
    InFront,
    Behind,
    /// Built from others.
    Built,
}

impl Usage {
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Alone => "alone",
            Self::Within => "within",
            Self::InFront => "inFront",
            Self::Behind => "behind",
            Self::Built => "built",
        }
    }
}

/// A kind of name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kind {
    pub name: String,
    /// Under what it stands in a menu; `None` for one of the project's own.
    pub heading: Option<&'static str>,
    pub usage: Usage,
    /// What one that is built can be built from, such as "{given name} {family name}".
    /// "{middle name:initial}" is its first letter.
    pub patterns: Vec<String>,
    /// Names of this kind are found in texts, unless one says otherwise itself.
    pub found: bool,
    /// Lexi had it once. Files can have names of it, but it is offered no more.
    pub former: bool,
}

/// A heading, and under it each name with its use and patterns.
type Section = (
    &'static str,
    &'static [(&'static str, Usage, &'static [&'static str])],
);

/// Those that are offered no more (owner's decision, 2027-01-01) still mean in files what they did.
const FORMER: &str = "Former";

const CHARACTERS: &[Section] = &[
    (
        "Main",
        &[
            // What the file is called, if that is not the full name.
            (
                "primary name",
                Usage::Built,
                &[
                    "{given name} {family name}",
                    "{family name} {given name}",
                    "{nickname} {family name}",
                    "{family name} {nickname}",
                    "{nickname}",
                    "{given name}",
                    "{family name}",
                    "{alias}",
                    "{callsign or codename}",
                    "{birth name}",
                ],
            ),
            ("given name", Usage::Alone, &[]),
            ("family name", Usage::Alone, &[]),
            (
                "full name",
                Usage::Built,
                &["{given name} {family name}", "{family name} {given name}"],
            ),
        ],
    ),
    (
        "Detailed",
        &[
            ("second family name", Usage::Within, &[]),
            ("middle name", Usage::Within, &[]),
            ("generational suffix", Usage::Behind, &[]),
            ("honorific prefix", Usage::InFront, &[]),
            ("honorific suffix", Usage::Behind, &[]),
            ("nickname", Usage::Alone, &[]),
            ("birth name", Usage::Alone, &[]),
            ("alias", Usage::Alone, &[]),
        ],
    ),
    (
        "Professional",
        &[("professional qualifications", Usage::Behind, &[])],
    ),
    ("Government", &[("government title", Usage::InFront, &[])]),
    (
        "Royalty and nobility",
        &[
            ("royal or noble title", Usage::InFront, &[]),
            ("form of address", Usage::Alone, &[]),
        ],
    ),
    (
        "Military and intelligence",
        &[
            ("formal rank", Usage::InFront, &[]),
            ("rank abbreviation", Usage::InFront, &[]),
            ("addressed rank", Usage::InFront, &[]),
            ("callsign or codename", Usage::Alone, &[]),
        ],
    ),
    (
        "Law enforcement",
        &[("law enforcement title", Usage::InFront, &[])],
    ),
    ("Religious", &[("religious title", Usage::InFront, &[])]),
    (
        FORMER,
        &[
            ("middle initial", Usage::Built, &["{middle name:initial}."]),
            (
                "full nickname",
                Usage::Built,
                &[
                    "{nickname} {family name}",
                    "{given name} \u{201c}{nickname}\u{201d} {family name}",
                ],
            ),
            (
                "legal name",
                Usage::Built,
                &[
                    "{given name} {middle name} {family name}",
                    "{given name} {middle name} {family name} {second family name}",
                ],
            ),
            (
                "formal name",
                Usage::Built,
                &[
                    "{honorific prefix} {given name} {middle name} {family name} {generational suffix}",
                ],
            ),
        ],
    ),
];

const SETTINGS: &[Section] = &[(
    "Names",
    &[
        ("official name", Usage::Alone, &[]),
        ("short name", Usage::Alone, &[]),
        ("local name", Usage::Alone, &[]),
        ("nickname", Usage::Alone, &[]),
        ("abbreviation", Usage::Alone, &[]),
        ("name of the people", Usage::Alone, &[]),
    ],
)];

const ORGANIZATIONS: &[Section] = &[(
    "Names",
    &[
        ("official name", Usage::Alone, &[]),
        ("short name", Usage::Alone, &[]),
        ("abbreviation", Usage::Alone, &[]),
        ("nickname", Usage::Alone, &[]),
        ("name of the members", Usage::Alone, &[]),
    ],
)];

const SYSTEMS: &[Section] = &[(
    "Names",
    &[
        ("alias", Usage::Alone, &[]),
        ("short name", Usage::Alone, &[]),
    ],
)];

const THEMES: &[Section] = &[("Names", &[("alias", Usage::Alone, &[])])];

/// Those that are not found in texts until they are switched on for a name.
const NOT_FOUND: &[&str] = &[
    "middle initial",
    "form of address",
    "name of the people",
    "name of the members",
];

/// The kinds that Lexi has for entries of a type.
fn ready_made(group: Group) -> impl Iterator<Item = Kind> {
    let sections = match group {
        Group::Characters => CHARACTERS,
        Group::Settings => SETTINGS,
        Group::Organizations => ORGANIZATIONS,
        Group::Systems => SYSTEMS,
        Group::Themes => THEMES,
        _ => &[],
    };
    sections.iter().flat_map(move |(heading, kinds)| {
        kinds.iter().map(move |(name, usage, patterns)| Kind {
            name: (*name).to_owned(),
            heading: Some(heading),
            usage: *usage,
            patterns: patterns.iter().map(|p| (*p).to_owned()).collect(),
            found: group != Group::Themes && !NOT_FOUND.contains(name),
            former: *heading == FORMER,
        })
    })
}

fn is_same(a: &str, b: &str) -> bool {
    folded(a) == folded(b)
}

/// The kinds that a pattern is built from; `None` if it has a brace too many.
fn parts(pattern: &str) -> Option<Vec<&str>> {
    let mut parts = Vec::new();
    let mut rest = pattern;
    while let Some(open) = rest.find(['{', '}']) {
        let (part, after) = rest[open..].strip_prefix('{')?.split_once('}')?;
        if part.contains('{') {
            return None;
        }
        parts.push(part.trim());
        rest = after;
    }
    Some(parts)
}

impl Project {
    /// Those of the project, as `lexi.yaml` has them. None if they cannot be read.
    #[must_use]
    pub fn own_name_kinds(&self) -> Vec<NameKind> {
        let own = self.settings().ok().and_then(|s| s.name_kinds().ok());
        own.unwrap_or_default()
    }

    /// The kinds of names for entries of a type: the ready-made ones, then those of the
    /// project. If its own cannot be read, only the ready-made ones.
    #[must_use]
    pub fn name_kinds(&self, group: Group) -> Vec<Kind> {
        let mut all: Vec<Kind> = ready_made(group).collect();
        for kind in self.own_name_kinds() {
            let is_for = |g: &String| is_same(g, group.key());
            if kind.entries.as_ref().is_some_and(|g| !is_for(g)) {
                continue;
            }
            // One of the project's own goes before what Lexi once had.
            all.retain(|k| !(k.former && is_same(&k.name, &kind.name)));
            if all.iter().any(|k| is_same(&k.name, &kind.name)) {
                continue;
            }
            let usage = kind.usage.as_deref().unwrap_or_default();
            let pattern = kind.pattern.filter(|p| parts(p).is_some());
            all.push(Kind {
                name: kind.name,
                heading: None,
                usage: match usage {
                    _ if pattern.is_some() => Usage::Built,
                    "in front" => Usage::InFront,
                    "behind" => Usage::Behind,
                    _ => Usage::Alone,
                },
                patterns: pattern.into_iter().collect(),
                found: group != Group::Themes,
                former: false,
            });
        }
        all
    }

    /// Those of these kinds that neither Lexi nor the project has for any type of entry: other
    /// entries use them, so they can be offered for each. The others belong to their types.
    #[must_use]
    pub fn unlisted_name_kinds(&self, used: Vec<String>) -> Vec<String> {
        let groups = [
            Group::Characters,
            Group::Settings,
            Group::Organizations,
            Group::Systems,
            Group::Themes,
        ];
        let own = self.settings().ok().and_then(|s| s.name_kinds().ok());
        let own = own.unwrap_or_default().into_iter().map(|k| k.name);
        let ready = groups.into_iter().flat_map(ready_made).map(|k| k.name);
        let listed: HashSet<String> = own.chain(ready).map(|name| folded(&name)).collect();
        let used = used.into_iter();
        used.filter(|name| !listed.contains(&folded(name)))
            .collect()
    }

    /// Adds a kind of name for entries of a type to those of the project. `usage` is
    /// "in front" or "behind", or none for one that stands alone; one with a pattern has none.
    ///
    /// # Errors
    /// [`ProjectError::Exists`] if there is one with this name already,
    /// [`ProjectError::BadValue`] without a name, or for a pattern that has no other kinds in
    /// it, or one that is built itself; [`ProjectError::Damaged`] or why the file could not be
    /// written. Nothing has changed then.
    pub fn add_name_kind(
        &self,
        group: Group,
        name: &str,
        usage: Option<&str>,
        pattern: Option<&str>,
    ) -> Result<(), ProjectError> {
        let (name, pattern) = (name.trim(), pattern.map(str::trim));
        let known = self.name_kinds(group);
        if known.iter().any(|k| !k.former && is_same(&k.name, name)) {
            return Err(ProjectError::Exists);
        }
        let is_plain = |part: &&str| {
            let kind = known.iter().find(|k| is_same(&k.name, part));
            // The name of the entry itself, for those without given and family names.
            kind.map_or(is_same(part, "name"), |k| k.usage != Usage::Built)
        };
        let is_built = |p| parts(p).is_some_and(|all| !all.is_empty() && all.iter().all(is_plain));
        if name.is_empty()
            || name.contains(['{', '}'])
            || !group.is_compendium()
            || !matches!(usage, None | Some("in front" | "behind"))
            || pattern.is_some_and(|p| usage.is_some() || !is_built(p))
        {
            return Err(ProjectError::BadValue);
        }
        let kind = NameKind {
            name: name.to_owned(),
            usage: usage.map(str::to_owned),
            pattern: pattern.map(str::to_owned),
            entries: Some(group.key().to_owned()),
            ..NameKind::default()
        };
        self.change_settings(|settings| {
            let mut own = settings.name_kinds().map_err(|_| ProjectError::Damaged)?;
            own.push(kind.clone());
            let set = settings.set_name_kinds(&own);
            set.map_err(|_| ProjectError::Damaged)
        })
    }
}
