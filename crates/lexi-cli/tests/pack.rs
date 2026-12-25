//! Tests of `lexi pack` as a person runs it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use lexi_vocab::Pack;
use lexi_vocab::source::{read_pack_file, read_topic_file};

/// A folder for one test, removed when it ends.
struct Temp(PathBuf);

impl Temp {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("lexi-cli-{}-{n}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    /// A copy of the sample pack.
    fn sample(&self) -> PathBuf {
        let to = self.0.join("sample");
        copy(&sample(), &to);
        to
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn sample() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/sample")
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let to = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &to);
        } else {
            fs::copy(entry.path(), to).unwrap();
        }
    }
}

struct Ran {
    code: i32,
    out: String,
    err: String,
}

fn lexi_in(folder: &Path, args: &[&str]) -> Ran {
    let ran = Command::new(env!("CARGO_BIN_EXE_lexi"))
        .args(args)
        .current_dir(folder)
        .output()
        .unwrap();
    Ran {
        code: ran.status.code().unwrap(),
        out: String::from_utf8(ran.stdout).unwrap(),
        err: String::from_utf8(ran.stderr).unwrap(),
    }
}

fn pack(command: &str, path: &Path) -> Ran {
    lexi_in(
        &std::env::temp_dir(),
        &["pack", command, path.to_str().unwrap()],
    )
}

/// All files below a folder with their content.
fn content(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(content(&path));
        } else {
            found.push((path.clone(), fs::read(path).unwrap()));
        }
    }
    found.sort();
    found
}

#[test]
fn the_sample_pack_has_no_mistakes() {
    let ran = pack("check", &sample());
    assert_eq!(
        ran.out,
        "No mistakes found. The pack has 6 topics and 21 words.\n"
    );
    assert_eq!((ran.code, ran.err.as_str()), (0, ""));
}

#[test]
fn building_makes_one_file_and_changes_no_other() {
    let temp = Temp::new();
    let folder = temp.sample();
    let before = content(&folder);
    let ran = pack("build", &folder);
    assert_eq!((ran.code, ran.err.as_str()), (0, ""));
    assert!(ran.out.starts_with("Built "), "{}", ran.out);
    let built = folder.join("sample.lexipack");
    let text = fs::read_to_string(&built).unwrap();
    let mut after = content(&folder);
    after.retain(|(path, _)| *path != built);
    assert_eq!(after, before);

    let read = Pack::from_file(&text).unwrap();
    let names: Vec<_> = read.topics.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Weather", "Landscape"]);
    // The built file is not taken for a topic, and building again gives the same.
    assert_eq!(pack("build", &folder).code, 0);
    assert_eq!(fs::read_to_string(&built).unwrap(), text);

    // Folder and built pack look the same.
    let shown = pack("show", &folder);
    assert_eq!(shown.out, pack("show", &built).out);
    assert!(
        shown.out.ends_with(
            "\nWeather           2 words\n  Rain & drizzle  10 words\n  Wind            3 words\nLandscape         -\n  Forest          -\n    Trees         6 words\n\n6 topics and 21 words\n"
        ),
        "{}",
        shown.out
    );
}

#[test]
fn a_pack_with_mistakes_is_not_built() {
    let temp = Temp::new();
    let folder = temp.sample();
    pack("build", &folder);
    let built = fs::read(folder.join("sample.lexipack")).unwrap();
    fs::write(
        folder.join("Weather/Wind.yaml"),
        "words:\n  - gust\n  - gust\n  - gale:\n    note: x\n",
    )
    .unwrap();
    for command in ["check", "build", "show"] {
        let ran = pack(command, &folder);
        assert_eq!(ran.code, 1, "{command}");
        for part in [
            "Weather/Wind.yaml, line 3: warning: \"gust\" is already in this group, on line 2.\n",
            "Weather/Wind.yaml, line 5: error: \"note\" belongs to \"gale\"",
            "\n1 error, 1 warning.\nThe pack cannot be built until the errors are fixed.\n",
        ] {
            assert!(ran.out.contains(part), "{command}: {}", ran.out);
        }
    }
    // The earlier one is still there.
    assert_eq!(fs::read(folder.join("sample.lexipack")).unwrap(), built);
}

#[test]
fn a_warning_does_not_stop_a_build() {
    let temp = Temp::new();
    let folder = temp.sample();
    fs::write(folder.join("Empty.yaml"), "").unwrap();
    let ran = pack("build", &folder);
    assert_eq!(ran.code, 0);
    assert!(ran.out.starts_with("Empty.yaml: warning: "), "{}", ran.out);
    assert!(ran.out.contains("\n1 warning.\nBuilt "), "{}", ran.out);
    let ran = pack("show", &folder);
    assert!(
        ran.out.ends_with("1 warning: see lexi pack check.\n"),
        "{}",
        ran.out
    );
}

#[test]
fn a_file_that_is_no_pack_is_not_replaced() {
    let temp = Temp::new();
    let folder = temp.sample();
    let target = folder.join("sample.lexipack");
    fs::write(&target, "my notes").unwrap();
    let ran = pack("build", &folder);
    assert_eq!(ran.code, 1);
    assert!(ran.err.contains("was not replaced"), "{}", ran.err);
    assert_eq!(fs::read_to_string(&target).unwrap(), "my notes");
}

