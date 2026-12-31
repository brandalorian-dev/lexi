//! What the Information pane asks the index of a project (`lexi_project::details`).

use std::path::Path;

use lexi_core::metadata::{Bond, Field, Times};
use lexi_project::details::{EntryType, Form, Group, Rank, Used};
use lexi_project::index::{Index, Listed, Target};
use lexi_project::name_kinds::Kind as NameKind;
use lexi_project::operations::{AboutChange, LinkChange};
use lexi_project::project::{Project, can_be_compendium};
use lexi_project::relationships::Kind as Relationship;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::entries::NameData;
use crate::files::CommandError;
use crate::index::Indexes;
use crate::projects::DoneData;

/// How many entries are offered for what the user has typed.
const OFFERED: usize = 8;

/// `ProjectFile` in `details.ts`.
#[derive(Debug, Serialize)]
pub struct FileData {
    path: String,
    name: String,
    group: &'static str,
    /// What type of entry it is, if it is one.
    entry: Option<&'static str>,
}

impl FileData {
    pub fn new(index: &Index, file: &Listed) -> Self {
        Self {
            path: file.path.clone(),
            name: file.shown_name().to_owned(),
            group: index.group_of(&file.path).key(),
            entry: index.form_of(&file.path).map(|f| f.entry_type().key()),
        }
    }
}

/// `LinkTarget` in `details.ts`.
#[derive(Debug, Serialize)]
#[serde(tag = "leads", content = "file", rename_all = "camelCase")]
pub enum TargetData {
    To(FileData),
    /// Several files fit.
    Unclear,
    Here,
    Nowhere,
}

impl TargetData {
    fn of(index: &Index, target: &str) -> Self {
        match index.resolve(target) {
            Target::File(path) => match index.file(&path) {
                Some(file) => Self::To(FileData::new(index, file)),
                None => Self::Nowhere,
            },
            Target::Unclear(_) => Self::Unclear,
            Target::Here => Self::Here,
            Target::Nothing => Self::Nowhere,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct LinkedFromData {
    file: FileData,
    kinds: Vec<Option<String>>,
    /// What is noted about each of these.
    notes: Vec<Option<String>>,
    /// When each of these holds.
    times: Vec<TimesData>,
    #[serde(rename = "inText")]
    in_text: bool,
}

/// `Times` in `moments.ts`.
#[derive(Debug, Serialize)]
pub struct TimesData {
    pub after: Option<String>,
    pub until: Option<String>,
}

/// `Lookup` in `details.ts`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lookup {
    /// The name of the file, as the user sees it.
    name: String,
    /// The file is a Markdown file, so links to and from it count.
    is_text: bool,
    /// The form that it has, if it is an entry of the Compendium.
    form: Option<FormData>,
    /// What the Compendium is called.
    compendium: String,
    /// Where each of the targets leads.
    targets: Vec<TargetData>,
    /// The other files that link to it.
    from: Vec<LinkedFromData>,
    relationships: Vec<RelationshipData>,
}

/// `EntryForm` in `details.ts`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormData {
    key: &'static str,
    entry: &'static str,
    /// Those that a page of this type has, each with its level.
    headings: &'static [(u8, &'static str)],
    name_kinds: Vec<NameKindData>,
    /// What the other entries have.
    used_name_kinds: Vec<String>,
    field_names: Vec<String>,
    values: Vec<(String, Vec<String>)>,
    names: Vec<(String, Vec<String>)>,
    family_first: bool,
    /// Those of the organizations that a character is a member of.
    ranks: Vec<RankData>,
}

impl FormData {
    fn new(index: &Index, form: Form, path: &str, project: &Project) -> Self {
        let kinds = project.name_kinds(index.group_of(path));
        let Used {
            fields,
            values,
            name_kinds,
            names,
            family_first,
        } = index.used_for(path);
        Self {
            key: form.key(),
            entry: form.entry_type().key(),
            headings: form.headings(),
            name_kinds: kinds.into_iter().map(NameKindData::from).collect(),
            used_name_kinds: project.unlisted_name_kinds(name_kinds),
            field_names: fields,
            values,
            names,
            family_first,
            ranks: (index.ranks_for(path).into_iter())
                .map(RankData::from)
                .collect(),
        }
    }
}

