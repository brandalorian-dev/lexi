//! What the Information pane asks the index of a project (`lexi_project::details`).

use std::path::Path;

use lexi_project::details::Group;
use lexi_project::index::{Index, Listed, Target};
use lexi_project::project::Project;
use serde::Serialize;
use tauri::State;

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
}

impl From<&Listed> for FileData {
    fn from(file: &Listed) -> Self {
        Self {
            path: file.path.clone(),
            name: file.shown_name().to_owned(),
            group: Group::of(&file.path).key(),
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
                Some(file) => Self::To(file.into()),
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
    #[serde(rename = "inText")]
    in_text: bool,
}

/// `Lookup` in `details.ts`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lookup {
    /// The file is a Markdown file, so links to and from it count.
    is_text: bool,
    is_entry: bool,
    /// Where each of the targets leads.
    targets: Vec<TargetData>,
    /// The other files that link to it.
    from: Vec<LinkedFromData>,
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
    indexes.ask(root, |index| Lookup {
        is_text: file.is_text,
        is_entry: file.is_entry(),
        targets: (targets.iter()).map(|t| TargetData::of(index, t)).collect(),
        from: (index.linked_from(path).into_iter())
            .map(|l| LinkedFromData {
                file: (&l.file).into(),
                kinds: l.kinds,
                in_text: l.in_text,
            })
            .collect(),
    })
}

/// `FoundEntry` in `details.ts`.
#[derive(Debug, Serialize)]
pub struct FoundData {
    file: FileData,
    /// The other name or the keyword that fits, if the name of the file does not.
    by: Option<String>,
    /// What to write in a link to it, or null if no link can lead there.
    target: Option<String>,
}

/// The entries of the Compendium that fit what the user has typed, the best first.
#[tauri::command(async)]
pub fn find_entries(indexes: State<'_, Indexes>, root: &Path, query: &str) -> Vec<FoundData> {
    let found = indexes.ask(root, |index| {
        let found = index.find_entries(query, OFFERED).into_iter();
        let data = found.map(|f| FoundData {
            file: (&f.file).into(),
            by: f.by,
            target: index.target_for(&f.file.path),
        });
        data.collect()
    });
    found.unwrap_or_default()
}

/// Takes the links of one kind to the file `to` out of the header of a file that is not open.
#[tauri::command(async)]
pub fn remove_links(
    indexes: State<'_, Indexes>,
    root: &Path,
    path: &str,
    to: &str,
    kind: Option<&str>,
) -> Result<DoneData, CommandError> {
    let project = Project::open(root)?;
    let done = {
        let operating = indexes.operating(root);
        operating.with_index(root, |index| project.remove_links(index, path, to, kind))?
    };
    indexes.written();
    Ok(done.into())
}
