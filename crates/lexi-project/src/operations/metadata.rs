//! Changing what a folder, or a file that is not open, says about itself (M4_PLAN 3.5, 3.10).

use lexi_core::Metadata;
use lexi_core::markdown::{metadata_of, with_metadata};
use lexi_core::metadata::Bond;
use serde::{Deserialize, Serialize};

use super::links::Kept;
use super::{Done, OperationError, Result, TRIES, Undo, before_change, folder_file, is_folder};
use crate::file::{self, Expect, FileError};
use crate::index::{Index, Target};
use crate::project::{Project, text_stem};
use crate::settings::Settings;

/// What happens to links in a header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkChange<'a> {
    /// They get another kind or hold at another time; without either they go.
    Into(Option<Bond>),
    /// They get another note, or none if it is empty.
    Note(&'a str),
}

/// What a card can change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AboutChange<'a> {
    Summary(&'a str),
    Tags(&'a [String]),
}

/// What a folder said about itself before one of these was changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct AboutBefore {
    folder: String,
    said: Said,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Said {
    Summary(Option<String>),
    Tags(Vec<String>),
}

impl Project {
    /// Changes the abstract or the tags of a folder, or of a file that is not open.
    ///
    /// # Errors
    /// As for [`change_metadata`](Self::change_metadata), or [`OperationError::Damaged`] if
    /// the `folder.yaml` cannot be changed.
    pub fn change_about(&self, path: &str, change: AboutChange) -> Result<Done> {
        let put = |m: &mut Metadata| match change {
            AboutChange::Summary(text) => m.put_summary(text),
            AboutChange::Tags(tags) => m.put_tags(tags),
        };
        if !is_folder(&self.on_disk(path)?) {
            return self.change_metadata(path, put);
        }
        let before = self.about(path)?;
        self.edit_about(path, put)?;
        if self.about(path)? == before {
            return Ok(Done::default());
        }
        let said = match change {
            AboutChange::Summary(_) => Said::Summary(before.summary),
            AboutChange::Tags(_) => Said::Tags(before.tags),
        };
        Ok(Done {
            undo: Some(Undo::of_about(AboutBefore {
                folder: path.to_owned(),
                said,
            })),
            ..Done::default()
        })
    }

    pub(super) fn about_back(&self, before: &AboutBefore) -> Result<Done> {
        self.folder(&before.folder)?;
        self.edit_about(&before.folder, |m| match &before.said {
            Said::Summary(text) => m.summary.clone_from(text),
            Said::Tags(tags) => m.tags.clone_from(tags),
        })?;
        Ok(Done::default())
    }

    /// What a folder says about itself.
    fn about(&self, path: &str) -> Result<Metadata> {
        let settings = Settings::read(&folder_file(&self.folder(path)?))?;
        Ok(settings.metadata().metadata)
    }

    pub(super) fn edit_about(&self, folder: &str, change: impl Fn(&mut Metadata)) -> Result<()> {
        self.edit_folder_file(folder, |settings| {
            let mut metadata = settings.metadata().metadata;
            change(&mut metadata);
            let set = settings.set_metadata(&metadata);
            set.map_err(|_| OperationError::Damaged)
        })
    }

    /// Changes the metadata in the header of a Markdown file. If another program writes the
    /// file meanwhile, `change` is called again with what it says then. [`Done::moved`] has
    /// the file at its place, unless nothing had to change.
    ///
    /// # Errors
    /// [`OperationError::Header`] if the header cannot be read, or not be changed without
    /// changing something else, or why the file could not be written.
    pub fn change_metadata(&self, path: &str, change: impl Fn(&mut Metadata)) -> Result<Done> {
        let disk = self.item(path)?;
        if text_stem(path).is_none() {
            return Err(FileError::NotText.into());
        }
        let mut done = Done::default();
        for left in (0..TRIES).rev() {
            let (before, version) = file::read(&disk)?;
            let was = metadata_of(&before).metadata;
            let mut metadata = was.clone();
            change(&mut metadata);
            if metadata == was {
                break;
            }
            let after = with_metadata(&before, &metadata).map_err(|_| OperationError::Header)?;
            before_change();
            match file::write(&disk, &after, &Expect::Same(version)) {
                Err(FileError::Changed) if left > 0 => {}
                written => {
                    let version = written?.as_str().to_owned();
                    done.moved.push((path.to_owned(), path.to_owned()));
                    done.undo = Some(Undo::of_text(Kept {
                        path: path.to_owned(),
                        version,
                        text: before,
                        after: None,
                    }));
                    break;
                }
            }
        }
        Ok(done)
    }

    /// Changes the links of one kind and time that lead to the file `to`, in the header of
    /// another file.
    ///
    /// # Errors
    /// As for [`change_metadata`](Self::change_metadata).
    pub fn change_header_links(
        &self,
        index: &Index,
        path: &str,
        to: &str,
        bond: &Bond,
        change: &LinkChange,
    ) -> Result<Done> {
        let leads = |target: &str| matches!(index.resolve(target), Target::File(f) if f == to);
        self.change_metadata(path, |metadata| match change {
            LinkChange::Into(into) => metadata.change_links(bond, into.as_ref(), leads),
            LinkChange::Note(note) => metadata.set_note(bond, note, leads),
        })
    }

    /// Gives a file its text back, if nothing has changed it since.
    pub(super) fn text_back(&self, kept: &Kept) -> Result<()> {
        let disk = self.item(&kept.path)?;
        before_change();
        file::write(
            &disk,
            &kept.text,
            &Expect::Same(kept.version.clone().into()),
        )?;
        Ok(())
    }
}
