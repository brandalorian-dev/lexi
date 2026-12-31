//! Makes the large sample project for the budgets of M3 and M4 (M3_PLAN 5.3, M4_PLAN 5.2):
//! five novels, about 2,000 files and a million words of made-up text, with 600 entries in the
//! Compendium that have keywords and relationships, and links to them. The same call always
//! makes the same project.
//!
//! `cargo run --release -p lexi-project --example sample_project -- FOLDER` makes the
//! project "Large sample" in FOLDER, or uses the one that is there, and prints how long
//! reading its tree, making the index and finding all mentions of entries take.

use std::collections::HashSet;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::time::Instant;

use lexi_core::markdown::{metadata_of, with_metadata};
use lexi_core::metadata::{Link, Metadata};
use lexi_project::index::{Index, Listed, Target, listed};
use lexi_project::mentions::Mentions;
use lexi_project::names::disk_name;
use lexi_project::project::{Content, Folder, Project, ProjectError};

const NAME: &str = "Large sample";
const NOVELS: u32 = 5;
const PARTS: u32 = 5;
const SCENES: u32 = 40;
const SCENE_WORDS: u32 = 950;
/// The first scene of each novel is a long chapter, for the budget of opening one.
const CHAPTER_WORDS: u32 = 5_000;

const WORDS: &str = "the a of and to in was she he it that her his with on at for as had but not \
    they from said one all were would there when could into no out up so what then like more \
    over before only down little about time after night sea light stone harbour wind lantern \
    window door morning road letter keeper storm ship bell headland island cliff shadow voice \
    silence remembered waited walked turned looked listened carried opened closed whispered \
    answered café naïve fiancée";

struct Prose {
    seed: u64,
    words: Vec<&'static str>,
    written: u32,
}

impl Prose {
    fn next(&mut self, n: usize) -> usize {
        // A small linear congruential generator; fine for filler text.
        self.seed = (self.seed * 1_103_515_245 + 12_345) % (1 << 31);
        usize::try_from(self.seed).unwrap_or(0) % n
    }

    fn word(&mut self) -> &'static str {
        let i = self.next(self.words.len());
        self.words[i]
    }

    /// `count` words in paragraphs of about 80.
    fn text(&mut self, count: u32) -> String {
        self.written += count;
        let mut out = String::new();
        let mut starts = true;
        for i in 1..=count {
            let word = self.word();
            let mut letters = word.chars();
            match letters.next() {
                Some(first) if starts => {
                    out.extend(first.to_uppercase());
                    out.push_str(letters.as_str());
                }
                _ => out.push_str(word),
            }
            starts = i % 11 == 0 || i % 80 == 0 || i == count;
            if starts {
                out.push('.');
            }
            out.push_str(if i % 80 == 0 || i == count {
                "\n\n"
            } else {
                " "
            });
        }
        out.truncate(out.trim_end().len());
        out.push('\n');
        out
    }

    fn name(&mut self, i: u32) -> String {
        let (a, b) = (self.word(), self.word());
        // Some names cannot be on disk as they are.
        let end = if i.is_multiple_of(7) { "?" } else { "" };
        format!("{i} The {a} {b}{end}")
    }
}

fn put(folder: &Path, name: &str, text: &str) -> Result<String, Box<dyn Error>> {
    let disk = disk_name(name);
    let header = if disk == name {
        String::new()
    } else {
        format!("---\ntitle: \"{name}\"\n---\n\n")
    };
    let file = format!("{disk}.md");
    fs::write(folder.join(&file), header + text)?;
    Ok(file)
}

fn fill(project: &Project) -> Result<(), Box<dyn Error>> {
    let mut prose = Prose {
        seed: 12_345,
        words: WORDS.split_whitespace().collect(),
        written: 0,
    };
    for novel in 1..=NOVELS {
        for part in 1..=PARTS {
            let place = format!("Publications/Novel {novel}/Part {part}");
            let folder = project.root().join(place);
            fs::create_dir_all(&folder)?;
            let mut order = String::from("order:\n");
            // Not in the order of the names.
            for scene in (1..=SCENES).rev() {
                let long = scene == SCENES && part == 1;
                let words = if long { CHAPTER_WORDS } else { SCENE_WORDS };
                let name = prose.name(scene);
                let text = prose.text(words);
                order.push_str(&format!("  - \"{}\"\n", put(&folder, &name, &text)?));
            }
            fs::write(folder.join("folder.yaml"), order)?;
        }
    }
    for (place, count) in [
        ("Compendium/Settings", 200),
        ("Compendium/Characters/Major", 40),
        ("Compendium/Characters/Minor", 260),
        ("Compendium/Organizations", 60),
        ("Compendium/Systems", 20),
        ("Compendium/Themes", 20),
        ("Research", 400),
    ] {
        let folder = project.root().join(place);
        for i in 1..=count {
            let name = prose.name(i);
            let text = prose.text(60);
            put(&folder, &name, &text)?;
        }
    }
    println!("made {NAME}: {} words", prose.written);
    Ok(())
}

fn with_header(text: &str, metadata: &Metadata) -> Result<String, Box<dyn Error>> {
    with_metadata(text, metadata).map_err(|e| format!("the header cannot be written: {e:?}").into())
}

