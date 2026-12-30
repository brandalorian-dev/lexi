//! Changing what a file that is not open says about itself (M4_PLAN 3.5).

use lexi_core::Metadata;
use lexi_core::markdown::{metadata_of, with_metadata};

use super::links::Kept;
use super::{Done, OperationError, Result, TRIES, before_change};
use crate::file::{self, Expect, FileError};
use crate::index::{Index, Target};
use crate::project::{Project, text_stem};

/// What happens to links in a header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkChange<'a> {
    /// They get another kind; without one they go.
    Kind(Option<&'a str>),
    /// They get another note, or none if it is empty.
    Note(&'a str),
}

impl Project {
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
                    done.undo = Some(super::Undo::of_text(Kept {
                        path: path.to_owned(),
                        version,
                        text: before,
                    }));
                    break;
                }
            }
        }
        Ok(done)
    }

    /// Changes the links of one kind that lead to the file `to`, in the header of another file.
    /// `kind` is `None` for those without a kind.
    ///
    /// # Errors
    /// As for [`change_metadata`](Self::change_metadata).
    pub fn change_header_links(
        &self,
        index: &Index,
        path: &str,
        to: &str,
        kind: Option<&str>,
        change: LinkChange,
    ) -> Result<Done> {
        let leads = |target: &str| matches!(index.resolve(target), Target::File(f) if f == to);
        self.change_metadata(path, |metadata| match change {
            LinkChange::Kind(into) => metadata.change_links(kind, into, leads),
            LinkChange::Note(note) => metadata.set_note(kind, note, leads),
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
