//! Reading the files that an author writes: `pack.yaml` and the topics. The format is
//! stricter than YAML, which accepts many slips and changes their meaning (ADR-0015).

use std::collections::HashMap;

use crate::pack::{FORMAT, is_id};
use crate::yaml::{self, Kind, Node};
use crate::{Group, Problem, Severity, Word};

/// A name in `order`, with its line.
pub type Listed = (String, usize);

/// What `pack.yaml` says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PackFile {
    pub id: String,
    pub name: String,
    pub version: Option<String>,
    pub language: Option<String>,
    pub author: Option<String>,
    pub license: Option<String>,
    pub description: Option<String>,
    pub order: Vec<Listed>,
}

/// What the file of a topic says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TopicFile {
    pub title: Option<String>,
    pub description: Option<String>,
    pub words: Vec<Word>,
    pub groups: Vec<Group>,
    /// Only for the `topic.yaml` of a folder.
    pub order: Vec<Listed>,
}

/// Reads the text of `pack.yaml`. `file` is its name in the problems. There is no
/// [`PackFile`] if it is written for a newer Lexi: then its topics may have entries that
/// this one does not know, and should not be read.
#[must_use]
pub fn read_pack_file(file: &str, text: &str) -> (Option<PackFile>, Vec<Problem>) {
    const KNOWN: [&str; 9] = [
        "format",
        "id",
        "name",
        "version",
        "language",
        "author",
        "license",
        "description",
        "order",
    ];
    let mut reader = Reader::new(file, text);
    let mut pack = PackFile::default();
    let Some(entries) = reader.file(&KNOWN) else {
        return (Some(pack), reader.problems);
    };
    // Another format may have other entries, so this comes first.
    let mut format = None;
    for entry in entries.iter().filter(|e| e.name == "format") {
        let Kind::Text(text) = &entry.value.kind else {
            continue;
        };
        format = text.trim().parse::<u32>().ok().filter(|n| *n > 0);
        if format.is_some_and(|n| n > FORMAT) {
            let message = "This pack is written for a newer version of Lexi. Update Lexi.";
            reader.error(entry.line, message);
            return (None, reader.problems);
        }
        if format.is_none() && !entry.value.is_blank() {
            let message = format!("\"format\" is a number. Write: format: {FORMAT}");
            reader.error(entry.line, message);
            format = Some(FORMAT);
        }
    }
    let (mut id, mut name) = (None, None);
    for entry in entries {
        match entry.name.as_str() {
            "format" => {
                if !matches!(entry.value.kind, Kind::Text(_)) {
                    let message = format!("\"format\" is a number. Write: format: {FORMAT}");
                    reader.error(entry.line, message);
                    format = Some(FORMAT);
                }
            }
            "id" => {
                id = reader.required(&entry);
                if id.as_deref().is_some_and(|id| !id.is_empty() && !is_id(id)) {
                    let message = "The id can have small letters from a to z, digits and hyphens, as in \"nature-words\".";
                    reader.error(entry.line, message);
                }
            }
            "name" => name = reader.required(&entry),
            "version" => pack.version = reader.short(&entry),
            "language" => {
                pack.language = reader.short(&entry);
                if pack.language.as_deref().is_some_and(|l| !is_language(l)) {
                    let message = "Write the language as its code, such as \"en\" or \"en-GB\".";
                    reader.error(entry.line, message);
                }
            }
            "author" => pack.author = reader.short(&entry),
            "license" => pack.license = reader.short(&entry),
            "description" => pack.description = reader.prose(&entry),
            "order" => pack.order = reader.names(&entry),
            _ => reader.unknown(&entry, &KNOWN),
        }
    }
    for (missing, example) in [
        (format.is_none(), format!("format: {FORMAT}")),
        (id.is_none(), "id: nature-words".into()),
        (name.is_none(), "name: Nature words".into()),
    ] {
        if missing {
            let entry = example.split(':').next().unwrap_or_default();
            let message = format!("The pack has no \"{entry}\". Add a line such as: {example}");
            reader.add(None, Severity::Error, message);
        }
    }
    pack.id = id.unwrap_or_default();
    pack.name = name.unwrap_or_default();
    (Some(pack), reader.problems)
}

