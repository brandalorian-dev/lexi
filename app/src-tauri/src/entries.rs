//! What the interface asks and does when an entry of the Compendium gets another name, goes to
//! the Archive or is deleted, or a rank of an organization changes (M4_PLAN 3.4).

use std::path::Path;

use lexi_core::markdown::metadata_of;
use lexi_core::metadata::{MetadataEntry, Name, Times};
use lexi_project::details::LinksInto;
use lexi_project::file;
use lexi_project::index::{Index, Listed};
use lexi_project::operations::{Action, EntryChange, GroupChange, LinksTo, NameChange};
use lexi_project::project::Project;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::details::{NameKindData, TimesData};
use crate::files::CommandError;
use crate::index::Indexes;
use crate::projects::DoneData;

/// `LinksInto` in `renaming.ts`.
#[derive(Debug, Default, Serialize)]
pub struct IntoData {
    /// What linked words say, and how many say it.
    words: Vec<(String, usize)>,
    relationships: usize,
    assignments: usize,
    files: usize,
}

impl From<LinksInto> for IntoData {
    fn from(into: LinksInto) -> Self {
        Self {
            words: into.words,
            relationships: into.relationships,
            assignments: into.assignments,
            files: into.files,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct NameData {
    name: Option<String>,
    kind: Option<String>,
    #[serde(flatten)]
    times: TimesData,
    /// "yes" or "no", if it is said.
    underline: Option<&'static str>,
}

impl From<Name> for NameData {
    fn from(name: Name) -> Self {
        let Times { after, until } = name.times;
        Self {
            name: name.name,
            kind: name.kind,
            times: TimesData { after, until },
            underline: name.underline.map(|on| if on { "yes" } else { "no" }),
        }
    }
}

/// `EntryData` in `renaming.ts`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryData {
    path: String,
    name: String,
    entry: &'static str,
    names: Vec<NameData>,
    /// The names can be read, and changed.
    readable: bool,
    name_kinds: Vec<NameKindData>,
    family_first: bool,
    into: IntoData,
}

impl EntryData {
    /// `None` for a file that is no entry.
    fn new(index: &Index, project: &Project, file: &Listed) -> Option<Self> {
        let path = &*file.path;
        let form = index.form_of(path)?;
        // As they are now: the index can be a moment behind, and a change goes by their numbers.
        let (text, _) = file::read(&project.root().join(path)).ok()?;
        let header = metadata_of(&text);
        let readable = header.problem.is_none() && !header.unusable.contains(&MetadataEntry::Names);
        let names = header.metadata.names.into_iter();
        let kinds = project.name_kinds(index.group_of(path)).into_iter();
        Some(Self {
            path: path.to_owned(),
            name: file.shown_name().to_owned(),
            entry: form.entry_type().key(),
            names: names.map(NameData::from).collect(),
            readable,
            name_kinds: kinds.map(NameKindData::from).collect(),
            family_first: index.used_for(path).family_first,
            into: index.links_into(&[path], true).into(),
        })
    }
}

pub fn opened(root: &Path, index: &Index) -> Project {
    Project::open(root).unwrap_or_else(|_| Project::unread(root, index.compendium()))
}

/// An entry with the links to it; `None` if the file is none.
#[tauri::command(async)]
pub fn look_at_entry(indexes: State<'_, Indexes>, root: &Path, path: &str) -> Option<EntryData> {
    // Most files that get another name are none, and need not wait.
    if !indexes.ask(root, |index| index.form_of(path).is_some())? {
        return None;
    }
    indexes.catch_up(root);
    let entry = indexes.ask(root, |index| {
        EntryData::new(index, &opened(root, index), index.file(path)?)
    });
    entry.flatten()
}

/// The characters that are or were members of an organization.
#[tauri::command(async)]
pub fn look_at_members(
    indexes: State<'_, Indexes>,
    root: &Path,
    organization: &str,
) -> Vec<EntryData> {
    indexes.catch_up(root);
    let members = indexes.ask(root, |index| {
        let project = opened(root, index);
        let members = index.members_of(organization).into_iter();
        let data = members.filter_map(|file| EntryData::new(index, &project, file));
        data.collect()
    });
    members.unwrap_or_default()
}

/// The links to the entries among some files and folders from everything else.
#[tauri::command(async)]
pub fn look_at_links_into(
    indexes: State<'_, Indexes>,
    root: &Path,
    paths: Vec<String>,
) -> IntoData {
    let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
    indexes.catch_up(root);
    let into = indexes.ask(root, |index| index.links_into(&paths, false));
    into.unwrap_or_default().into()
}

/// How often these names stand in the texts of the project without a link.
#[tauri::command(async)]
pub fn count_mentions(
    indexes: State<'_, Indexes>,
    root: &Path,
    names: Vec<String>,
) -> Result<usize, CommandError> {
    let texts = |index: &Index| -> Vec<String> {
        let files = index.files().filter(|f| f.is_text);
        files.map(|f| f.path.clone()).collect()
    };
    let files = indexes.ask(root, texts).unwrap_or_default();
    Ok(Project::open(root)?.mentions(&files, &names))
}

/// `EntryAction` in `renaming.ts`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ActionData {
    Stay,
    Rename(String, String),
    Archive(Vec<String>),
    Delete(Vec<String>),
}

#[derive(Debug, Deserialize)]
pub struct NameRowData {
    /// Its number in the header now, or -1 if it is new.
    from: i64,
    name: Option<String>,
    kind: Option<String>,
    #[serde(default)]
    after: Option<String>,
    #[serde(default)]
    until: Option<String>,
    #[serde(default)]
    underline: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct GroupChangeData {
    field: String,
    at: usize,
    name: String,
    text: String,
}

/// `LinksTo` in `renaming.ts`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LinksToData {
    Keep,
    Remove,
    Say(Vec<(String, String)>),
}

/// `EntryChange` in `renaming.ts`.
#[derive(Debug, Deserialize)]
pub struct EntryChangeData {
    path: String,
    #[serde(default)]
    names: Option<Vec<NameRowData>>,
    #[serde(default)]
    group: Option<GroupChangeData>,
    links: LinksToData,
}

impl From<EntryChangeData> for EntryChange {
    fn from(data: EntryChangeData) -> Self {
        let names = data.names.map(|names| {
            let names = names.into_iter().map(|n| NameChange {
                from: usize::try_from(n.from).ok(),
                name: n.name,
                kind: n.kind,
                underline: n.underline.map(|on| on == "yes"),
                times: Times {
                    after: n.after,
                    until: n.until,
                },
            });
            names.collect()
        });
        let group = data.group.map(|g| GroupChange {
            field: g.field,
            at: g.at,
            name: g.name,
            text: g.text,
        });
        Self {
            path: data.path,
            names,
            group,
            links: match data.links {
                LinksToData::Keep => LinksTo::Keep,
                LinksToData::Remove => LinksTo::Remove,
                LinksToData::Say(words) => LinksTo::Say(words),
            },
        }
    }
}

/// Renames, archives or deletes entries, or lets them stay, and changes along with it their
/// names and the links to them. For `archive` and `delete` without changes, the links from
/// outside to all entries there are removed.
#[tauri::command(async)]
pub fn change_entries(
    indexes: State<'_, Indexes>,
    root: &Path,
    action: ActionData,
    changes: Vec<EntryChangeData>,
    names: Vec<String>,
) -> Result<DoneData, CommandError> {
    let operating = indexes.operating(root);
    let project = Project::open(root)?;
    let mut changes: Vec<EntryChange> = changes.into_iter().map(EntryChange::from).collect();
    let paths: Vec<&str> = match &action {
        ActionData::Archive(paths) | ActionData::Delete(paths) => {
            paths.iter().map(String::as_str).collect()
        }
        _ => Vec::new(),
    };
    let done = operating.with_index(root, |index| {
        changes.extend(
            index
                .entries_in(&paths)
                .into_iter()
                .map(|path| EntryChange {
                    path,
                    names: None,
                    group: None,
                    links: LinksTo::Remove,
                }),
        );
        let action = match &action {
            ActionData::Stay => Action::Stay,
            ActionData::Rename(path, name) => Action::Rename(path, name),
            ActionData::Archive(_) => Action::Archive(&paths),
            ActionData::Delete(_) => Action::Delete(&paths),
        };
        project.change_entries(index, &names, action, &changes)
    })?;
    indexes.written();
    Ok(done.into())
}
