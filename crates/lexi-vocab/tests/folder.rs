//! Tests for reading the folder of a pack, on real folders.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use lexi_vocab::folder::read;
use lexi_vocab::{Group, Pack, Severity, Topic, Word};
use proptest::prelude::*;

/// A folder for one test, removed when it ends.
struct Temp(PathBuf);

impl Temp {
    fn empty() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("lexi-vocab-{}-{n}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    /// A pack with these files.
    fn pack(files: &[(&str, &str)]) -> Self {
        let temp = Self::empty();
        temp.put("pack.yaml", "format: 1\nid: a\nname: A\n");
        for (path, text) in files {
            temp.put(path, text);
        }
        temp
    }

    fn put(&self, path: &str, text: impl AsRef<[u8]>) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// The problems, as `file:line severity message`.
    fn problems(&self) -> Vec<String> {
        let (pack, problems) = read(&self.0);
        let broken = problems.iter().any(|p| p.severity == Severity::Error);
        assert_eq!(pack.is_none(), broken);
        let line = |l: Option<usize>| l.map_or(String::new(), |l| format!(":{l}"));
        problems
            .iter()
            .map(|p| format!("{}{} {:?}: {}", p.file, line(p.line), p.severity, p.message))
            .collect()
    }

    #[track_caller]
    fn good(&self) -> Pack {
        let (pack, problems) = read(&self.0);
        assert_eq!(problems, []);
        pack.unwrap()
    }

    #[track_caller]
    fn one_problem(&self, expected: &str) {
        let found = self.problems();
        assert!(
            found.len() == 1 && found[0].starts_with(expected),
            "expected {expected}\nfound {found:#?}"
        );
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The topics as an outline.
fn outline(topics: &[Topic]) -> String {
    let one = |t: &Topic| match t.topics.as_slice() {
        [] => t.name.clone(),
        below => format!("{} ({})", t.name, outline(below)),
    };
    topics.iter().map(one).collect::<Vec<_>>().join(", ")
}

const WORDS: &str = "words: [a]\n";

#[test]
fn folders_and_files_are_topics() {
    let temp = Temp::pack(&[
        ("Weather/topic.yaml", "words: [sky]\ntitle: The weather\n"),
        ("Weather/Rain.yaml", WORDS),
        ("Landscape/Forest/Trees.yaml", WORDS),
        ("Chapter 10.yaml", WORDS),
        ("Chapter 2.YAML", WORDS),
        // None of these is a topic.
        ("notes.md", "x"),
        (".git/config.yaml", "x: ["),
        (".hidden.yaml", "x: ["),
        ("images/rain.png", "x"),
        ("empty/empty/readme.txt", "x"),
    ]);
    let pack = temp.good();
    assert_eq!(
        outline(&pack.topics),
        "Chapter 2, Chapter 10, Landscape (Forest (Trees)), The weather (Rain)"
    );
    assert_eq!(pack.topics[3].words[0].word, "sky");
}

#[test]
fn an_order_goes_before_names() {
    let temp = Temp::pack(&[
        ("Weather/topic.yaml", "order: [wind, Rain]\n"),
        ("Weather/Rain.yaml", WORDS),
        ("Weather/Hail.yaml", WORDS),
        ("Weather/Fog.yaml", WORDS),
        ("Weather/Wind.yaml", "words: [a]\ntitle: A breeze\n"),
        ("Autumn.yaml", WORDS),
    ]);
    temp.put(
        "pack.yaml",
        "format: 1\nid: a\nname: A\norder:\n  - Weather\n",
    );
    let topics = outline(&temp.good().topics);
    assert_eq!(topics, "Weather (A breeze, Rain, Fog, Hail), Autumn");
}

#[test]
fn names_in_an_order_have_to_exist() {
    let temp = Temp::pack(&[
        ("W/topic.yaml", "order:\n  - Rain.yaml\n  - Snow\n"),
        ("W/Rain.yaml", WORDS),
    ]);
    let found = temp.problems();
    assert_eq!(
        found,
        [
            "W/topic.yaml:2 Warning: Write \"Rain\" here, without \".yaml\".",
            "W/topic.yaml:3 Warning: There is no topic \"Snow\" in this folder.",
        ]
    );
}

#[test]
fn topics_need_different_names() {
    let same = "Error: This topic has the same name as";
    Temp::pack(&[("Rain.yaml", WORDS), ("Rain/Light.yaml", WORDS)])
        .one_problem(&format!("Rain.yaml {same} \"Rain\""));
    Temp::pack(&[
        ("A.yaml", "words: [a]\ntitle: hail\n"),
        ("Hail.yaml", WORDS),
    ])
    .one_problem(&format!("Hail.yaml {same} \"A.yaml\""));
    // In different folders they may be the same.
    Temp::pack(&[("Rain/Rain.yaml", WORDS), ("Hail/Rain.yaml", WORDS)]).good();
}

#[test]
fn a_folder_without_a_pack_file() {
    let temp = Temp::empty();
    temp.put("Rain.yaml", "x: [");
    temp.one_problem("pack.yaml Error: This file is missing, so the folder is not");
    temp.put("pack.yaml.txt", "");
    temp.one_problem("pack.yaml Error: This file is missing. Rename \"pack.yaml.txt\"");
    let (pack, problems) = read(&temp.0.join("nowhere"));
    assert!(
        pack.is_none()
            && problems[0]
                .message
                .starts_with("This folder cannot be read")
    );
}

#[test]
fn files_that_are_not_right() {
    Temp::pack(&[("Hail.yaml", WORDS), ("Rain.yml", WORDS)])
        .one_problem("Rain.yml Warning: This file is left out.");
    Temp::pack(&[("Hail.yaml", WORDS), ("Rain.yaml.txt", WORDS)])
        .one_problem("Rain.yaml.txt Warning: This file is left out. If it is a topic, rename it to \"Rain.yaml\".");
    Temp::pack(&[("topic.yaml", WORDS), ("Rain.yaml", WORDS)])
        .one_problem("topic.yaml Error: The top of a pack has no words");
    Temp::pack(&[]).one_problem("pack.yaml Warning: The pack has no topics yet.");
    Temp::pack(&[("W/Rain.yaml", "")]).one_problem("W/Rain.yaml Warning: This topic has no words");
    Temp::pack(&[("W/topic.yaml", "")])
        .one_problem("W/topic.yaml Warning: This topic has no words and no topics");
    let temp = Temp::pack(&[]);
    temp.put("Rain.yaml", b"words: [gr\xfcn]\n");
    temp.one_problem("Rain.yaml Error: This file is not in UTF-8.");
}

#[test]
fn every_file_is_checked() {
    let temp = Temp::pack(&[
        ("A.yaml", "words:\n  - 'tis\n"),
        ("B/topic.yaml", "wrds: [a]\n"),
        ("B/C.yaml", "words:\n  - a\n  - a\n"),
    ]);
    temp.put("pack.yaml", "format: 1\nid: A\nname: A\n");
    let found = temp.problems();
    let starts: Vec<_> = found
        .iter()
        .map(|p| p.split(": ").next().unwrap())
        .collect();
    assert_eq!(
        starts,
        [
            "pack.yaml:2 Error",
            "A.yaml:2 Error",
            "B/topic.yaml:1 Error",
            "B/C.yaml:3 Warning"
        ]
    );
}

#[test]
fn topics_have_a_deepest_level() {
    let deep = |levels: usize| {
        let place = "d/".repeat(levels - 1) + "Rain.yaml";
        Temp::pack(&[(&place, WORDS)])
    };
    let pack = deep(32).good();
    // The deepest pack can also be read again.
    assert_eq!(Pack::from_file(&pack.to_file()), Ok(pack));
    for levels in [33, 34, 40] {
        let found = deep(levels).problems();
        assert!(
            found.len() == 1 && found[0].contains("at most 32 levels"),
            "{found:?}"
        );
    }
    // Without a topic at the end, the depth does not matter.
    let place = "d/".repeat(40) + "x.png";
    Temp::pack(&[("R.yaml", WORDS), (&place, "x")]).good();
}

#[test]
fn a_pack_for_a_newer_lexi_is_not_read_further() {
    let temp = Temp::pack(&[("Rain.yaml", "sounds: [a]\n")]);
    temp.put("pack.yaml", "format: 2\nid: a\nname: A\n");
    temp.one_problem("pack.yaml:1 Error: This pack is written for a newer version of Lexi.");
}

#[cfg(target_os = "linux")]
#[test]
fn a_topic_that_cannot_be_read_is_not_left_out() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let temp = Temp::pack(&[("Hail.yaml", WORDS)]);
    symlink("nowhere", temp.0.join("Rain.yaml")).unwrap();
    symlink("nowhere", temp.0.join("picture.png")).unwrap();
    temp.one_problem("Rain.yaml Error: This is a link to a file that is not there.");

    // This folder can be listed, but nothing in it can be opened.
    let temp = Temp::pack(&[("Hail.yaml", WORDS), ("W/Rain.yaml", WORDS)]);
    let folder = temp.0.join("W");
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o444)).unwrap();
    let is_root = fs::read(folder.join("Rain.yaml")).is_ok();
    let found = temp.problems();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(
        is_root || found.len() == 1 && found[0].starts_with("W/Rain.yaml Error: "),
        "{found:?}"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn names_that_are_not_unicode() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let put = |temp: &Temp, name: &[u8]| {
        fs::write(temp.0.join(OsStr::from_bytes(name)), WORDS).unwrap();
    };
    let temp = Temp::pack(&[("Rain.yaml", WORDS)]);
    put(&temp, b"gr\xfcn.png");
    put(&temp, b".gr\xfcn.yaml");
    let folder = temp.0.join(OsStr::from_bytes(b"gr\xfcn"));
    fs::create_dir(&folder).unwrap();
    temp.good();
    let message = "Error: This name is not valid Unicode text.";
    fs::write(folder.join("Hail.yaml"), WORDS).unwrap();
    temp.one_problem(&format!("gr\u{fffd}n {message}"));
    fs::remove_dir_all(&folder).unwrap();
    put(&temp, b"gr\xfcn.yaml");
    temp.one_problem(&format!("gr\u{fffd}n.yaml {message}"));
}

#[cfg(target_os = "linux")]
#[test]
fn files_that_differ_only_in_case() {
    let message = "Error: This name differs from";
    let temp = Temp::pack(&[
        ("W/Topic.yaml", "title: Old\nwords: [a]\n"),
        ("W/topic.yaml", WORDS),
    ]);
    temp.one_problem(&format!("W/Topic.yaml {message} \"topic.yaml\""));
    let temp = Temp::pack(&[("Pack.yaml", "x"), ("Rain.yaml", WORDS)]);
    temp.one_problem(&format!("Pack.yaml {message} \"pack.yaml\""));
}

#[cfg(unix)]
#[test]
fn links_to_folders_are_not_followed() {
    use std::os::unix::fs::symlink;
    let temp = Temp::pack(&[("W/Rain.yaml", WORDS)]);
    symlink(&temp.0, temp.0.join("W/again")).unwrap();
    symlink(temp.0.join("W/Rain.yaml"), temp.0.join("Linked.yaml")).unwrap();
    assert_eq!(outline(&temp.good().topics), "Linked, W (Rain)");
}

/// `text` as YAML that means the same.
fn quoted(text: &str) -> String {
    serde_json::to_string(text).unwrap()
}

fn write_words(out: &mut String, indent: &str, words: &[Word]) {
    for word in words {
        let extras = [("note", &word.note), ("definition", &word.definition)];
        out.push_str(&format!("{indent}- {}", quoted(&word.word)));
        if extras.iter().all(|e| e.1.is_none()) && word.tags.is_empty() {
            out.push('\n');
            continue;
        }
        out.push_str(":\n");
        for (name, value) in extras {
            if let Some(value) = value {
                out.push_str(&format!("{indent}    {name}: {}\n", quoted(value)));
            }
        }
        if !word.tags.is_empty() {
            let tags: Vec<_> = word.tags.iter().map(|t| quoted(t)).collect();
            out.push_str(&format!("{indent}    tags: [{}]\n", tags.join(", ")));
        }
    }
}

/// Writes the topics as an author would, with names that say nothing and an order.
fn write_topics(temp: &Temp, place: &str, topics: &[Topic]) -> String {
    for (n, topic) in topics.iter().enumerate() {
        let mut text = format!("title: {}\n", quoted(&topic.name));
        if let Some(description) = &topic.description {
            text.push_str(&format!("description: {}\n", quoted(description)));
        }
        text.push_str("words:\n");
        write_words(&mut text, "  ", &topic.words);
        text.push_str("groups:\n");
        for group in &topic.groups {
            text.push_str(&format!("  {}:\n", quoted(&group.name)));
            write_words(&mut text, "    ", &group.words);
        }
        if topic.topics.is_empty() {
            temp.put(&format!("{place}t{n}.yaml"), text);
        } else {
            let below = format!("{place}t{n}/");
            text.push_str(&write_topics(temp, &below, &topic.topics));
            temp.put(&format!("{below}topic.yaml"), text);
        }
    }
    let names: Vec<_> = (0..topics.len()).map(|n| format!("t{n}")).collect();
    format!("order: [{}]\n", names.join(", "))
}

/// A text on one line, without spaces around it.
fn line() -> impl Strategy<Value = String> {
    "[!-~äß’–日]([ -~äß’–日]{0,8}[!-~äß’–日])?".prop_map(|t| {
        // Several spaces in a title count as one.
        t.split_whitespace().collect::<Vec<_>>().join(" ")
    })
}

fn word() -> impl Strategy<Value = Word> {
    let extra = || prop::option::weighted(0.3, line());
    let tags = prop::collection::vec(line(), 0..3);
    (line(), extra(), extra(), tags).prop_map(|(word, note, definition, tags)| Word {
        word,
        note,
        definition,
        tags,
    })
}

fn topics() -> impl Strategy<Value = Vec<Topic>> {
    let words = || prop::collection::vec(word(), 0..4);
    let groups = prop::collection::btree_map(line(), prop::collection::vec(word(), 1..4), 0..3);
    let topic = (line(), prop::option::of(line()), words(), groups).prop_map(
        |(name, description, words, groups)| Topic {
            name,
            description,
            words,
            groups: groups
                .into_iter()
                .map(|(name, words)| Group { name, words })
                .collect(),
            topics: Vec::new(),
        },
    );
    let list = prop::collection::vec(topic, 0..4);
    list.prop_recursive(3, 12, 3, |below| {
        (below.clone(), below).prop_map(|(mut topics, below)| {
            if let Some(first) = topics.first_mut() {
                first.topics = below;
            }
            topics
        })
    })
    .prop_map(|mut topics| {
        number(&mut topics);
        topics
    })
}

/// Makes the names in each folder different.
fn number(topics: &mut [Topic]) {
    for (n, topic) in topics.iter_mut().enumerate() {
        topic.name.push_str(&format!(" {n}"));
        number(&mut topic.topics);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn a_pack_survives_writing_building_and_reading(name in line(), topics in topics()) {
        let temp = Temp::empty();
        let order = write_topics(&temp, "", &topics);
        temp.put("pack.yaml", format!("format: 1\nid: a-1\nname: {}\n{order}", quoted(&name)));
        let (pack, problems) = read(&temp.0);
        prop_assert!(!problems.iter().any(lexi_vocab::Problem::is_error), "{problems:?}");
        let pack = pack.unwrap();
        prop_assert_eq!(&pack.name, &name);
        prop_assert_eq!(&pack.topics, &topics);
        let text = pack.to_file();
        prop_assert_eq!(Pack::from_file(&text), Ok(pack));
        prop_assert_eq!(read(&temp.0).0.unwrap().to_file(), text);
    }
}

/// The size that M8_PLAN section 5 names. Run it in a release build:
/// `cargo test --release -p lexi-vocab -- --ignored`.
#[test]
#[ignore = "measures time"]
fn a_large_pack_is_quick() {
    let temp = Temp::pack(&[]);
    for n in 0..1000 {
        let words: String = (0..100).map(|w| format!("  - word {n} {w}\n")).collect();
        temp.put(
            &format!("f{}/t{n}.yaml", n % 20),
            format!("words:\n{words}"),
        );
    }
    let start = std::time::Instant::now();
    let text = temp.good().to_file();
    let built = start.elapsed();
    let start = std::time::Instant::now();
    Pack::from_file(&text).unwrap();
    let read = start.elapsed();
    println!("built in {built:?}, {} bytes, read in {read:?}", text.len());
    assert!(built.as_secs_f32() < 2.0, "{built:?}");
}