/// Reads the text of a topic. `folder` says that it is the `topic.yaml` of a folder.
#[must_use]
pub fn read_topic_file(file: &str, text: &str, folder: bool) -> (TopicFile, Vec<Problem>) {
    const KNOWN: [&str; 5] = ["title", "description", "words", "groups", "order"];
    let known = if folder { &KNOWN[..] } else { &KNOWN[..4] };
    let mut reader = Reader::new(file, text);
    let mut topic = TopicFile::default();
    for entry in reader.file(known).unwrap_or_default() {
        match entry.name.as_str() {
            "title" => topic.title = reader.short(&entry),
            "description" => topic.description = reader.prose(&entry),
            "words" => topic.words = reader.words(entry.value, entry.line),
            "groups" => topic.groups = reader.groups(entry),
            "order" if folder => topic.order = reader.names(&entry),
            "order" => {
                let message = "Only a folder has an order. Put it in the \"topic.yaml\" of the folder, or in \"pack.yaml\".";
                reader.error(entry.line, message);
            }
            _ => reader.unknown(&entry, known),
        }
    }
    (topic, reader.problems)
}

/// Whether this has the form of a language code: `en`, `en-GB`, `zh-Hant-TW`.
fn is_language(text: &str) -> bool {
    let mut parts = text.split('-');
    let first = parts.next().unwrap_or_default();
    matches!(first.len(), 2 | 3)
        && first.bytes().all(|b| b.is_ascii_alphabetic())
        && parts.all(|p| (1..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// The entries that a word can carry.
pub(crate) const EXTRAS: [&str; 3] = ["note", "definition", "tags"];

const ONE_HYPHEN: &str = "One hyphen in front is enough.";

struct Entry {
    name: String,
    line: usize,
    value: Node,
}

struct Reader<'a> {
    file: &'a str,
    /// With `\n` at the end of each line. YAML also ends a line at a lone `\r`.
    text: String,
    lines: usize,
    problems: Vec<Problem>,
}

impl<'a> Reader<'a> {
    fn new(file: &'a str, text: &'a str) -> Self {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        Self {
            file,
            lines: text.lines().count().max(1),
            text,
            problems: Vec::new(),
        }
    }

    fn add(&mut self, line: Option<usize>, severity: Severity, message: impl Into<String>) {
        self.problems.push(Problem {
            file: self.file.to_owned(),
            // What is not written at the end of the file counts as after the last line.
            line: line.map(|l| l.clamp(1, self.lines)),
            severity,
            message: message.into(),
        });
    }

    fn error(&mut self, line: usize, message: impl Into<String>) {
        self.add(Some(line), Severity::Error, message);
    }

    /// The entries of the file, or `None` if it cannot be read as entries.
    fn file(&mut self, known: &[&str]) -> Option<Vec<Entry>> {
        let node = match yaml::parse(&self.text) {
            Ok(None) => return Some(Vec::new()),
            Ok(Some(node)) => node,
            Err((line, message)) => {
                self.error(line, message);
                return None;
            }
        };
        let line = node.line;
        match node.kind {
            Kind::Entries(entries) => return Some(self.entries(entries)),
            Kind::List(_) if known.contains(&"words") => {
                self.error(line, "Write \"words:\" above the list.");
            }
            Kind::Text(text) if known.iter().any(|k| text.starts_with(&format!("{k}:"))) => {
                self.error(line, yaml::SPACE_AFTER_COLON);
            }
            _ => {
                let message = format!(
                    "The file has to consist of entries with a colon after the name. It can have: {}.",
                    known.join(", ")
                );
                self.error(line, message);
            }
        }
        None
    }

    /// Entries by name. Those without a name, or with one that was there before, are
    /// reported and left out.
    fn entries(&mut self, pairs: Vec<(Node, Node)>) -> Vec<Entry> {
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut entries = Vec::new();
        for (key, value) in pairs {
            let line = key.line;
            let Some(name) = self.line_text(&key, "The name in front of the colon") else {
                continue;
            };
            if let Some(before) = seen.get(&name) {
                let message = format!("\"{name}\" is already on line {before}. Join the two.");
                self.error(line, message);
                continue;
            }
            seen.insert(name.clone(), line);
            entries.push(Entry { name, line, value });
        }
        entries
    }

    fn unknown(&mut self, entry: &Entry, known: &[&str]) {
        let name = &entry.name;
        let mut message = format!(
            "Lexi does not know \"{name}\" here. It knows: {}.",
            known.join(", ")
        );
        if known.contains(&"groups") && matches!(entry.value.kind, Kind::List(_)) {
            message.push_str(&format!(
                " If \"{name}\" is a group of words, put it below \"groups:\" and indent it."
            ));
        }
        self.error(entry.line, message);
    }

    /// A text that has to be on one line. `what` begins the messages about it.
    fn line_text(&mut self, node: &Node, what: &str) -> Option<String> {
        let line = node.line;
        let Kind::Text(text) = &node.kind else {
            let message = match node.first {
                Some(first @ ('[' | '{' | '?')) => yaml::reserved(first),
                Some('-') => ONE_HYPHEN.into(),
                _ => format!(
                    "{what} cannot have a colon after it here. Take the colon out, or put quotation marks around the text if it belongs to it."
                ),
            };
            self.error(line, message);
            return None;
        };
        let text = text.trim();
        if node.last_line > line || text.contains('\n') {
            self.more_lines(node, what);
            return None;
        }
        if text.is_empty() {
            self.empty(node, what);
            return None;
        }
        if text.contains(char::is_control) {
            self.error(
                line,
                format!("{what} has a character that cannot be shown."),
            );
            return None;
        }
        Some(text.to_owned())
    }

    /// Reports a text that goes on in the next line, which is mostly a slip there.
    fn more_lines(&mut self, node: &Node, what: &str) {
        let next = (node.line + 1..=node.last_line)
            .find(|l| !yaml::line_of(&self.text, *l).is_empty())
            .unwrap_or(node.line);
        let start = yaml::line_of(&self.text, next);
        if start.starts_with("- ") {
            let message = "This line is indented further than the one above, so YAML joins the two. Line the hyphens up.";
            self.error(next, message);
        } else if yaml::hyphen_without_space(start) {
            self.error(next, yaml::SPACE_AFTER_HYPHEN);
        } else {
            let message = format!("{what} has to be on one line. Start the next word with \"- \".");
            self.error(next, message);
        }
    }

    fn empty(&mut self, node: &Node, what: &str) {
        // Nothing is written, so YAML may name a later line than that of the hyphen.
        let mut line = node.line;
        if node.is_blank() {
            line = (1..=node.line)
                .rev()
                .find(|l| yaml::line_of(&self.text, *l).starts_with(['-', ':']))
                .unwrap_or(line);
        }
        let written = yaml::line_of(&self.text, line);
        if node.is_blank() && written.contains('#') {
            let message = "What follows \"#\" is a comment, so nothing is left here. Put quotation marks around the text if the \"#\" belongs to it.";
            self.error(line, message);
        } else {
            self.error(line, format!("{what} is empty."));
        }
    }

    /// The value of an entry as text; `None` without one.
    fn text(&mut self, entry: &Entry) -> Option<String> {
        if entry.value.is_blank() {
            return None;
        }
        let Kind::Text(text) = &entry.value.kind else {
            let message = format!(
                "\"{}\" takes a text, not a list or entries. If the text starts with \"[\" or \"{{\", put quotation marks around it.",
                entry.name
            );
            self.error(entry.line, message);
            return None;
        };
        let text = text.trim();
        if text.contains(|c: char| c.is_control() && c != '\n' && c != '\t') {
            let message = format!("\"{}\" has a character that cannot be shown.", entry.name);
            self.error(entry.line, message);
            return None;
        }
        (!text.is_empty()).then(|| text.to_owned())
    }

    /// A text that may have several lines.
    fn prose(&mut self, entry: &Entry) -> Option<String> {
        self.text(entry)
    }

    /// A text that is shown on one line. It may be written over several.
    fn short(&mut self, entry: &Entry) -> Option<String> {
        let text = self.text(entry)?;
        Some(text.split_whitespace().collect::<Vec<_>>().join(" "))
    }

    /// The short text of an entry that has to be there; `None` if nothing is written. Any
    /// other value without a text is reported, and gives an empty one.
    fn required(&mut self, entry: &Entry) -> Option<String> {
        let before = self.problems.len();
        let text = self.short(entry);
        if text.is_none() && !entry.value.is_blank() {
            if self.problems.len() == before {
                self.error(entry.line, format!("\"{}\" is empty.", entry.name));
            }
            return Some(String::new());
        }
        text
    }

    /// The items of a list, without the empty value that stands for no list.
    fn list(&mut self, node: Node, line: usize, otherwise: &str) -> Vec<Node> {
        if node.is_blank() {
            return Vec::new();
        }
        match node.kind {
            Kind::List(items) => return items,
            Kind::Text(text) if yaml::hyphen_without_space(text.trim()) => {
                self.error(node.line, yaml::SPACE_AFTER_HYPHEN);
            }
            _ => self.error(line, otherwise),
        }
        Vec::new()
    }

    /// The names in `order`.
    fn names(&mut self, entry: &Entry) -> Vec<Listed> {
        let mut names = Vec::new();
        match &entry.value.kind {
            _ if entry.value.is_blank() => {}
            Kind::List(items) => {
                for item in items {
                    if let Some(name) = self.line_text(item, "A name") {
                        names.push((name, item.line));
                    }
                }
            }
            _ => {
                let message = "\"order\" is a list: write each name on a line of its own, starting with \"- \".";
                self.error(entry.line, message);
            }
        }
        names
    }

    fn groups(&mut self, entry: Entry) -> Vec<Group> {
        if entry.value.is_blank() {
            return Vec::new();
        }
        let Kind::Entries(groups) = entry.value.kind else {
            let message = "A group is a name with a colon after it, without a hyphen in front. Its words are below it, each starting with \"- \".";
            self.error(entry.line, message);
            return Vec::new();
        };
        let mut found = Vec::new();
        for group in self.entries(groups) {
            let words = self.words(group.value, group.line);
            // Without a word there is nothing to show.
            if !words.is_empty() {
                found.push(Group {
                    name: group.name,
                    words,
                });
            }
        }
        found
    }

    /// The words of a group, or those outside groups. `line` is that of its name.
    fn words(&mut self, node: Node, line: usize) -> Vec<Word> {
        let otherwise = "Write each word on a line of its own, starting with \"- \". Groups with a name go below \"groups:\".";
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut words = Vec::new();
        for item in self.list(node, line, otherwise) {
            let line = item.line;
            let Some(word) = self.word(item) else {
                continue;
            };
            if let Some(before) = seen.get(&word.word) {
                let message = format!(
                    "\"{}\" is already in this group, on line {before}.",
                    word.word
                );
                self.add(Some(line), Severity::Warning, message);
            } else {
                seen.insert(word.word.clone(), line);
            }
            words.push(word);
        }
        words
    }

    fn word(&mut self, node: Node) -> Option<Word> {
        const WHAT: &str = "The word";
        let line = node.line;
        let pairs = match node.kind {
            Kind::Text(_) => {
                let word = self.line_text(&node, WHAT)?;
                return Some(Word {
                    word,
                    ..Word::default()
                });
            }
            Kind::List(_) if node.first == Some('-') => {
                self.error(line, ONE_HYPHEN);
                return None;
            }
            Kind::Entries(pairs) if !matches!(node.first, Some('{' | '?')) => pairs,
            _ => {
                self.error(line, yaml::reserved(node.first.unwrap_or('[')));
                return None;
            }
        };
        let mut pairs = pairs.into_iter();
        let (key, value) = pairs.next()?;
        let word = self.line_text(&key, WHAT)?;
        if EXTRAS.contains(&word.as_str())
            && !value.is_blank()
            && !matches!(value.kind, Kind::Entries(_))
        {
            let message = format!(
                "\"{word}\" belongs to a word: put it below the word, without a hyphen, and indent it further than the word."
            );
            self.error(line, message);
            return None;
        }
        // What stands at the same depth as the word is not part of it.
        for (key, _) in pairs {
            let line = key.line;
            let Some(name) = self.line_text(&key, WHAT) else {
                continue;
            };
            let message = if EXTRAS.contains(&name.as_str()) {
                format!("\"{name}\" belongs to \"{word}\", so indent it further than the word.")
            } else {
                format!("Put \"- \" in front of \"{name}\" if it is a word.")
            };
            self.error(line, message);
        }
        let mut found = Word {
            word,
            ..Word::default()
        };
        self.extras(&mut found, value, line);
        Some(found)
    }

    /// Reads what is below a word.
    fn extras(&mut self, word: &mut Word, value: Node, line: usize) {
        if value.is_blank() {
            return;
        }
        let pairs = match value.kind {
            Kind::Entries(pairs) => pairs,
            Kind::Text(text) if EXTRAS.iter().any(|e| text.starts_with(&format!("{e}:"))) => {
                self.error(value.line, yaml::SPACE_AFTER_COLON);
                return;
            }
            Kind::Text(_) => {
                let message = format!(
                    "Only a word can be on this line. Put the text on the next line, indented, as \"note:\" or \"definition:\". If the colon belongs to the word, put quotation marks around \"{}\" and what follows.",
                    word.word
                );
                self.error(line, message);
                return;
            }
            Kind::List(_) => {
                let message = format!(
                    "Below \"{}\" there can be: {}, without a hyphen in front. If it is a group, put it below \"groups:\", without a hyphen too.",
                    word.word,
                    EXTRAS.join(", ")
                );
                self.error(line, message);
                return;
            }
        };
        for entry in self.entries(pairs) {
            match entry.name.as_str() {
                "note" => word.note = self.prose(&entry),
                "definition" => word.definition = self.prose(&entry),
                "tags" => {
                    let otherwise = "Tags are a list: put them in square brackets, as in: tags: [dialect, British]";
                    for item in self.list(entry.value, entry.line, otherwise) {
                        word.tags.extend(self.line_text(&item, "The tag"));
                    }
                }
                _ => self.unknown(&entry, &EXTRAS),
            }
        }
    }
}
