//! `lexi pack`: starting, checking, showing and building vocabulary packs (ADR-0015,
//! M8_PLAN section 4). Only the built file is ever replaced; what the author wrote stays.

use std::ffi::OsString;
use std::fmt::Write;
use std::fs;
use std::path::Path;

use lexi_core::yaml::{self, Value};
use lexi_project::file::{self, Expect, FileError};
use lexi_project::names::disk_name;
use lexi_vocab::folder::{self, PACK_FILE};
use lexi_vocab::pack::ENDING;
use lexi_vocab::{Pack, PackError, Problem, Severity, Topic};

use crate::{Outcome, on_one_line};

const USAGE: &str = "\
Usage: lexi pack <command> <folder>

Commands:
  new <folder>    Make a folder with a pack to start from
  check <folder>  Look for mistakes
  show <folder>   Show the topics and count the words; also for a built pack
  build <folder>  Check the pack, and make the file for Lexi in its folder

The guide is in docs/packs.md.
";

pub fn run(args: &[OsString]) -> Outcome {
    let Some((command, rest)) = args.split_first() else {
        return Outcome::said(USAGE);
    };
    let command = match command.to_str() {
        Some("--help" | "-h" | "help") => return Outcome::said(USAGE),
        Some("new") => new,
        Some("check") => check,
        Some("show") => show,
        Some("build") => build,
        _ => {
            let why = format!("there is no command \"pack {}\"", command.to_string_lossy());
            return Outcome::misused(&why, USAGE);
        }
    };
    if rest.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome::said(USAGE);
    }
    match rest {
        [option] if option.to_string_lossy().starts_with('-') => {
            let why = format!("there is no option \"{}\"", option.to_string_lossy());
            Outcome::misused(&why, USAGE)
        }
        [path] => command(Path::new(path)),
        [] => Outcome::misused("name the folder of the pack", USAGE),
        _ => Outcome::misused(
            "name one folder; put quotation marks around a name with spaces",
            USAGE,
        ),
    }
}

// new

const NEW_PACK: &str = "\
# About the pack. What is behind a \"#\" is only for you.
format: 1
# Lexi knows the pack by its id. Keep it, also when you change the name.
id: my-pack
name: My pack

# You can also add these: take out the \"# \" in front.
# version: 1
# language: en
# author: Your name
# license: CC-BY-4.0
# description: What the pack is about.
";

const NEW_TOPIC: &str = "\
# A topic. Its name is the name of this file, so rename it as you like.
words:
  - drizzle
  - petrichor:
      note: the smell of rain on dry earth
groups:
  Verbs:
    - patter
    - lash down
";

fn new(path: &Path) -> Outcome {
    match make(path) {
        Ok(id) => Outcome::said(format!(
            "Made a new pack in {0}\n\nIts id is \"{id}\". A pack with the same id replaces it in Lexi. If you want\nanother one, change it in {PACK_FILE} now, and then keep it.\n\nWrite your topics there, then look for mistakes with:\n  lexi pack check \"{0}\"\n",
            on_one_line(&path.display().to_string())
        )),
        Err(why) => Outcome::failed(&why),
    }
}

/// Makes the files of a new pack and returns its id.
fn make(path: &Path) -> Result<String, String> {
    let shown = path.display();
    match fs::read_dir(path).map(Iterator::count) {
        Ok(0) => {}
        Ok(_) => return Err(format!("{shown} is not empty; name a new folder")),
        Err(_) if path.exists() => return Err(format!("{shown} is not a folder")),
        Err(_) => fs::create_dir(path).map_err(|e| format!("{shown} cannot be made: {e}"))?,
    }
    // The folder may be named as `.`.
    let full = fs::canonicalize(path).map_err(|e| format!("{shown} cannot be read: {e}"))?;
    let name = full.file_name().map(|n| n.to_string_lossy());
    let name = name.as_deref().unwrap_or("My pack");
    let mut text = NEW_PACK.to_owned();
    let id = id_from(name);
    for (entry, value) in [("name", name), ("id", &id)] {
        text = yaml::set(&text, entry, Some(&Value::Text(value.into())))
            .map_err(|_| format!("\"{name}\" cannot be the name of a pack"))?;
    }
    for (name, text) in [("Example.yaml", NEW_TOPIC), (PACK_FILE, &text)] {
        let file = path.join(name);
        file::write(&file, text, &Expect::New)
            .map_err(|e| format!("{} cannot be written: {e}", file.display()))?;
    }
    Ok(id)
}

