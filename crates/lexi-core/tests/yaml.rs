//! Tests for changing one entry of a YAML text.

use lexi_core::yaml::{Value, YamlProblem, get, set};
use proptest::prelude::*;

fn text(value: &str) -> Value {
    Value::Text(value.to_owned())
}

fn list(items: &[&str]) -> Value {
    Value::List(items.iter().map(|&s| s.to_owned()).collect())
}

const FOLDER: &str = "\
# The first part
title: \"Part 1: The storm\" # working title
order:
  - The storm.md
  # not sure about this one
  - 'Harbor.md'

# Added by another program
color: [red, {a: 1}]
";

#[test]
fn reads_entries() {
    assert_eq!(get(FOLDER, "title"), Ok(Some(text("Part 1: The storm"))));
    let order = list(&["The storm.md", "Harbor.md"]);
    assert_eq!(get(FOLDER, "order"), Ok(Some(order)));
    assert_eq!(get(FOLDER, "color"), Ok(Some(Value::Other)));
    assert_eq!(get(FOLDER, "size"), Ok(None));
    assert_eq!(get("order:\n", "order"), Ok(None));
    assert_eq!(get("", "order"), Ok(None));
    assert_eq!(get("- a\n", "order"), Err(YamlProblem::NotEntries));
    assert_eq!(get("a: [", "order"), Err(YamlProblem::Invalid));
}

#[test]
fn changes_only_the_entry() {
    assert_eq!(
        set(FOLDER, "title", Some(&text("Part 1"))).unwrap(),
        FOLDER.replace("\"Part 1: The storm\"", "Part 1")
    );
    let old = "  - The storm.md\n  # not sure about this one\n  - 'Harbor.md'\n";
    assert_eq!(
        set(FOLDER, "order", Some(&list(&["Who, me.md", "2"]))).unwrap(),
        FOLDER.replace(old, "  - \"Who, me.md\"\n  - 2\n")
    );
    assert_eq!(
        set(FOLDER, "order", None).unwrap(),
        FOLDER.replace(&format!("order:\n{old}"), "")
    );
    assert_eq!(
        set("a: 1", "order", Some(&list(&[]))).unwrap(),
        "a: 1\norder: []\n"
    );
    assert_eq!(set("", "name", Some(&text("x"))).unwrap(), "name: x\n");
}

#[test]
fn refuses_what_it_cannot_write() {
    let x = text("x");
    assert_eq!(
        set("a: 1\n...\n", "b", Some(&x)),
        Err(YamlProblem::NotWritable)
    );
    assert_eq!(
        set("a: 1\na: 2\n", "a", Some(&x)),
        Err(YamlProblem::NotEntries)
    );
    assert!(set("a: &x 1\nb: *x\n", "a", None).is_err());
}

proptest! {
    /// Any names can be stored, whatever else the text holds.
    #[test]
    fn any_list_reads_back(
        items in prop::collection::vec(".{0,12}", 0..6),
        others in prop::collection::vec("(a|b): [ -~é]{0,8}|# [a-z]{3}|  - x|", 0..5),
        there in any::<bool>(),
    ) {
        let mut before = others.join("\n");
        if there {
            before = format!("order:\n- old\n{before}");
        }
        if let Ok(after) = set(&before, "order", Some(&Value::List(items.clone()))) {
            prop_assert_eq!(get(&after, "order"), Ok(Some(Value::List(items))));
            for key in ["a", "b"] {
                prop_assert_eq!(get(&after, key), get(&before, key));
            }
        } else {
            // Only a text that cannot be read, or uses what is replaced, is refused.
            prop_assert!(!others.is_empty(), "{:?}", items);
        }
    }

    #[test]
    fn any_text_reads_back(value in any::<String>()) {
        let after = set("", "name", Some(&Value::Text(value.clone()))).unwrap();
        let read = get(&after, "name").unwrap();
        prop_assert_eq!(read, Some(Value::Text(value)));
    }
}
