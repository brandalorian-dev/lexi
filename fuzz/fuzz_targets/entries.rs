//! Whatever is in one of Lexi's own YAML files, an entry is written exactly or refused, and
//! nothing else in the file changes (ADR-0014).
#![no_main]

use lexi_core::yaml::{Value, get, set};
use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;

const KEYS: [&str; 5] = ["order", "title", "archived", "name", "format"];

#[derive(Arbitrary, Debug)]
enum New {
    Text(String),
    List(Vec<String>),
    Records(Vec<Vec<(String, String)>>),
    None,
}

#[derive(Arbitrary, Debug)]
struct Input<'a> {
    changes: [(u8, New); 2],
    text: &'a str,
}

fuzz_target!(|input: Input| {
    // As `Settings` reads a file.
    let mut text = input
        .text
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n");
    for (key, new) in input.changes {
        let key = KEYS[usize::from(key) % KEYS.len()];
        let new = match new {
            New::Text(text) => Some(Value::Text(text)),
            New::List(list) => Some(Value::List(list)),
            New::Records(records) => Some(Value::Records(records)),
            New::None => None,
        };
        let others = |text: &str| KEYS.map(|k| (k != key).then(|| get(text, k)));
        let Ok(written) = set(&text, key, new.as_ref()) else {
            continue;
        };
        assert_eq!(get(&written, key), Ok(new.clone()), "{written}");
        assert_eq!(others(&written), others(&text), "{written}");
        // Again it changes nothing.
        assert_eq!(set(&written, key, new.as_ref()).as_ref(), Ok(&written));
        // A new entry comes after all there was, and goes again without a trace.
        let was_there = text.lines().any(|l| l.contains(key) || l.contains('\\'));
        if new.is_some() && !was_there {
            assert!(written.starts_with(&text), "{written}");
            let mut before = text.clone();
            if !before.is_empty() && !before.ends_with('\n') {
                before.push('\n');
            }
            assert_eq!(set(&written, key, None), Ok(before), "{written}");
        }
        text = written;
    }
});
