//! Tests for the index (ADR-0018), on real folders.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime};

use lexi_core::keywords::{Keywords, Mention};
use lexi_project::details::EntryType;
use lexi_project::index::{Index, LinkPlace, Listed, Target, listed};
use lexi_project::mentions::Mentions;
use lexi_project::operations::{Done, OperationError};
use lexi_project::project::Project;
use proptest::prelude::*;

/// A folder for one test, removed when it ends.
struct Temp(PathBuf);

impl Temp {
    fn project() -> (Self, Project) {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("lexi-index-{}-{n}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        let (project, _) = Project::create(&path, "P", None).unwrap();
        (Self(path), project)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn put(project: &Project, path: &str, text: &str) {
    let path = project.root().join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn index(project: &Project) -> Index {
    let mut index = Index::new(project.root());
    index.update(listed(&project.tree()));
    index
}

/// An index of files that are not on disk.
fn index_of(paths: &[&str]) -> Index {
    let mut index = Index::new(&std::env::temp_dir().join("lexi-no-such-folder"));
    let files = paths.iter().map(|path| Listed {
        path: (*path).to_owned(),
        title: None,
        is_text: is_text(path),
    });
    index.update(files.collect());
    index
}

#[test]
fn says_what_links_to_a_file_and_finds_entries() {
    let (_temp, project) = Temp::project();
    let major = "Compendium/Characters/Major";
    let mara = format!("{major}/Mara Voss.md");
    let header = "---\nnames:\n  - name: Red Sparrow\n  - kind: full\nkeywords:\n  - the keeper\n---\n[[Mara Voss]]\n";
    put(&project, &mara, header);
    put(&project, &format!("{major}/Tamar.md"), "");
    put(&project, "Compendium/Settings/Old mara.md", "");
    put(
        &project,
        "Research/Mara notes.md",
        "[[Mara Voss]] [[mara voss]]",
    );
    let storm = "---\nlinks:\n  - to: '[[Mara Voss]]'\n  - to: '[[Mara Voss]]'\n    kind: about\n  - to: '[[Tamar]]'\n---\n[[Mara Voss]]\n";
    put(&project, "Research/Storm.md", storm);
    let index = index(&project);

    let from = index.linked_from(&mara);
    let from: Vec<_> = (from.iter())
        .map(|l| (l.file.shown_name(), l.kinds.clone(), l.in_text))
        .collect();
    let about = Some("about".to_owned());
    assert_eq!(
        from,
        [
            ("Mara notes", vec![], true),
            ("Storm", vec![None, about], true)
        ]
    );
    assert!(index.linked_from("Research/none.md").is_empty());

    let find = |query: &str, limit| -> Vec<String> {
        let found = index.find_entries(query, limit, |_| true).into_iter();
        let shown = found.map(|f| match f.by {
            Some(by) => format!("{} ({by})", f.file.shown_name()),
            None => f.file.shown_name().to_owned(),
        });
        shown.collect()
    };
    assert_eq!(find("MARA ", 9), ["Mara Voss", "Old mara"]);
    assert_eq!(find("mar", 9), ["Mara Voss", "Old mara", "Tamar"]);
    assert_eq!(find("mar", 1), ["Mara Voss"]);
    assert_eq!(find("keeper", 9), ["Mara Voss (the keeper)"]);
    assert_eq!(find("red", 9), ["Mara Voss (Red Sparrow)"]);
    assert!(find("  ", 9).is_empty() && find("notes", 9).is_empty());
    // The limit counts only those that are wanted.
    let places = index.find_entries("mar", 1, |t| t == EntryType::Place);
    assert_eq!(places[0].file.shown_name(), "Old mara");
}

#[test]
fn finds_files_for_a_link_in_the_text() {
    let (_temp, project) = Temp::project();
    for name in ["Ada", "Adam", "Adele", "Adrian", "Bad"] {
        put(
            &project,
            &format!("Compendium/Characters/Major/{name}.md"),
            "",
        );
    }
    let guest = "---\nkeywords: [the guest]\n---\n";
    put(&project, "Publications/Who’s Ada.md", guest);
    put(&project, "Research/Ad.md", "");
    put(&project, "Research/Ad.png", "");
    put(&project, "Archive/Ad old.md", "");
    let index = index(&project);
    let find = |query: &str, limit| -> Vec<String> {
        let found = index.find_files(query, limit).into_iter();
        found.map(|f| f.file.shown_name().to_owned()).collect()
    };
    let entries = ["Ada", "Adam", "Adele", "Adrian", "Bad"];
    assert_eq!(find("ad", 9), [&entries[..], &["Ad", "Who’s Ada"]].concat());
    // Entries leave some room for the others.
    assert_eq!(find("ad", 4), ["Ada", "Adam", "Ad", "Who’s Ada"]);
    assert_eq!(find("ad", 1), ["Ad"]);
    assert_eq!(find("who's", 9), ["Who’s Ada"]);
    assert_eq!(find("guest", 9), ["Who’s Ada"]);
    assert_eq!(find("", 99).len(), 7);
    assert!(find("old", 9).is_empty());
    // Just this name comes first, also where only some have room.
    assert_eq!(find("bad", 1), ["Bad"]);
    put(&project, "Compendium/Characters/Minor/Ad.md", "");
    let index = self::index(&project);
    let found = index.find_files("ad", 4).into_iter();
    let paths: Vec<_> = found.map(|f| f.file.path).collect();
    assert_eq!(paths[0], "Compendium/Characters/Minor/Ad.md");
}

fn is_text(path: &str) -> bool {
    let path = path.to_lowercase();
    path.ends_with(".md") || path.ends_with(".markdown")
}

fn file(path: &str) -> Target {
    Target::File(path.to_owned())
}

fn unclear(paths: &[&str]) -> Target {
    Target::Unclear(paths.iter().map(|&p| p.to_owned()).collect())
}

#[test]
fn a_link_finds_its_file() {
    let index = index_of(&[
        "Compendium/Settings/Harbour.md",
        "Compendium/Themes/Harbour.md",
        "Compendium/Characters/Mara Voss.md",
        "Research/map.png",
        "Research/map.png.md",
        "Research/Mr. Fox.md",
        "Research/a/Same.md",
        "Research/a/Same.markdown",
        "Top.md",
        "Research/Top.md",
        "Research/Case.md",
        "Research/x/case.md",
    ]);
    for (target, to) in [
        ("Mara Voss", file("Compendium/Characters/Mara Voss.md")),
        ("mara VOSS", file("Compendium/Characters/Mara Voss.md")),
        ("Mara Voss.md", file("Compendium/Characters/Mara Voss.md")),
        (
            " Mara Voss # Youth",
            file("Compendium/Characters/Mara Voss.md"),
        ),
        ("Mr. Fox", file("Research/Mr. Fox.md")),
        ("Settings/Harbour", file("Compendium/Settings/Harbour.md")),
        (
            "compendium/themes/harbour",
            file("Compendium/Themes/Harbour.md"),
        ),
        (
            "Harbour",
            unclear(&[
                "Compendium/Settings/Harbour.md",
                "Compendium/Themes/Harbour.md",
            ]),
        ),
        // Only at the start of a name.
        ("ttings/Harbour", Target::Nothing),
        ("arbour", Target::Nothing),
        // With the ending goes before without.
        ("map.png", file("Research/map.png")),
        ("map", Target::Nothing),
        ("map.png.md", file("Research/map.png.md")),
        (
            "Same",
            unclear(&["Research/a/Same.md", "Research/a/Same.markdown"]),
        ),
        ("Same.markdown", file("Research/a/Same.markdown")),
        // What is directly in the project's folder goes first.
        ("Top", file("Top.md")),
        // Capitals count only where nothing else tells two files apart.
        ("case", file("Research/x/case.md")),
        ("Case", file("Research/Case.md")),
        ("CASE", unclear(&["Research/Case.md", "Research/x/case.md"])),
        ("Research", Target::Nothing),
        ("../P/Top", Target::Nothing),
        ("/Top", Target::Nothing),
        ("Research/", Target::Nothing),
        ("", Target::Nothing),
        ("#Youth", Target::Here),
        // Over two lines.
        ("Mara\nVoss", file("Compendium/Characters/Mara Voss.md")),
        (
            "Mara  \r\n  Voss",
            file("Compendium/Characters/Mara Voss.md"),
        ),
    ] {
        assert_eq!(index.resolve(target), to, "{target:?}");
    }
    for (path, target) in [
        ("Compendium/Characters/Mara Voss.md", Some("Mara Voss")),
        (
            "Compendium/Settings/Harbour.md",
            Some("Compendium/Settings/Harbour"),
        ),
        ("Research/map.png", Some("map.png")),
        ("Research/map.png.md", Some("Research/map.png.md")),
        ("Research/a/Same.md", Some("Research/a/Same.md")),
        ("Top.md", Some("Top")),
        ("Research/Top.md", Some("Research/Top")),
        ("Research/x/case.md", Some("case")),
        ("No.md", None),
    ] {
        assert_eq!(index.target_for(path).as_deref(), target, "{path}");
    }
    let odd = index_of(&["a#b.md", "a[b].md", "c^d.md", "x]/ok.md"]);
    for path in ["a#b.md", "a[b].md", "c^d.md"] {
        assert_eq!(odd.target_for(path), None);
    }
    assert_eq!(odd.target_for("x]/ok.md").as_deref(), Some("ok"));
}

#[test]
fn knows_what_files_say_and_what_links_to_them() {
    let (_temp, project) = Temp::project();
    let mara = "Compendium/Characters/Major/Mara Voss.md";
    let guild = "Compendium/Organizations/Guild.md";
    let scene = "Publications/Book/The storm.md";
    put(
        &project,
        mara,
        "---\nkeywords: [the keeper]\nlinks:\n  - to: \"[[Guild]]\"\n    kind: member of\n---\n\nSee [[#Youth]].\n",
    );
    put(&project, guild, "A guild.\n");
    put(
        &project,
        scene,
        "---\ntitle: \"The storm?\"\nabstract: It rains.\n---\n\n[[Mara Voss|She]] ran.\n\n- ![[guild]] `[[Guild]]` [[Nobody]]\n",
    );
    put(&project, "Research/map.png", "[[Guild]]");
    fs::write(project.root().join("Research/old.md"), b"\xff [[Guild]]").unwrap();
    let mut index = index(&project);

    let of = |index: &Index, path: &str| index.contents(path).map(|c| c.header.metadata.clone());
    assert_eq!(of(&index, mara).unwrap().keywords, ["the keeper"]);
    assert_eq!(
        of(&index, scene).unwrap().summary.as_deref(),
        Some("It rains.")
    );
    assert!(index.contents("Research/map.png").is_none());
    assert!(index.contents("Research/old.md").is_none());
    let title = index.files().find(|f| f.path == scene).unwrap();
    assert_eq!(title.title.as_deref(), Some("The storm?"));

    let to = |index: &Index, path: &str| -> Vec<(String, LinkPlace)> {
        let found = index.links_to(path);
        found.map(|(p, place)| (p.to_owned(), place)).collect()
    };
    assert_eq!(to(&index, mara), [(scene.to_owned(), LinkPlace::Text(0))]);
    let guild_links = [
        (scene.to_owned(), LinkPlace::Text(1)),
        (mara.to_owned(), LinkPlace::Header(0)),
    ];
    assert_eq!(to(&index, guild), guild_links);
    let from: Vec<Target> = index
        .links_from(scene)
        .iter()
        .map(|l| l.to.clone())
        .collect();
    assert_eq!(from, [file(mara), file(guild), Target::Nothing]);
    assert_eq!(index.links_from(mara)[1].to, Target::Here);

    // Nothing has changed.
    assert!(!index.update(listed(&project.tree())));
    assert!(!index.look_again());
    // One of the same size.
    put(&project, guild, "A guile.\n");
    assert!(index.look_again());
    // A file that a link was waiting for.
    put(&project, "Research/Nobody.md", "");
    assert!(index.update(listed(&project.tree())));
    assert_eq!(to(&index, "Research/Nobody.md").len(), 1);
    fs::remove_file(project.root().join(scene)).unwrap();
    index.update(listed(&project.tree()));
    assert_eq!(to(&index, mara), []);
    assert_eq!(to(&index, guild).len(), 1);
    assert!(index.contents(scene).is_none());
}

#[test]
fn files_that_change_places_are_read_again() {
    let (_temp, project) = Temp::project();
    let (a, b, aside) = ("Research/a.md", "Research/Part/a.md", "Research/x");
    put(&project, a, "[[one]]\n");
    put(&project, b, "[[two]]\n");
    let at = |path: &str| project.root().join(path);
    for path in [a, b] {
        // The same time and size, as from an archive.
        let file = fs::File::options().write(true).open(at(path)).unwrap();
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
        file.set_modified(time).unwrap();
    }
    let mut index = index(&project);
    let target = |index: &Index, path| index.contents(path).unwrap().links[0].target.clone();
    assert_eq!(target(&index, a), "one");
    fs::rename(at(a), at(aside)).unwrap();
    fs::rename(at(b), at(a)).unwrap();
    fs::rename(at(aside), at(b)).unwrap();
    assert!(index.look_again());
    assert_eq!(target(&index, a), "two");
    assert_eq!(target(&index, b), "one");
}

#[test]
fn stops_when_told_to() {
    let (_temp, project) = Temp::project();
    for i in 0..20 {
        put(&project, &format!("Research/{i}.md"), "[[0]]");
    }
    let files = listed(&project.tree());
    let mut index = Index::new(project.root());
    let asked = AtomicU32::new(0);
    let goes_on = || asked.fetch_add(1, Ordering::Relaxed) < 10;
    assert_eq!(index.update_while(files.clone(), &goes_on), None);
    assert_eq!(index.files().count(), 0);
    assert_eq!(index.update_while(files, &|| true), Some(true));
    assert_eq!(index.links_to("Research/0.md").count(), 20);
}

/// The rules of ADR-0018 once more, slow and simple: all files, one rule after the other.
fn slowly(paths: &[&str], target: &str) -> Target {
    let name = target.split('#').next().unwrap().trim();
    if name.is_empty() {
        return if target.contains('#') {
            Target::Here
        } else {
            Target::Nothing
        };
    }
    let split = |text: &str| -> Vec<String> { text.split('/').map(str::to_owned).collect() };
    let lower = |text: &str| split(&text.to_lowercase());
    // The path with the ending, and for Markdown also without.
    let forms = |path: &str| -> Vec<String> {
        let mut forms = vec![path.to_owned()];
        if is_text(path) {
            forms.push(path[..path.rfind('.').unwrap()].to_owned());
        }
        forms
    };
    let rules: [&dyn Fn(&str) -> bool; 4] = [
        &|p| forms(p).iter().any(|f| lower(f).ends_with(&lower(name))),
        &|p| forms(p).iter().any(|f| lower(f) == lower(name)),
        &|p| lower(p).ends_with(&lower(name)),
        &|p| forms(p).iter().any(|f| split(f).ends_with(&split(name))),
    ];
    let mut left: Vec<&str> = paths.to_vec();
    for (i, rule) in rules.iter().enumerate() {
        let fitting: Vec<&str> = left.iter().copied().filter(|p| rule(p)).collect();
        if i == 0 || (left.len() > 1 && !fitting.is_empty()) {
            left = fitting;
        }
    }
    match &*left {
        [] => Target::Nothing,
        [only] => file(only),
        several => unclear(several),
    }
}

/// A path of few names, so that many are the same.
fn path() -> impl Strategy<Value = String> {
    let folder = prop::sample::select(vec!["", "a/", "A/", "b/", "a/b/", "b/a/"]);
    let name = prop::sample::select(vec!["a", "A", "b", "a.md", "é", "É", "x.png", "a b", "a#b"]);
    let ending = prop::sample::select(vec![".md", ".md", ".MD", ".markdown", ".png"]);
    (folder, name, ending).prop_map(|(f, n, e)| format!("{f}{n}{e}"))
}

#[derive(Clone, Debug)]
enum Change {
    Write(usize, String),
    Delete(usize),
    Rename(usize, String),
    Move(usize, usize),
    Archive(usize),
    Restore(usize),
}

const PLACES: [&str; 6] = [
    "Publications/Book/a.md",
    "Publications/Book/b.md",
    "Compendium/Themes/a.md",
    "Compendium/Themes/c.md",
    "Research/x.png",
    "Research/Part/a.md",
];

fn change() -> impl Strategy<Value = Change> {
    let link = prop::sample::select(vec![
        "[[a]]",
        "[[A|x]]",
        "![[x.png]]",
        "[[Themes/a]]",
        "[[Research/Part/a#b]]",
        "[[#b]]",
        "[[gone]]",
        "`[[a]]`",
        "\n\n",
    ]);
    let text = (any::<bool>(), prop::collection::vec(link, 0..5)).prop_map(|(header, links)| {
        let header = if header {
            "---\nlinks:\n  - to: '[[c]]'\nkeywords: [k]\n---\n\n"
        } else {
            ""
        };
        format!("{header}{}\n", links.join(" "))
    });
    let i = || 0..12_usize;
    prop_oneof![
        3 => (0..PLACES.len(), text).prop_map(|(i, t)| Change::Write(i, t)),
        1 => i().prop_map(Change::Delete),
        2 => (i(), prop::sample::select(vec!["a", "b", "c", "Who?"]))
            .prop_map(|(i, n)| Change::Rename(i, n.to_owned())),
        2 => (i(), i()).prop_map(|(i, to)| Change::Move(i, to)),
        1 => i().prop_map(Change::Archive),
        1 => i().prop_map(Change::Restore),
    ]
}

fn make(project: &Project, change: &Change) -> Result<Done, OperationError> {
    let files: Vec<String> = listed(&project.tree())
        .into_iter()
        .map(|f| f.path)
        .collect();
    let at = |i: &usize| files.get(i % files.len().max(1)).map(String::as_str);
    // Operations may be refused, as when a name is taken.
    let done = match change {
        Change::Write(i, text) => {
            put(project, PLACES[*i], text);
            // Long ago, each at another time, so that what has not changed is not read again.
            static WRITTEN: AtomicU32 = AtomicU32::new(0);
            let n = WRITTEN.fetch_add(1, Ordering::Relaxed);
            let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000 + u64::from(n));
            let file = fs::File::options()
                .write(true)
                .open(project.root().join(PLACES[*i]));
            file.unwrap().set_modified(time).unwrap();
            None
        }
        Change::Delete(i) => {
            let _ = at(i).map(|p| fs::remove_file(project.root().join(p)));
            None
        }
        Change::Rename(i, name) => at(i).map(|p| project.rename(p, name)),
        Change::Move(i, to) => {
            let folder = at(to).and_then(|p| p.rsplit_once('/')).map(|(f, _)| f);
            at(i)
                .zip(folder)
                .map(|(p, f)| project.move_items(&[p], f, None))
        }
        Change::Archive(i) => at(i).map(|p| project.archive(&[p])),
        Change::Restore(i) => at(i).map(|p| Ok(project.restore(&[p]))),
    };
    done.unwrap_or_else(|| Ok(Done::default()))
}

/// Each link leads where it does by what it says.
fn is_connected(index: &Index) -> bool {
    index.files().all(|file| {
        let links = index.links_from(&file.path);
        links.iter().all(|link| {
            let contents = index.contents(&file.path).unwrap();
            let target = match link.place {
                LinkPlace::Header(k) => contents.header.metadata.links[k].target(),
                LinkPlace::Text(k) => &contents.links[k].target,
            };
            link.to == index.resolve(target)
        })
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    #[test]
    fn finds_what_the_slow_way_finds(
        paths in prop::collection::btree_set(path(), 0..12),
        target in prop_oneof![path(), "(a/|b/|A/|/|\\.\\./)?(a|A|b|É|a\\.md|x\\.png|a b)(#x)?", ".{0,5}"],
    ) {
        let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
        let index = index_of(&paths);
        prop_assert_eq!(index.resolve(&target), slowly(&paths, &target));
        for path in &paths {
            // What Lexi writes leads there, and without need it is no path.
            match index.target_for(path) {
                Some(to) => {
                    prop_assert_eq!(slowly(&paths, &to), file(path));
                    let name = path.rsplit('/').next().unwrap();
                    let short = if is_text(path) { &name[..name.rfind('.').unwrap()] } else { name };
                    prop_assert_eq!(to == short, slowly(&paths, short) == file(path));
                }
                None => prop_assert!(path.contains('#'), "{}", path),
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// Kept up to date it is the same as one made afresh. It is told of some operations, and
    /// some updates are stopped first.
    #[test]
    fn follows_all_changes(
        changes in prop::collection::vec((change(), any::<bool>(), any::<bool>()), 1..12),
    ) {
        let (_temp, project) = Temp::project();
        let mut kept = index(&project);
        for (change, is_told, is_stopped) in &changes {
            if *is_told {
                let _ = project.following(&mut kept, &[], |p| make(p, change));
            } else {
                let _ = make(&project, change);
            }
            if *is_stopped {
                kept.update_while(listed(&project.tree()), &|| false);
                prop_assert!(is_connected(&kept));
            }
            kept.update(listed(&project.tree()));
            let fresh = index(&project);
            prop_assert!(kept.files().eq(fresh.files()));
            let paths: Vec<&str> = fresh.files().map(|f| &*f.path).collect();
            let mut backwards = BTreeSet::new();
            for path in &paths {
                prop_assert_eq!(kept.contents(path), fresh.contents(path));
                prop_assert_eq!(kept.links_from(path), fresh.links_from(path));
                prop_assert!(kept.links_to(path).eq(fresh.links_to(path)));
                backwards.extend(kept.links_to(path).map(|(from, at)| (from, at, *path)));
            }
            // Each link that leads to a file is known there, and no other.
            let mut forwards = BTreeSet::new();
            for from in &paths {
                for link in kept.links_from(from) {
                    if let Target::File(to) = &link.to {
                        let to = paths.iter().find(|p| *p == to).unwrap();
                        forwards.insert((*from, link.place, *to));
                    }
                }
            }
            prop_assert_eq!(backwards, forwards);
        }
    }
}

fn words(project: &Project, index: &Index) -> lexi_project::mentions::Words {
    index.words(|group| project.name_kinds(group))
}

#[test]
fn knows_the_words_of_the_entries() {
    let (_temp, project) = Temp::project();
    let major = "Compendium/Characters/Major";
    let names = "names:\n  - kind: full name\n  - name: Mara\n    kind: given name\n  - name: Anne\n    kind: middle name\n  - name: Red\n    kind: nickname\n    underline: false\n  - name: Captain\n    kind: formal rank\n  - name: Doctor\n    kind: honorific prefix\n    underline: false\n  - name: Ma\u{2019}am\n    kind: form of address\n  - name: Your Grace\n    kind: form of address\n    underline: true\n  - name: Jr.\n    kind: generational suffix\n  - name: Sparrow\n  - name: The Keeper\n    kind: secret name\n    until: Book 1\n";
    let header = format!("---\n{names}keywords: [the keeper]\n---\nMara\n");
    put(&project, &format!("{major}/Mara Voss.md"), &header);
    let theme = "---\nnames:\n  - name: Loss\n  - name: Grief\n    underline: true\nkeywords: [mourning]\n---\n";
    put(&project, "Compendium/Themes/Sorrow.md", theme);
    let captain = "---\nnames:\n  - name: Captain\n    kind: formal rank\n---\n";
    put(&project, &format!("{major}/Captain.md"), captain);
    let rue = "---\nnames:\n  - name: Rue\n    kind: given name\n    underline: false\n---\n";
    put(&project, &format!("{major}/Rue.md"), rue);
    put(
        &project,
        &format!("{major}/Tom.md"),
        "---\nnames:\n  - underline: false\n---\n",
    );
    put(
        &project,
        "Research/Notes.md",
        "---\nkeywords: [notes]\n---\n",
    );
    put(&project, "Archive/Old.md", "");
    let index = index(&project);
    let all = words(&project, &index);
    let names: Vec<_> = all.entries.iter().map(Listed::shown_name).collect();
    assert_eq!(names, ["Captain", "Mara Voss", "Rue", "Tom", "Sorrow"]);
    let shown = all
        .words
        .iter()
        .map(|w| format!("{} {:?} {}", w.entry, w.role, w.text));
    let shown: Vec<_> = shown.collect();
    let expected = [
        "0 Name Captain",
        "0 InFront Captain",
        "1 Name Mara Voss",
        "1 Name Mara",
        "1 Within Anne",
        "1 Within Red",
        "1 InFront Captain",
        "1 Name Your Grace",
        "1 Behind Jr.",
        "1 Name Sparrow",
        "1 Name The Keeper",
        "1 Name Mara \"Red\"",
        "1 Name Mara 'Red'",
        "1 Within A.",
        "1 Name the keeper",
        // The file has the same name, and does not underline it all the same.
        "2 Within Rue",
        "3 Within Tom",
        "4 Name Grief",
        "4 Name mourning",
    ];
    assert_eq!(shown, expected);
}

#[test]
fn knows_which_files_mention_an_entry() {
    let (_temp, project) = Temp::project();
    let mara = "Compendium/Characters/Major/Mara.md";
    let tom = "Compendium/Characters/Major/Tom.md";
    put(&project, mara, "Mara loves Tom.\n");
    put(&project, tom, "");
    put(
        &project,
        "Research/One.md",
        "- MARA in a list, and [[Tom]]\n",
    );
    put(&project, "Research/Two.md", "**Ma**ra and Tom\n");
    let mut mentions = Mentions::default();
    let look = |mentions: &mut Mentions| {
        let index = index(&project);
        mentions.set_words(words(&project, &index));
        let files = index.versions();
        assert!(mentions.read(project.root(), &files, &|| true));
        let of = |path| mentions.of_entry(path, &files).join(", ");
        let shown = |path| -> Vec<_> { mentions.in_file(path).map(|f| f.path.clone()).collect() };
        (of(mara), of(tom), shown("Research/Two.md"))
    };
    let (of_mara, of_tom, two) = look(&mut mentions);
    // A list is a block that Lexi does not look into.
    assert_eq!(of_mara, "Research/Two.md");
    assert_eq!(of_tom, format!("{mara}, Research/Two.md"));
    assert_eq!(two, [mara, tom]);
    assert!(mentions.of_entry("Research/Two.md", &[]).is_empty());

    put(&project, "Research/Two.md", "Nobody\n");
    put(&project, "Research/One.md", "Mara\n");
    fs::remove_file(project.root().join(tom)).unwrap();
    let (of_mara, of_tom, two) = look(&mut mentions);
    assert_eq!((&*of_mara, &*of_tom), ("Research/One.md", ""));
    assert!(two.is_empty());

    // An operation goes first.
    let mut other = Mentions::default();
    let index = index(&project);
    other.set_words(words(&project, &index));
    assert!(!other.read(project.root(), &index.versions(), &|| false));
}

#[test]
fn finds_the_names_that_follow_from_others() {
    let (_temp, project) = Temp::project();
    put(
        &project,
        "Compendium/Characters/Major/Tim Hale.md",
        "---\nnames:\n  - kind: primary name\n  - name: Timothy\n    kind: given name\n  - name: James\n    kind: middle name\n  - name: Hale\n    kind: family name\n  - name: Tim\n    kind: nickname\n---\n",
    );
    let index = index(&project);
    let keywords = Keywords::new(words(&project, &index).words);
    let found = |text: &str| -> Vec<String> {
        let all = keywords.find(text, None).into_iter();
        all.map(|m| text[m.start..m.end].to_owned()).collect()
    };
    for whole in [
        "Tim Hale",
        "Timothy James Hale",
        "Timothy J. Hale",
        "Timothy \u{201c}Tim\u{201d} Hale",
        "Timothy 'Tim' Hale",
    ] {
        assert_eq!(found(&format!("So {whole} left.")), [whole]);
    }
    assert!(found("James and J. left.").is_empty());
}

#[test]
fn someone_who_is_only_referenced_gives_way() {
    let (_temp, project) = Temp::project();
    let header = |given: &str, family: &str| {
        format!(
            "---\nnames:\n  - kind: full name\n  - name: {given}\n    kind: given name\n  - name: {family}\n    kind: family name\n---\n"
        )
    };
    let hale = "Compendium/Characters/Major/Robert Hale.md";
    let frost = "Compendium/Characters/Referenced/Robert Frost.md";
    put(&project, hale, &header("Robert", "Hale"));
    put(&project, frost, &header("Robert", "Frost"));
    let index = index(&project);
    let words = words(&project, &index);
    let keywords = Keywords::new(words.words);
    let found = |text: &str| -> Vec<Vec<&str>> {
        let paths = |m: Mention| {
            let entries = m.entries.into_iter();
            entries.map(|e| &*words.entries[e as usize].path).collect()
        };
        keywords.find(text, None).into_iter().map(paths).collect()
    };
    assert_eq!(found("Robert read Robert Frost."), [[hale], [frost]]);
    assert_eq!(found("Frost, said Robert Hale."), [[frost], [hale]]);
}

#[test]
fn knows_kinds_of_names_that_it_had_once() {
    let (_temp, project) = Temp::project();
    let mara = "Compendium/Characters/Major/Mara Voss.md";
    let names = "  - kind: full name\n  - name: A.\n    kind: middle initial\n  - name: Mara Anne Voss\n    kind: legal name\n";
    put(&project, mara, &format!("---\nnames:\n{names}---\n"));
    let index = index(&project);
    let found = |text: &str| {
        let keywords = Keywords::new(words(&project, &index).words);
        keywords.find(text, None).len()
    };
    assert_eq!(found("Plan A. was good."), 0);
    assert_eq!(found("Mara Anne Voss had one."), 1);
    let group = lexi_project::details::Group::Characters;
    let kind = || {
        let kinds = project.name_kinds(group).into_iter();
        let mut kinds = kinds.filter(|k| k.name == "legal name");
        let kind = kinds.next().unwrap();
        assert!(kinds.next().is_none());
        kind
    };
    assert!(kind().former && !kind().patterns.is_empty());
    // They are not offered because another character has one. The project can have its own.
    let used = vec!["legal name".to_owned(), "house name".to_owned()];
    assert_eq!(project.unlisted_name_kinds(used), ["house name"]);
    project
        .add_name_kind(group, "legal name", None, None)
        .unwrap();
    assert!(!kind().former && kind().patterns.is_empty());
}

#[test]
fn another_kind_of_name_is_a_change() {
    let (_temp, project) = Temp::project();
    let mut index = index(&project);
    index.set_name_kinds(project.own_name_kinds());
    index.take_changed();
    index.set_name_kinds(project.own_name_kinds());
    assert!(!index.take_changed());
    let group = lexi_project::details::Group::Characters;
    project
        .add_name_kind(group, "harbor title", Some("in front"), None)
        .unwrap();
    index.set_name_kinds(project.own_name_kinds());
    assert!(index.take_changed());
}

#[test]
fn another_program_moves_a_file_right_after_lexi_has() {
    let (_temp, project) = Temp::project();
    put(&project, "Research/X/A.md", "one\n");
    put(&project, "Research/Y/A.md", "two\n");
    put(&project, "Research/n.md", "[[A]]\n");
    let mut index = index(&project);
    let rename = |p: &Project| p.rename("Research/Y/A.md", "B");
    project.following(&mut index, &[], rename).unwrap();
    // The link leads to this one only since then.
    let at = |name: &str| project.root().join("Research/X").join(name);
    fs::rename(at("A.md"), at("C.md")).unwrap();
    index.update(listed(&project.tree()));
    let left = [("A".to_owned(), "Research/X/C.md".to_owned())];
    assert_eq!(index.left_behind(), left);
}
