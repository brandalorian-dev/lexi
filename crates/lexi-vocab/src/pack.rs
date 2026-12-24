//! A pack as Lexi uses it, and the file it is kept in: JSON in one `.lexipack` file.

use std::collections::HashSet;
use std::fmt;

use lexi_project::names::folded;
use serde::{Deserialize, Serialize};

/// The version of the format that this Lexi writes, and the highest it reads.
pub const FORMAT: u32 = 1;

/// The ending of a built pack.
pub const ENDING: &str = "lexipack";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pack {
    /// Stays the same for all versions of a pack.
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub topics: Vec<Topic>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Topic {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The words outside groups.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<Word>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<Group>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub topics: Vec<Topic>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Group {
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<Word>,
}

/// A word or a phrase.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "WordForm", into = "WordForm")]
pub struct Word {
    pub word: String,
    pub note: Option<String>,
    pub definition: Option<String>,
    pub tags: Vec<String>,
}

/// A word in the file: only its text if it carries nothing else.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum WordForm {
    Plain(String),
    Full {
        word: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        note: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        definition: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tags: Vec<String>,
    },
}

impl From<WordForm> for Word {
    fn from(form: WordForm) -> Self {
        match form {
            WordForm::Plain(word) => Self {
                word,
                ..Self::default()
            },
            WordForm::Full {
                word,
                note,
                definition,
                tags,
            } => Self {
                word,
                note,
                definition,
                tags,
            },
        }
    }
}

impl From<Word> for WordForm {
    fn from(word: Word) -> Self {
        if word.note.is_none() && word.definition.is_none() && word.tags.is_empty() {
            Self::Plain(word.word)
        } else {
            Self::Full {
                word: word.word,
                note: word.note,
                definition: word.definition,
                tags: word.tags,
            }
        }
    }
}

/// Why a file cannot be used as a pack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackError {
    /// It is something else than a pack.
    NotAPack,
    /// It was made for a newer Lexi.
    TooNew,
    /// It is a pack, but not a complete or correct one.
    Damaged(String),
}

impl fmt::Display for PackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAPack => f.write_str("This file is not a vocabulary pack."),
            Self::TooNew => {
                f.write_str("This vocabulary pack needs a newer version of Lexi. Update Lexi.")
            }
            Self::Damaged(why) => write!(f, "This vocabulary pack is damaged: {why}."),
        }
    }
}

impl std::error::Error for PackError {}

#[derive(Serialize)]
struct FileRef<'a> {
    lexipack: u32,
    #[serde(flatten)]
    pack: &'a Pack,
}

/// Only the version, as the rest may look different in a newer one.
#[derive(Deserialize)]
struct Head {
    lexipack: u32,
}

impl Pack {
    /// The text of the pack's file. The same pack always gives the same text.
    ///
    /// # Panics
    /// Never: a pack holds only text and lists.
    #[must_use]
    pub fn to_file(&self) -> String {
        let file = FileRef {
            lexipack: FORMAT,
            pack: self,
        };
        let mut text = serde_json::to_string(&file).expect("text and lists can be JSON");
        text.push('\n');
        text
    }

    /// Reads the text of a pack's file. Entries that this Lexi does not know are skipped.
    ///
    /// # Errors
    /// If the file is no pack, a damaged one, or made for a newer Lexi.
    pub fn from_file(text: &str) -> Result<Self, PackError> {
        let head: Head = serde_json::from_str(text).map_err(|_| PackError::NotAPack)?;
        if head.lexipack > FORMAT {
            return Err(PackError::TooNew);
        }
        let pack: Self =
            serde_json::from_str(text).map_err(|e| PackError::Damaged(e.to_string()))?;
        if !is_id(&pack.id) {
            return Err(PackError::Damaged("its id is not valid".into()));
        }
        if pack.name.trim().is_empty() {
            return Err(PackError::Damaged("it has no name".into()));
        }
        check_topics(&pack.topics)?;
        Ok(pack)
    }
}