/// `NameKind` in `names.ts`.
#[derive(Debug, Serialize)]
pub struct NameKindData {
    name: String,
    heading: Option<&'static str>,
    usage: &'static str,
    patterns: Vec<String>,
    /// Names of this kind are underlined in texts, unless one says otherwise.
    found: bool,
}

impl From<NameKind> for NameKindData {
    fn from(kind: NameKind) -> Self {
        Self {
            name: kind.name,
            heading: kind.heading,
            usage: kind.usage.key(),
            patterns: kind.patterns,
            found: kind.found,
        }
    }
}

/// `Rank` in `titles.ts`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RankData {
    name: String,
    abbreviation: Option<String>,
    addressed_as: Option<String>,
    /// The organization that has it.
    from: String,
}

impl From<Rank> for RankData {
    fn from(rank: Rank) -> Self {
        Self {
            name: rank.name,
            abbreviation: rank.abbreviation,
            addressed_as: rank.addressed_as,
            from: rank.organization,
        }
    }
}

/// `Relationship` in `details.ts`.
#[derive(Debug, Serialize)]
pub struct RelationshipData {
    name: String,
    /// Its name for the other side, if that is another one.
    other: Option<String>,
    heading: Option<&'static str>,
    /// The types of the two entries; empty for any two.
    between: Vec<(&'static str, &'static str)>,
}

impl From<Relationship> for RelationshipData {
    fn from(kind: Relationship) -> Self {
        let between = kind.between.iter();
        Self {
            name: kind.name,
            other: kind.other,
            heading: kind.heading,
            between: between.map(|(a, b)| (a.key(), b.key())).collect(),
        }
    }
}

/// What the index of an open project knows about the file at `path`, and where links with
/// these targets lead. `None` if the project is not open.
#[tauri::command(async)]
pub fn look_up_links(
    indexes: State<'_, Indexes>,
    root: &Path,
    path: &str,
    targets: Vec<String>,
) -> Option<Lookup> {
    let file = Listed::at(path);
    let project = Project::open(root);
    indexes.ask(root, |index| {
        // Another program may hold `lexi.yaml` just now: the form stays all the same.
        let project = project.unwrap_or_else(|_| Project::unread(root, index.compendium()));
        let relationships = project.relationships().into_iter();
        let relationships = relationships.map(RelationshipData::from).collect();
        let form = index.form_of(path);
        let form = form.map(|form| FormData::new(index, form, path, &project));
        Lookup {
            name: index.file(path).unwrap_or(&file).shown_name().to_owned(),
            relationships,
            is_text: file.is_text,
            form,
            compendium: index.compendium().to_owned(),
            targets: (targets.iter()).map(|t| TargetData::of(index, t)).collect(),
            from: (index.linked_from(path).into_iter())
                .map(|l| LinkedFromData {
                    file: FileData::new(index, &l.file),
                    kinds: l.kinds,
                    notes: l.notes,
                    times: (l.times.into_iter())
                        .map(|t| TimesData {
                            after: t.after,
                            until: t.until,
                        })
                        .collect(),
                    in_text: l.in_text,
                })
                .collect(),
        }
    })
}

/// `FoundEntry` in `details.ts`.
#[derive(Debug, Serialize)]
pub struct FoundData {
    pub file: FileData,
    /// The other name or the keyword that fits, if the name of the file does not.
    pub by: Option<String>,
    /// What to write in a link to it, or null if no link can lead there.
    pub target: Option<String>,
}

/// The entries of the Compendium that fit what the user has typed, the best first: those of
/// these types, or all if there are none.
#[tauri::command(async)]
pub fn find_entries(
    indexes: State<'_, Indexes>,
    root: &Path,
    query: &str,
    types: Vec<String>,
) -> Vec<FoundData> {
    let is_wanted = |t: EntryType| types.is_empty() || types.iter().any(|key| key == t.key());
    let found = indexes.ask(root, |index| {
        let found = index.find_entries(query, OFFERED, is_wanted).into_iter();
        let data = found.map(|f| FoundData {
            file: FileData::new(index, &f.file),
            by: f.by,
            target: index.target_for(&f.file.path),
        });
        data.collect()
    });
    found.unwrap_or_default()
}

