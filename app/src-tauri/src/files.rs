//! The interface's file commands: `lexi_project::file` behind Tauri's IPC.

use std::path::{Path, PathBuf};

use lexi_project::file::{self, Expect, FileError};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::index::Indexes;

/// An error as the interface sees it (`FileError` in `files.ts`).
#[derive(Debug, Serialize)]
pub struct CommandError {
    kind: &'static str,
    message: String,
}

impl CommandError {
    pub fn new(kind: &'static str, message: &impl ToString) -> Self {
        Self {
            kind,
            message: message.to_string(),
        }
    }
}

impl From<FileError> for CommandError {
    fn from(e: FileError) -> Self {
        let kind = match e {
            FileError::NotText => "notText",
            FileError::Changed => "changed",
            FileError::Missing => "missing",
            FileError::Exists => "exists",
            FileError::ReadOnly => "readOnly",
            FileError::Io(_) => "other",
        };
        Self::new(kind, &e)
    }
}

#[derive(Debug, Serialize)]
pub struct OpenedFile {
    text: String,
    version: String,
}

/// What a write expects on disk (see [`Expect`]).
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ExpectArg {
    Any,
    Same { version: String },
    New,
}

impl From<ExpectArg> for Expect {
    fn from(arg: ExpectArg) -> Self {
        match arg {
            ExpectArg::Any => Self::Any,
            ExpectArg::Same { version } => Self::Same(version.into()),
            ExpectArg::New => Self::New,
        }
    }
}

#[tauri::command(async)]
pub fn read_file(path: &Path) -> Result<OpenedFile, CommandError> {
    let (text, version) = file::read(path)?;
    Ok(OpenedFile {
        text,
        version: version.as_str().to_owned(),
    })
}

#[tauri::command(async)]
pub fn write_file(
    indexes: State<'_, Indexes>,
    path: &Path,
    text: &str,
    expect: ExpectArg,
) -> Result<String, CommandError> {
    let version = file::write(path, text, &expect.into())?;
    indexes.written(path);
    Ok(version.as_str().to_owned())
}

#[tauri::command(async)]
pub fn check_file(path: &Path, version: String) -> Result<(), CommandError> {
    Ok(file::check(path, &version.into())?)
}

/// Those of the files that have the contents of that version.
#[tauri::command(async)]
pub fn find_same(paths: Vec<PathBuf>, version: String) -> Vec<PathBuf> {
    let version = version.into();
    let mut same = paths;
    same.retain(|path| file::check(path, &version).is_ok());
    same
}

/// A name for the file that is the same whatever path leads to it.
#[tauri::command(async)]
pub fn file_identity(path: &Path) -> String {
    file::identity(path).to_string_lossy().into_owned()
}

/// The file or project to open at start: `LEXI_OPEN` if it is set (the input tests use it,
/// because msedgedriver turns every argument into a switch), else the first argument
/// that is not a switch.
pub fn named_at_start() -> Option<PathBuf> {
    let named = match std::env::var_os("LEXI_OPEN") {
        Some(path) => Some(path),
        None => first_file(std::env::args_os().skip(1)),
    };
    let path = named.filter(|p| !p.is_empty())?;
    // Relative to the folder Lexi was started in.
    Some(std::path::absolute(&path).unwrap_or_else(|_| path.into()))
}

fn first_file(args: impl Iterator<Item = std::ffi::OsString>) -> Option<std::ffi::OsString> {
    let mut args = args.skip_while(|a| a.as_encoded_bytes().starts_with(b"-") && a != "--");
    match args.next() {
        // After "--" everything is a file name.
        Some(arg) if arg == "--" => args.next(),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::first_file;

    #[test]
    fn finds_the_file_argument() {
        let find = |args: &[&str]| {
            first_file(args.iter().map(Into::into)).map(|a| a.into_string().unwrap())
        };
        assert_eq!(find(&[]), None);
        assert_eq!(find(&["a b.md"]).as_deref(), Some("a b.md"));
        assert_eq!(find(&["--flag", "a.md"]).as_deref(), Some("a.md"));
        assert_eq!(find(&["--", "-a.md"]).as_deref(), Some("-a.md"));
        assert_eq!(find(&["--flag"]), None);
    }
}
