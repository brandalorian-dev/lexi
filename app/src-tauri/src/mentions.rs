//! The words that the page underlines, and where entries are mentioned (`lexi_project::mentions`).

use std::path::Path;

use lexi_core::keywords::Role;
use lexi_project::index::{Index, Listed};
use lexi_project::mentions::Words;
use serde::Serialize;
use tauri::State;

use crate::details::{FileData, FoundData};
use crate::entries::opened;
use crate::index::Indexes;

/// `KeywordData` in `keywords.ts`.
#[derive(Debug, Serialize)]
pub struct KeywordData {
    /// The entries, by the numbers that the words name them with.
    entries: Vec<FileData>,
    /// Each with the number of its entry and that of its role, as `Keywords` in `lexi-wasm`
    /// has them.
    words: Vec<(String, u32, u8)>,
}

fn words_of(root: &Path, index: &Index) -> Words {
    let project = opened(root, index);
    index.words(|group| project.name_kinds(group))
}

/// The words that lead to entries. `None` if the project is not open.
#[tauri::command(async)]
pub fn read_keywords(indexes: State<'_, Indexes>, root: &Path) -> Option<KeywordData> {
    indexes.ask(root, |index| {
        let Words { entries, words } = words_of(root, index);
        let words = words.into_iter().map(|word| {
            let role = match word.role {
                Role::InFront => 0,
                Role::Within => 1,
                Role::Name => 2,
                Role::Behind => 3,
            };
            (word.text, word.entry, role)
        });
        KeywordData {
            words: words.collect(),
            entries: entries.iter().map(|e| FileData::new(index, e)).collect(),
        }
    })
}

/// `MentionLook` in `keywords.ts`.
#[derive(Debug, Serialize)]
pub struct MentionLook {
    /// The entries that the text of the file mentions.
    entries: Vec<FoundData>,
    /// The files whose text mentions it, if it is an entry.
    from: Vec<FileData>,
}

/// Which entries a file mentions, and which files mention it. `None` if the project is not
/// open. The first time all files are read.
#[tauri::command(async)]
pub fn look_at_mentions(
    indexes: State<'_, Indexes>,
    root: &Path,
    path: &str,
) -> Option<MentionLook> {
    let words = |index: &Index| words_of(root, index);
    indexes.ask_mentions(root, words, |index, mentions| {
        let files = index.versions();
        let found = |file: &Listed| FoundData {
            file: FileData::new(index, file),
            by: None,
            target: index.target_for(&file.path),
        };
        let from = mentions.of_entry(path, &files).into_iter();
        MentionLook {
            entries: mentions.in_file(path).map(found).collect(),
            from: (from.filter_map(|path| index.file(path)))
                .map(|file| FileData::new(index, file))
                .collect(),
        }
    })
}