/// The files that fit what the user types for a link in the text, entries of the Compendium
/// first.
#[tauri::command(async)]
pub fn find_files(indexes: State<'_, Indexes>, root: &Path, query: &str) -> Vec<FoundData> {
    let found = indexes.ask(root, |index| {
        let found = index.find_files(query, OFFERED).into_iter();
        let data = found.map(|f| FoundData {
            file: FileData::new(index, &f.file),
            by: f.by,
            target: index.target_for(&f.file.path),
        });
        data.collect()
    });
    found.unwrap_or_default()
}

/// Where links with these targets lead. `None` if the project is not open.
#[tauri::command(async)]
pub fn where_links_lead(
    indexes: State<'_, Indexes>,
    root: &Path,
    targets: Vec<String>,
) -> Option<Vec<TargetData>> {
    indexes.ask(root, |index| {
        let targets = targets.iter();
        targets.map(|t| TargetData::of(index, t)).collect()
    })
}

/// `CardData` in `card.ts`: what a file says about itself, for the card over a link to it.
#[derive(Debug, Serialize)]
pub struct CardData {
    file: FileData,
    /// Its form, if it is an entry.
    form: Option<&'static str>,
    summary: Option<String>,
    tags: Vec<String>,
    names: Vec<NameData>,
    fields: Vec<FieldData>,
    history: Vec<PastData>,
}

/// `FieldData` in `engine`, without what is in groups.
#[derive(Debug, Serialize)]
pub struct FieldData {
    name: String,
    value: Option<String>,
    groups: [(); 0],
}

/// `PastData` in `engine`.
#[derive(Debug, Serialize)]
pub struct PastData {
    until: String,
    note: Option<String>,
    fields: Vec<FieldData>,
}

fn fields_of(fields: &[Field]) -> Vec<FieldData> {
    let fields = fields.iter().map(|f| FieldData {
        name: f.name.clone(),
        value: f.value.clone(),
        groups: [],
    });
    fields.collect()
}

impl CardData {
    fn of(index: &Index, path: &str) -> Option<Self> {
        let file = FileData::new(index, index.file(path)?);
        let form = index.form_of(path).map(Form::key);
        let metadata = index.contents(path).map(|c| &c.header.metadata);
        let Some(metadata) = metadata else {
            return Some(Self {
                file,
                form,
                summary: None,
                tags: Vec::new(),
                names: Vec::new(),
                fields: Vec::new(),
                history: Vec::new(),
            });
        };
        Some(Self {
            file,
            form,
            summary: metadata.summary.clone(),
            tags: metadata.tags.clone(),
            names: metadata.names.iter().cloned().map(NameData::from).collect(),
            fields: fields_of(&metadata.fields),
            history: (metadata.history.iter())
                .map(|past| PastData {
                    until: past.until.clone(),
                    note: past.note.clone(),
                    fields: fields_of(&past.fields),
                })
                .collect(),
        })
    }
}

/// `LinkLook` in `card.ts`.
#[derive(Debug, Serialize)]
pub struct LinkLook {
    target: TargetData,
    /// The files that fit, if there are several.
    fits: Vec<FileData>,
    card: Option<CardData>,
}

/// Where one link leads, with what the file there says about itself. `None` if the project is
/// not open.
#[tauri::command(async)]
pub fn look_at_link(indexes: State<'_, Indexes>, root: &Path, target: &str) -> Option<LinkLook> {
    indexes.ask(root, |index| {
        let (mut fits, mut card) = (Vec::new(), None);
        match index.resolve(target) {
            Target::File(path) => card = CardData::of(index, &path),
            Target::Unclear(paths) => {
                let files = paths.iter().filter_map(|p| index.file(p));
                fits = files.map(|f| FileData::new(index, f)).collect();
            }
            Target::Here | Target::Nothing => {}
        }
        LinkLook {
            target: TargetData::of(index, target),
            fits,
            card,
        }
    })
}

