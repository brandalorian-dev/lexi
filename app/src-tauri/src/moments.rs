//! The moments of a project (`lexi_project::operations::MomentChange`), for the Information
//! pane.

use std::path::Path;

use lexi_project::index::{Index, Listed};
use lexi_project::operations::MomentChange;
use lexi_project::project::Project;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::details::FileData;
use crate::files::CommandError;
use crate::index::Indexes;
use crate::projects::DoneData;

/// `MomentUse` in `moments.ts`. The folders with it are in the project's tree.
#[derive(Debug, Serialize)]
pub struct MomentData {
    name: String,
    /// It is in the project's list, or before all of them.
    listed: bool,
    files: Vec<FileData>,
    profiles: Vec<FileData>,
    /// The period that has the same name.
    period: Option<FileData>,
}

/// What has the moments of an open project.
#[tauri::command(async)]
pub fn look_at_moments(
    indexes: State<'_, Indexes>,
    root: &Path,
) -> Result<Vec<MomentData>, CommandError> {
    let project = Project::open(root)?;
    let used = indexes.ask(root, |index: &Index| {
        let file = |file: &Listed| FileData::new(index, file);
        let used = index.moments(project.moments()).into_iter();
        let data = used.map(|m| MomentData {
            name: m.name,
            listed: m.listed,
            files: m.files.iter().map(file).collect(),
            profiles: m.profiles.iter().map(file).collect(),
            period: m.period.as_ref().map(file),
        });
        data.collect()
    });
    Ok(used.unwrap_or_default())
}

/// `MomentChange` in `moments.ts`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChangeData {
    Add(String),
    Move(String, usize),
    Rename(String, String),
    /// With what takes its place, if it is used.
    Remove(String, Option<String>),
}

/// Changes the list of moments, and with a new name all that has the old one.
#[tauri::command(async)]
pub fn change_moments(
    indexes: State<'_, Indexes>,
    root: &Path,
    change: ChangeData,
) -> Result<DoneData, CommandError> {
    let change = match &change {
        ChangeData::Add(name) => MomentChange::Add(name),
        ChangeData::Move(name, to) => MomentChange::Move(name, *to),
        ChangeData::Rename(from, to) => MomentChange::Rename(from, to),
        ChangeData::Remove(name, instead) => MomentChange::Remove(name, instead.as_deref()),
    };
    let operating = indexes.operating(root);
    let project = Project::open(root)?;
    let done = operating.with_index(root, |index| project.change_moments(index, change))?;
    Ok(done.into())
}

/// Lets a folder, or a file that is not open, take place at a moment, or at none.
#[tauri::command(async)]
pub fn set_moment(
    indexes: State<'_, Indexes>,
    root: &Path,
    path: &str,
    moment: Option<&str>,
) -> Result<DoneData, CommandError> {
    let done = {
        let _operating = indexes.operating(root);
        Project::open(root)?.set_moment(path, moment)?
    };
    Ok(done.into())
}