/// Gives the entries keywords and relationships, and links them in the scenes: in the header
/// and in every 200th word or so. The first main character is in one scene of each five.
fn link(project: &Project) -> Result<(), Box<dyn Error>> {
    const KINDS: [&str; 4] = ["member of", "friend of", "located in", "part of"];
    let mut prose = Prose {
        seed: 54_321,
        words: WORDS.split_whitespace().collect(),
        written: 0,
    };
    let files: Vec<Listed> = listed(&project.tree());
    let of = |folder| files.iter().filter(move |f| f.path.starts_with(folder));
    let mut index = Index::new(project.root());
    index.update(files.clone());
    let targets: Vec<String> = of("Compendium/")
        .filter_map(|f| index.target_for(&f.path))
        .collect();
    let main = of("Compendium/Characters/Major/")
        .next()
        .ok_or("no entries")?;
    let main = index.target_for(&main.path).ok_or("no name")?;

    for entry in of("Compendium/") {
        let path = project.root().join(&entry.path);
        let text = fs::read_to_string(&path)?;
        let mut metadata = metadata_of(&text).metadata;
        // Two words are in the text by chance about 200 times, three about 3 times.
        let words = if prose.next(10) == 0 { 2 } else { 3 };
        let words: Vec<_> = (0..words).map(|_| prose.word()).collect();
        metadata.keywords.push(words.join(" "));
        for _ in 0..2 {
            let (to, kind) = (prose.next(targets.len()), prose.next(KINDS.len()));
            metadata
                .links
                .push(Link::new(&targets[to], Some(KINDS[kind])));
        }
        fs::write(&path, with_header(&text, &metadata)?)?;
    }
    for (i, scene) in of("Publications/").enumerate() {
        let path = project.root().join(&scene.path);
        let text = fs::read_to_string(&path)?;
        let mut metadata = metadata_of(&text).metadata;
        for _ in 0..3 {
            let to = prose.next(targets.len());
            metadata.links.push(Link::new(&targets[to], None));
        }
        let mut words: Vec<String> = text.split(' ').map(str::to_owned).collect();
        let mut at = 50;
        while at < words.len() {
            if words[at].chars().all(char::is_alphabetic) {
                let is_main = i % 5 == 0 && at == 50;
                let to = if is_main {
                    &main
                } else {
                    &targets[prose.next(targets.len())]
                };
                words[at] = format!("[[{to}|{}]]", words[at]);
            }
            at += 150 + prose.next(100);
        }
        fs::write(&path, with_header(&words.join(" "), &metadata)?)?;
    }
    Ok(())
}

fn count(folder: &Folder) -> usize {
    let inside = |content: &Content| match content {
        Content::Folder(folder) => count(folder),
        _ => 1,
    };
    folder.items.iter().map(|i| inside(&i.content)).sum()
}

fn main() -> Result<(), Box<dyn Error>> {
    let parent = std::env::args_os()
        .nth(1)
        .ok_or("usage: sample_project FOLDER")?;
    let parent = Path::new(&parent);
    match Project::create(parent, NAME, None) {
        Ok((project, _)) => {
            fill(&project)?;
            link(&project)?;
        }
        Err(ProjectError::Exists) => {}
        Err(e) => return Err(e.into()),
    }
    let project = Project::open(&parent.join(NAME))?;
    for _ in 0..5 {
        let start = Instant::now();
        let tree = project.tree();
        println!("{} files read in {:?}", count(&tree), start.elapsed());
    }

    let files = listed(&project.tree());
    let mut index = Index::new(project.root());
    let start = Instant::now();
    index.update(files.clone());
    println!("index made in {:?}", start.elapsed());
    let links = || files.iter().flat_map(|f| index.links_from(&f.path));
    let clear = links().filter(|l| matches!(l.to, Target::File(_))).count();
    let most = files.iter().map(|f| {
        let from: HashSet<_> = index.links_to(&f.path).map(|(from, _)| from).collect();
        from.len()
    });
    println!(
        "{} links, {clear} lead to a file, at most {} files to one",
        links().count(),
        most.max().unwrap_or(0)
    );
    for _ in 0..3 {
        let start = Instant::now();
        index.look_again();
        println!("nothing has changed, seen in {:?}", start.elapsed());
    }

    let mut mentions = Mentions::default();
    let start = Instant::now();
    let words = index.words(|group| project.name_kinds(group));
    println!(
        "{} words, known in {:?}",
        words.words.len(),
        start.elapsed()
    );
    mentions.set_words(words);
    for what in ["made", "asked for again"] {
        let start = Instant::now();
        let texts = index.versions();
        mentions.read(project.root(), &texts, &|| true);
        println!("mentions {what} in {:?}", start.elapsed());
    }

    let changed = project.root().join(&files[0].path);
    let text = fs::read_to_string(&changed)?;
    fs::write(&changed, format!("{text}\n[[Nobody]]\n"))?;
    let start = Instant::now();
    index.look_again();
    println!("one file has changed, followed in {:?}", start.elapsed());
    fs::write(&changed, text)?;
    Ok(())
}