/// The nearest id to a name: "Nature words" gives `nature-words`. If letters are lost, as
/// in "Café" or "日本", a number made from the name keeps the id apart from others.
fn id_from(name: &str) -> String {
    let mut parts: Vec<String> = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    let lost = name.chars().any(|c| c.is_alphanumeric() && !c.is_ascii());
    if parts.is_empty() {
        parts.push("pack".into());
    }
    if lost || parts == ["pack"] {
        // FNV-1a, which gives the same number everywhere and always.
        let hash = name.bytes().fold(0x811c_9dc5_u32, |hash, b| {
            (hash ^ u32::from(b)).wrapping_mul(0x0100_0193)
        });
        parts.push(format!("{hash:08x}"));
    }
    parts.join("-")
}

// check, show and build

/// Reads the pack in a folder, or says why there is none to read.
fn read(path: &Path) -> Result<(Option<Pack>, Vec<Problem>), Outcome> {
    if path.is_dir() {
        return Ok(folder::read(path));
    }
    let what = if path.exists() {
        "is a file; name the folder of the pack"
    } else {
        "does not exist"
    };
    Err(Outcome::failed(&format!("{} {what}", path.display())))
}

fn check(path: &Path) -> Outcome {
    let (pack, problems) = match read(path) {
        Ok(read) => read,
        Err(outcome) => return outcome,
    };
    let mut out = list(&problems);
    match &pack {
        Some(pack) => {
            if problems.is_empty() {
                out.push_str("No mistakes found. ");
            }
            let _ = writeln!(out, "The pack has {}.", size(pack));
        }
        None => out.push_str("The pack cannot be built until the errors are fixed.\n"),
    }
    Outcome {
        out,
        code: u8::from(pack.is_none()),
        ..Outcome::default()
    }
}

fn show(path: &Path) -> Outcome {
    let (pack, problems) = if path.is_file() {
        match open(path) {
            Ok(pack) => (Some(pack), Vec::new()),
            Err(why) => return Outcome::failed(&why),
        }
    } else {
        match read(path) {
            Ok(read) => read,
            Err(outcome) => return outcome,
        }
    };
    let Some(pack) = pack else {
        let mut outcome = check(path);
        outcome
            .out
            .insert_str(0, "There are mistakes in the pack:\n\n");
        return outcome;
    };
    let mut out = format!("{} ({})\n", on_one_line(&pack.name), pack.id);
    for (what, value) in [
        ("Version", &pack.version),
        ("Language", &pack.language),
        ("Author", &pack.author),
        ("License", &pack.license),
    ] {
        if let Some(value) = value {
            let _ = writeln!(out, "{what}: {}", on_one_line(value));
        }
    }
    if let Some(description) = &pack.description {
        // It may have several lines, which could be taken for others here.
        let description: Vec<_> = description.split_whitespace().collect();
        let _ = writeln!(out, "{}", on_one_line(&description.join(" ")));
    }
    out.push('\n');
    let mut lines = Vec::new();
    tree(&pack.topics, 0, &mut lines);
    let width = lines.iter().map(|(name, _)| name.chars().count()).max();
    for (name, words) in lines {
        let space = " ".repeat(width.unwrap_or(0) - name.chars().count());
        let _ = writeln!(out, "{name}{space}  {words}");
    }
    let _ = writeln!(out, "\n{}", size(&pack));
    if !problems.is_empty() {
        let _ = writeln!(out, "{}: see lexi pack check.", count(&problems));
    }
    Outcome::said(out)
}

fn build(path: &Path) -> Outcome {
    let (pack, problems) = match read(path) {
        Ok(read) => read,
        Err(outcome) => return outcome,
    };
    let Some(pack) = pack else {
        return check(path);
    };
    let target = path.join(format!("{}.{ENDING}", disk_name(&pack.id)));
    let shown = on_one_line(&target.display().to_string());
    let expect = match may_replace(&target) {
        Ok(expect) => expect,
        Err(why) => return Outcome::failed(&why),
    };
    if let Err(e) = file::write(&target, &pack.to_file(), &expect) {
        return Outcome::failed(&format!("{shown} cannot be written: {e}"));
    }
    let mut out = list(&problems);
    let _ = writeln!(out, "Built {shown}\nThe pack has {}.", size(&pack));
    Outcome::said(out)
}

/// What the built pack takes the place of: an earlier one or nothing. The file is written
/// only if that is still so then.
fn may_replace(target: &Path) -> Result<Expect, String> {
    match file::read(target) {
        Ok((text, version)) if Pack::from_file(&text) != Err(PackError::NotAPack) => {
            Ok(Expect::Same(version))
        }
        Err(FileError::Missing) => Ok(Expect::New),
        Ok(_) | Err(FileError::NotText) => Err(format!(
            "{} is not a vocabulary pack, so it was not replaced; move it away",
            target.display()
        )),
        Err(e) => Err(format!("{} cannot be read: {e}", target.display())),
    }
}