#[test]
fn a_new_pack_can_be_built_at_once() {
    let temp = Temp::new();
    let folder = temp.0.join("Sea: no, \"really\"".replace([':', '"'], ""));
    let ran = pack("new", &folder);
    assert_eq!((ran.code, ran.err.as_str()), (0, ""));
    let ran = pack("check", &folder);
    assert_eq!(
        ran.out,
        "No mistakes found. The pack has 1 topic and 4 words.\n"
    );
    let ran = pack("build", &folder);
    assert_eq!(ran.code, 0, "{}", ran.err);
    let built = fs::read_to_string(folder.join("sea-no-really.lexipack")).unwrap();
    assert_eq!(Pack::from_file(&built).unwrap().name, "Sea no, really");

    // Never over anything.
    let before = content(&folder);
    let ran = pack("new", &folder);
    assert_eq!(ran.code, 1);
    assert!(ran.err.contains("is not empty"), "{}", ran.err);
    assert_eq!(content(&folder), before);

    // A name that YAML would read as something else, in an empty folder that is there.
    let folder = temp.0.join("no");
    fs::create_dir(&folder).unwrap();
    assert_eq!(lexi_in(&folder, &["pack", "new", "."]).code, 0);
    let ran = lexi_in(&folder, &["pack", "show", "."]);
    assert!(ran.out.starts_with("no (no)\n"), "{}", ran.out);
}

#[test]
fn a_new_pack_says_what_its_id_is() {
    let temp = Temp::new();
    let ran = pack("new", &temp.0.join("Nature words"));
    assert!(
        ran.out.contains("Its id is \"nature-words\"."),
        "{}",
        ran.out
    );
    for name in ["日本", "中文"] {
        assert_eq!(pack("new", &temp.0.join(name)).code, 0);
    }
    let about = |name: &str| fs::read_to_string(temp.0.join(name).join("pack.yaml")).unwrap();
    let id = |name: &str| read_pack_file("pack.yaml", &about(name)).0.unwrap().id;
    assert_ne!(id("日本"), id("中文"));
}

/// A built pack can come from anywhere.
#[test]
fn names_cannot_pass_for_lines_of_the_tool() {
    let temp = Temp::new();
    let file = temp.0.join("a.lexipack");
    let trick = r"A\n\nNo mistakes \u202e\u001b[2J";
    fs::write(
        &file,
        format!(
            r#"{{"lexipack":1,"id":"a","name":"{trick}","author":"{trick}","description":"{trick}","topics":[{{"name":"{trick}"}}]}}"#
        ),
    )
    .unwrap();
    let ran = pack("show", &file);
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(
        !ran.out.lines().any(|l| l.starts_with("No mistakes")),
        "{}",
        ran.out
    );
    assert!(!ran.out.contains(['\u{202e}', '\u{1b}']), "{}", ran.out);
}

#[test]
fn commands_that_cannot_be_done() {
    let temp = Temp::new();
    let file = temp.0.join("Rain.yaml");
    fs::write(&file, "words: [a]\n").unwrap();
    for (command, path, expected) in [
        ("check", file.clone(), "is a file; name the folder"),
        ("build", file.clone(), "is a file; name the folder"),
        ("show", file.clone(), "is not a built pack"),
        ("new", file, "is not a folder"),
        ("check", temp.0.join("nowhere"), "does not exist"),
        ("show", temp.0.join("nowhere"), "does not exist"),
        ("new", temp.0.join("no/where"), "cannot be made"),
    ] {
        let ran = pack(command, &path);
        assert_eq!(ran.code, 1, "{command}");
        assert!(ran.err.contains(expected), "{command}: {}", ran.err);
    }
    let ran = pack("check", &temp.0);
    assert_eq!(ran.code, 1);
    assert!(
        ran.out
            .starts_with("pack.yaml: error: This file is missing")
    );
}

#[test]
fn commands_that_are_not_right() {
    let here = std::env::temp_dir();
    for args in [
        &["pak"][..],
        &["pack", "chek", "x"],
        &["pack", "check"],
        &["pack", "check", "My", "pack"],
        &["pack", "check", "--all"],
    ] {
        let ran = lexi_in(&here, args);
        assert_eq!(ran.code, 2, "{args:?}");
        assert!(ran.err.contains("Usage: lexi"), "{args:?}");
    }
    for args in [
        &[][..],
        &["--help"],
        &["pack"],
        &["pack", "build", "--help"],
    ] {
        let ran = lexi_in(&here, args);
        assert_eq!((ran.code, ran.err.as_str()), (0, ""), "{args:?}");
        assert!(ran.out.contains("Usage: lexi"), "{args:?}");
    }
}

/// Every example in the guide can be used as it is.
#[test]
fn the_guide_has_no_mistakes() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/packs.md");
    let guide = fs::read_to_string(path).unwrap();
    let mut examples = 0;
    for block in guide.split("```yaml\n").skip(1) {
        let text = block.split("```").next().unwrap();
        let problems = if text.starts_with("format:") {
            read_pack_file("pack.yaml", text).1
        } else {
            read_topic_file("topic.yaml", text, true).1
        };
        assert_eq!(problems, [], "{text}");
        examples += 1;
    }
    assert!(examples > 5);
}
