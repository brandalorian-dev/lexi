//! Whatever an author writes in the files of a vocabulary pack, reading them ends, names
//! only lines that exist, and lets nothing through that a pack cannot hold (ADR-0015).
#![no_main]

use lexi_vocab::source::{read_pack_file, read_topic_file};
use lexi_vocab::{Pack, Problem, Topic};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    let _ = Pack::from_file(text);
    let lines = text
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .lines()
        .count()
        .max(1);
    let check = |problems: &[Problem]| {
        for problem in problems {
            assert!(
                problem.line.is_none_or(|l| (1..=lines).contains(&l)),
                "{problem:?}"
            );
        }
        !problems.iter().any(Problem::is_error)
    };
    let (about, problems) = read_pack_file("pack.yaml", text);
    if check(&problems) {
        let about = about.unwrap();
        let pack = Pack {
            id: about.id,
            name: about.name,
            description: about.description,
            ..Pack::default()
        };
        assert_eq!(Pack::from_file(&pack.to_file()), Ok(pack));
    }
    let (topic, problems) = read_topic_file("T.yaml", text, true);
    if check(&problems) {
        let pack = Pack {
            id: "a".into(),
            name: "A".into(),
            topics: vec![Topic {
                name: topic.title.unwrap_or_else(|| "T".into()),
                description: topic.description,
                words: topic.words,
                groups: topic.groups,
                topics: Vec::new(),
            }],
            ..Pack::default()
        };
        assert_eq!(Pack::from_file(&pack.to_file()), Ok(pack));
    }
});
