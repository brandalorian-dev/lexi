//! Makes the large sample project for the budgets of M3 (M3_PLAN 5.3): five novels,
//! about 2,000 files and a million words of made-up text. The same call always makes
//! the same project.
//!
//! `cargo run --release -p lexi-project --example sample_project -- FOLDER` makes the
//! project "Large sample" in FOLDER, or uses the one that is there, and prints how long
//! reading its tree takes.

use std::error::Error;
use std::fs;
use std::path::Path;
use std::time::Instant;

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
        Ok((project, _)) => fill(&project)?,
        Err(ProjectError::Exists) => {}
        Err(e) => return Err(e.into()),
    }
    let project = Project::open(&parent.join(NAME))?;
    for _ in 0..5 {
        let start = Instant::now();
        let tree = project.tree();
        println!("{} files read in {:?}", count(&tree), start.elapsed());
    }
    Ok(())
}
