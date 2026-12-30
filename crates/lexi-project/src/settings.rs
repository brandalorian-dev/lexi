//! Lexi's own small YAML files in a project: `lexi.yaml` and `folder.yaml` (ADR-0014).

use std::path::Path;

use lexi_core::markdown::{
    HeaderMetadata, HeaderProblem, HeaderStyle, with_yaml_metadata, with_yaml_name_kinds,
    with_yaml_relationships, with_yaml_style, yaml_metadata, yaml_name_kinds, yaml_relationships,
    yaml_style, yaml_unread_moment,
};
use lexi_core::metadata::{NameKind, Relationship};
use lexi_core::yaml::{self, Value, YamlProblem};
use lexi_core::{Metadata, Style};

use crate::file::{self, Expect, FileError, Version};

/// One of the files, with what is needed to write it back as it was.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    /// The contents with `\n` line ends and without a byte order mark.
    text: String,
    bom: bool,
    crlf: bool,
    /// `None` for a file that does not exist yet.
    version: Option<Version>,
}

impl Settings {
    /// Reads the file. One that does not exist is empty.
    ///
    /// # Errors
    /// [`FileError::NotText`] or the system's error.
    pub fn read(path: &Path) -> Result<Self, FileError> {
        let (text, version) = match file::read(path) {
            Ok(read) => read,
            Err(FileError::Missing) => return Ok(Self::default()),
            Err(e) => return Err(e),
        };
        let bom = text.starts_with('\u{feff}');
        let text = text.trim_start_matches('\u{feff}');
        Ok(Self {
            crlf: text.contains("\r\n"),
            text: text.replace("\r\n", "\n"),
            bom,
            version: Some(version),
        })
    }

    #[must_use]
    pub fn exists(&self) -> bool {
        self.version.is_some()
    }

    /// Whether nothing is written in the file.
    #[must_use]
    pub fn is_blank(&self) -> bool {
        self.text.trim().is_empty()
    }

    /// The value of an entry (see [`yaml::get`]).
    ///
    /// # Errors
    /// The file is not a list of named entries.
    pub fn get(&self, key: &str) -> Result<Option<Value>, YamlProblem> {
        yaml::get(&self.text, key)
    }

    /// Sets or removes an entry and leaves the rest as it is (see [`yaml::set`]).
    ///
    /// # Errors
    /// The file cannot be changed safely; it stays as it was.
    pub fn set(&mut self, key: &str, value: Option<&Value>) -> Result<(), YamlProblem> {
        self.text = yaml::set(&self.text, key, value)?;
        Ok(())
    }

    /// The settings under `style` (ADR-0012).
    #[must_use]
    pub fn style(&self) -> HeaderStyle {
        yaml_style(&self.text)
    }

    /// Changes the settings under `style` that differ, and leaves the rest as it is.
    ///
    /// # Errors
    /// The file cannot be changed safely; it stays as it was.
    pub fn set_style(&mut self, style: &Style) -> Result<(), YamlProblem> {
        self.text = with_yaml_style(&self.text, &self.style(), style)?;
        Ok(())
    }

    /// The project's own kinds of relationships (ADR-0018).
    ///
    /// # Errors
    /// The file or the entry cannot be read.
    pub fn relationships(&self) -> Result<Vec<Relationship>, HeaderProblem> {
        yaml_relationships(&self.text)
    }

    /// Changes them, and leaves the rest as it is.
    ///
    /// # Errors
    /// The file cannot be changed safely; it stays as it was.
    pub fn set_relationships(&mut self, kinds: &[Relationship]) -> Result<(), HeaderProblem> {
        self.text = with_yaml_relationships(&self.text, kinds)?;
        Ok(())
    }

    /// The project's own kinds of names (ADR-0019).
    ///
    /// # Errors
    /// The file or the entry cannot be read.
    pub fn name_kinds(&self) -> Result<Vec<NameKind>, HeaderProblem> {
        yaml_name_kinds(&self.text)
    }

    /// Changes them, and leaves the rest as it is.
    ///
    /// # Errors
    /// The file cannot be changed safely; it stays as it was.
    pub fn set_name_kinds(&mut self, kinds: &[NameKind]) -> Result<(), HeaderProblem> {
        self.text = with_yaml_name_kinds(&self.text, kinds)?;
        Ok(())
    }

    /// What `folder.yaml` says about its folder, such as its tags (ADR-0018).
    #[must_use]
    pub fn metadata(&self) -> HeaderMetadata {
        yaml_metadata(&self.text)
    }

    /// Whether it names a moment where Lexi cannot read it.
    pub(crate) fn has_unread_moment(&self, name: &str) -> bool {
        yaml_unread_moment(&self.text, &self.metadata(), name)
    }

    /// Changes it, and leaves the rest as it is.
    ///
    /// # Errors
    /// The file cannot be changed safely; it stays as it was.
    pub fn set_metadata(&mut self, metadata: &Metadata) -> Result<(), HeaderProblem> {
        self.text = with_yaml_metadata(&self.text, metadata)?;
        Ok(())
    }

    /// Writes the file, if it is still what was read.
    ///
    /// # Errors
    /// [`FileError::Changed`] if another program changed it, or what [`file::write`]
    /// reports.
    pub fn write(&mut self, path: &Path) -> Result<(), FileError> {
        let mut text = if self.crlf {
            self.text.replace('\n', "\r\n")
        } else {
            self.text.clone()
        };
        if self.bom {
            text.insert(0, '\u{feff}');
        }
        let expect = self.version.clone().map_or(Expect::New, Expect::Same);
        self.version = Some(file::write(path, &text, &expect)?);
        Ok(())
    }
}