/// Opens a built pack.
fn open(path: &Path) -> Result<Pack, String> {
    let shown = path.display();
    match file::read(path) {
        Ok((text, _)) => Pack::from_file(&text).map_err(|e| match e {
            PackError::NotAPack => {
                format!("{shown} is not a built pack; name one, or the folder of a pack")
            }
            e => format!("{shown}: {e}"),
        }),
        Err(FileError::NotText) => Err(format!("{shown} is not a built pack")),
        Err(e) => Err(format!("{shown} cannot be read: {e}")),
    }
}

/// The problems, one on a line, and how many there are.
fn list(problems: &[Problem]) -> String {
    let mut out = String::new();
    for problem in problems {
        let line = problem
            .line
            .map_or(String::new(), |l| format!(", line {l}"));
        let kind = match problem.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        let _ = writeln!(
            out,
            "{}{line}: {kind}: {}",
            on_one_line(&problem.file),
            on_one_line(&problem.message)
        );
    }
    if !problems.is_empty() {
        let _ = writeln!(out, "\n{}.", count(problems));
    }
    out
}

fn count(problems: &[Problem]) -> String {
    let errors = problems.iter().filter(|p| p.is_error()).count();
    let warnings = problems.len() - errors;
    match (errors, warnings) {
        (_, 0) => number(errors, "error"),
        (0, _) => number(warnings, "warning"),
        _ => format!(
            "{}, {}",
            number(errors, "error"),
            number(warnings, "warning")
        ),
    }
}

fn number(n: usize, what: &str) -> String {
    let ending = if n == 1 { "" } else { "s" };
    format!("{n} {what}{ending}")
}

fn words_in(topic: &Topic) -> usize {
    topic.words.len() + topic.groups.iter().map(|g| g.words.len()).sum::<usize>()
}

/// Topics and words of the whole pack.
fn size(pack: &Pack) -> String {
    fn add(topics: &[Topic], total: &mut (usize, usize)) {
        for topic in topics {
            total.0 += 1;
            total.1 += words_in(topic);
            add(&topic.topics, total);
        }
    }
    let mut total = (0, 0);
    add(&pack.topics, &mut total);
    format!(
        "{} and {}",
        number(total.0, "topic"),
        number(total.1, "word")
    )
}

/// A line for each topic: its name, indented below the one it is in, and its own words.
fn tree(topics: &[Topic], depth: usize, lines: &mut Vec<(String, String)>) {
    for topic in topics {
        let words = match words_in(topic) {
            0 => "-".into(),
            n => number(n, "word"),
        };
        lines.push((
            format!("{}{}", "  ".repeat(depth), on_one_line(&topic.name)),
            words,
        ));
        tree(&topic.topics, depth + 1, lines);
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{Expect, file, id_from, may_replace};
    use lexi_vocab::pack::is_id;

    #[test]
    fn ids_come_from_names() {
        for (name, id) in [
            ("Nature words", "nature-words"),
            ("  Sea & Sky (2) ", "sea-sky-2"),
        ] {
            assert_eq!(id_from(name), id);
        }
        // Names that lose letters still get different ids, and always the same ones.
        let names = [
            "日本", "中文", "日本 1", "中文 1", "Café", "Caf", "Cafè", "", "!",
        ];
        let ids: Vec<String> = names.iter().map(|n| id_from(n)).collect();
        assert!(ids.iter().all(|id| is_id(id)), "{ids:?}");
        for (i, id) in ids.iter().enumerate() {
            assert!(!ids[..i].contains(id), "{ids:?}");
        }
        assert_eq!(id_from("日本"), ids[0]);
    }

    #[test]
    fn a_file_that_comes_while_building_is_not_replaced() {
        let folder = std::env::temp_dir().join(format!("lexi-replace-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let target = folder.join("a.lexipack");
        let new = may_replace(&target).unwrap();
        assert!(matches!(new, Expect::New));
        let pack = "{\"lexipack\":1,\"id\":\"a\",\"name\":\"A\"}";
        fs::write(&target, pack).unwrap();
        assert!(file::write(&target, "x", &new).is_err());
        let same = may_replace(&target).unwrap();
        fs::write(&target, "my notes").unwrap();
        assert!(file::write(&target, "x", &same).is_err());
        assert_eq!(fs::read_to_string(&target).unwrap(), "my notes");
        assert!(may_replace(&target).is_err());
        fs::remove_dir_all(&folder).unwrap();
    }
}