/// What these files say about themselves. Those that are not there are left out.
#[tauri::command(async)]
pub fn read_cards(indexes: State<'_, Indexes>, root: &Path, paths: Vec<String>) -> Vec<CardData> {
    let cards = indexes.ask(root, |index| {
        let cards = paths.iter().filter_map(|p| CardData::of(index, p));
        cards.collect()
    });
    cards.unwrap_or_default()
}

/// `AboutChange` in `cards.ts`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AboutData {
    Summary(String),
    Tags(Vec<String>),
}

/// Changes the abstract or the tags of a folder, or of a file that is not open.
#[tauri::command(async)]
pub fn change_about(
    indexes: State<'_, Indexes>,
    root: &Path,
    path: &str,
    change: AboutData,
) -> Result<DoneData, CommandError> {
    let change = match &change {
        AboutData::Summary(text) => AboutChange::Summary(text),
        AboutData::Tags(tags) => AboutChange::Tags(tags),
    };
    let done = {
        let _operating = indexes.operating(root);
        Project::open(root)?.change_about(path, change)?
    };
    Ok(done.into())
}

/// What to write in a link so that it leads to the file at `path`, or `None` if no link can.
#[tauri::command(async)]
pub fn link_target_for(indexes: State<'_, Indexes>, root: &Path, path: &str) -> Option<String> {
    // The file can have been made just now.
    indexes.catch_up(root);
    indexes.ask(root, |index| index.target_for(path))?
}

/// `Bond` in `details.ts`: what links in a header say besides their target.
#[derive(Debug, Deserialize)]
pub struct BondData {
    kind: Option<String>,
    after: Option<String>,
    until: Option<String>,
}

impl From<BondData> for Bond {
    fn from(data: BondData) -> Self {
        let BondData { kind, after, until } = data;
        Self {
            kind,
            times: Times { after, until },
        }
    }
}

/// What happens to links in a header (`LinkChange` in `details.ts`).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LinkChangeData {
    /// They get this kind and hold at this time; without it they go.
    Into(Option<BondData>),
    Note(String),
}

/// Changes the links of one kind and time to the file `to`, in the header of a file that is not open.
#[tauri::command(async)]
pub fn change_links(
    indexes: State<'_, Indexes>,
    root: &Path,
    path: &str,
    to: &str,
    bond: BondData,
    change: LinkChangeData,
) -> Result<DoneData, CommandError> {
    let project = Project::open(root)?;
    let bond = Bond::from(bond);
    let change = match change {
        LinkChangeData::Into(into) => LinkChange::Into(into.map(Bond::from)),
        LinkChangeData::Note(ref note) => LinkChange::Note(note),
    };
    let done = {
        let operating = indexes.operating(root);
        operating.with_index(root, |index| {
            project.change_header_links(index, path, to, &bond, &change)
        })?
    };
    indexes.written();
    Ok(done.into())
}

/// Adds a kind of relationship to those of the project.
#[tauri::command(async)]
pub fn add_relationship(root: &Path, name: &str, other: Option<&str>) -> Result<(), CommandError> {
    Ok(Project::open(root)?.add_relationship(name, other)?)
}

/// Adds a kind of name for entries of the type of the one at `path`. `usage` is "in front" or
/// "behind", or none; `pattern` says what it is built from.
#[tauri::command(async)]
pub fn add_name_kind(
    root: &Path,
    path: &str,
    name: &str,
    usage: Option<&str>,
    pattern: Option<&str>,
) -> Result<(), CommandError> {
    let project = Project::open(root)?;
    let group = Group::of(path, project.compendium());
    Ok(project.add_name_kind(group, name, usage, pattern)?)
}

/// `CompendiumChange` in `project.ts`: what another name for the Compendium means.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompendiumData {
    /// It can have the name.
    possible: bool,
    /// So many links say the path of its folder, and follow.
    links: usize,
}

#[tauri::command(async)]
pub fn look_at_compendium_name(
    indexes: State<'_, Indexes>,
    root: &Path,
    name: &str,
) -> CompendiumData {
    let links = indexes.ask(root, |index| index.links_with_folder(index.compendium()));
    CompendiumData {
        possible: can_be_compendium(name.trim()),
        links: links.unwrap_or_default(),
    }
}