/// Every topic can be found by its path, and there is something to show for all.
fn check_topics(topics: &[Topic]) -> Result<(), PackError> {
    let mut names = HashSet::new();
    for topic in topics {
        if topic.name.trim().is_empty() {
            return Err(PackError::Damaged("a topic has no name".into()));
        }
        if !names.insert(folded(&topic.name)) {
            let why = format!("two topics are called \"{}\"", topic.name);
            return Err(PackError::Damaged(why));
        }
        let mut groups = HashSet::new();
        for group in &topic.groups {
            let name = group.name.trim();
            if name.is_empty() || !groups.insert(name) {
                let why = format!(
                    "the groups in \"{}\" cannot be told apart by their names",
                    topic.name
                );
                return Err(PackError::Damaged(why));
            }
        }
        let mut words = topic
            .words
            .iter()
            .chain(topic.groups.iter().flat_map(|g| &g.words));
        if words.any(|w| w.word.trim().is_empty()) {
            let why = format!("a word in \"{}\" is empty", topic.name);
            return Err(PackError::Damaged(why));
        }
        check_topics(&topic.topics)?;
    }
    Ok(())
}

/// Whether `id` can be the id of a pack.
#[must_use]
pub fn is_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str) -> Word {
        Word {
            word: text.into(),
            ..Word::default()
        }
    }

    fn pack() -> Pack {
        Pack {
            id: "nature-words".into(),
            name: "Nature words".into(),
            topics: vec![Topic {
                name: "Rain".into(),
                words: vec![
                    word("no"),
                    Word {
                        note: Some("a smell".into()),
                        ..word("petrichor")
                    },
                ],
                groups: vec![Group {
                    name: "Light".into(),
                    words: vec![word("drizzle")],
                }],
                ..Topic::default()
            }],
            ..Pack::default()
        }
    }

    #[test]
    fn the_file_is_as_the_record_says() {
        assert_eq!(
            pack().to_file(),
            concat!(
                r#"{"lexipack":1,"id":"nature-words","name":"Nature words","topics":["#,
                r#"{"name":"Rain","words":["no",{"word":"petrichor","note":"a smell"}],"#,
                r#""groups":[{"name":"Light","words":["drizzle"]}]}]}"#,
                "\n"
            )
        );
        assert_eq!(Pack::from_file(&pack().to_file()), Ok(pack()));
    }

    #[test]
    fn unknown_entries_are_skipped() {
        let text = r#"{"lexipack":1,"id":"a","name":"A","colour":"red","topics":[
            {"name":"T","see":["U"],"words":[{"word":"w","sound":"x"}]}]}"#;
        let pack = Pack::from_file(text).unwrap();
        assert_eq!(pack.topics[0].words, [word("w")]);
    }

    #[test]
    fn other_files_are_refused() {
        for text in ["", "words: [a]", "[]", "{}", r#"{"id":"a","name":"A"}"#] {
            assert_eq!(Pack::from_file(text), Err(PackError::NotAPack), "{text}");
        }
        // A newer format may look different.
        let newer = r#"{"lexipack":2,"id":7}"#;
        assert_eq!(Pack::from_file(newer), Err(PackError::TooNew));
        for rest in [
            r#""name":"A""#,
            r#""id":"A b","name":"A""#,
            r#""id":"a","name":" ""#,
            r#""id":"a","name":"A","topics":[{"name":""}]"#,
            r#""id":"a","name":"A","topics":[{"name":"T"},{"name":"t"}]"#,
            r#""id":"a","name":"A","topics":[{"name":"T","words":[""]}]"#,
            r#""id":"a","name":"A","topics":[{"name":"T","words":[7]}]"#,
            r#""id":"a","name":"A","topics":[{"name":"T","groups":[{"name":" "}]}]"#,
            r#""id":"a","name":"A","topics":[{"name":"T","groups":[{"name":"G"},{"name":"G"}]}]"#,
        ] {
            let read = Pack::from_file(&format!("{{\"lexipack\":1,{rest}}}"));
            assert!(matches!(read, Err(PackError::Damaged(_))), "{rest}");
        }
    }
}
