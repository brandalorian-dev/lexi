//! Tests for the texts of a pack's files, and for the messages about slips in them.

use lexi_vocab::source::{read_pack_file, read_topic_file};
use lexi_vocab::{Group, Problem, Severity, Word};

fn word(text: &str) -> Word {
    Word {
        word: text.into(),
        ..Word::default()
    }
}

/// The problems of a topic, as `line severity message`.
fn slips(text: &str) -> Vec<String> {
    shown(&read_topic_file("T.yaml", text, false).1)
}

fn shown(problems: &[Problem]) -> Vec<String> {
    let line = |p: &Problem| p.line.map_or("-".into(), |l| l.to_string());
    let kind = |p: &Problem| match p.severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
    };
    problems
        .iter()
        .map(|p| format!("{} {}: {}", line(p), kind(p), p.message))
        .collect()
}

/// Checks that `text` has exactly one problem, which starts with `expected`.
#[track_caller]
fn one_slip(text: &str, expected: &str) {
    let found = slips(text);
    assert!(
        found.len() == 1 && found[0].starts_with(expected),
        "{text}\nexpected {expected}\nfound {found:#?}"
    );
}

#[test]
fn a_topic_with_everything() {
    let text = "\u{feff}title: Rain & drizzle\r
description: >\r
  From mist\r
  to cloudburst.\r
# A comment\r
words:\r
  - rain   # another\r
  - petrichor:\r
      note: the smell of rain\r
  - \"'tis\"\r
groups:\r
  Light:\r
  - mizzle:\r
      tags: [dialect, British]\r
      definition: 'fine rain: between mist and drizzle'\r
  Verbs:\r
    - rain\r
    - lash down\r
";
    let (topic, problems) = read_topic_file("T.yaml", text, false);
    assert_eq!(problems, []);
    assert_eq!(topic.title.as_deref(), Some("Rain & drizzle"));
    let description = topic.description.as_deref();
    assert_eq!(description, Some("From mist to cloudburst."));
    let petrichor = Word {
        note: Some("the smell of rain".into()),
        ..word("petrichor")
    };
    assert_eq!(topic.words, [word("rain"), petrichor, word("'tis")]);
    let mizzle = Word {
        definition: Some("fine rain: between mist and drizzle".into()),
        tags: vec!["dialect".into(), "British".into()],
        ..word("mizzle")
    };
    let group = |name: &str, words| Group {
        name: name.into(),
        words,
    };
    assert_eq!(
        topic.groups,
        [
            group("Light", vec![mizzle]),
            group("Verbs", vec![word("rain"), word("lash down")])
        ]
    );
}

#[test]
fn everything_is_text() {
    let words = [
        "no",
        "on",
        "null",
        "~",
        "1984",
        "1.50",
        "0x1F",
        "2026-12-24",
        "rock 'n' roll",
        "’tis",
        "C#",
        "true",
    ];
    let text = format!("words:\n  - {}\n", words.join("\n  - "));
    let (topic, problems) = read_topic_file("T.yaml", &text, false);
    assert_eq!(problems, []);
    assert_eq!(topic.words, words.map(word));
}

#[test]
fn entries_may_be_empty() {
    for text in [
        "",
        "# only this\n",
        "words:\n",
        "words: []\ngroups:\n",
        "groups:\n  Light:\n",
    ] {
        let (topic, problems) = read_topic_file("T.yaml", text, false);
        assert_eq!(problems, [], "{text}");
        assert!(topic.words.is_empty() && topic.groups.is_empty());
    }
    // An entry without a value says nothing.
    let text = "words:\n  - rain:\n      note:\n      tags:\n  - hail:\n";
    let (topic, problems) = read_topic_file("T.yaml", text, false);
    assert_eq!(problems, []);
    assert_eq!(topic.words, [word("rain"), word("hail")]);
}

#[test]
fn slips_that_yaml_accepts() {
    let space = "Put a space after the hyphen.";
    one_slip("words:\n  -rain\n  -hail\n", &format!("2 error: {space}"));
    one_slip(
        "words:\n  - rain\n    -hail\n",
        &format!("3 error: {space}"),
    );
    one_slip(
        "words:\n  - rain\n\n    - hail\n  - snow\n",
        "4 error: This line is indented further than the one above",
    );
    one_slip(
        "words:\n  - rain\n    fall\n",
        "3 error: The word has to be on one line.",
    );
    one_slip(
        "words:\n  - petrichor:\n    note: a smell\n",
        "3 error: \"note\" belongs to \"petrichor\", so indent it further",
    );
    one_slip(
        "words:\n  - petrichor\n  - note: a smell\n",
        "3 error: \"note\" belongs to a word",
    );
    one_slip(
        "words:\n  - rain:\n    hail:\n",
        "3 error: Put \"- \" in front of \"hail\"",
    );
    one_slip(
        "words:\n  - rain\n  - #hail\n  - snow\n",
        "3 error: What follows \"#\" is a comment",
    );
    one_slip(
        "words:\n  - rain\n  -\n  - snow\n",
        "3 error: The word is empty.",
    );
    one_slip("words:\n  - rain\n  -\n", "3 error: The word is empty.");
    one_slip("words:\n  - \" \"\n", "2 error: The word is empty.");
    one_slip(
        "words:\n  - petrichor:\n      note:a smell\n",
        "3 error: Put a space after the colon.",
    );
    one_slip(
        "words:\n  - petrichor: a smell\n",
        "2 error: Only a word can be on this line.",
    );
    one_slip(
        "words:\n  - petrichor:\n      - note: a smell\n",
        "2 error: Below \"petrichor\" there can be: note, definition, tags",
    );
    one_slip(
        "words:\n  - mizzle:\n      tags: dialect, British\n",
        "3 error: Tags are a list",
    );
    one_slip("words:\n  - - rain\n", "2 error: One hyphen");
}

#[test]
fn characters_that_yaml_uses() {
    for (start, sign) in [
        ("[sic]", '['),
        ("{rain}", '{'),
        ("? rain", '?'),
        ("*rain", '*'),
        ("&rain hail", '&'),
        ("!rain hail", '!'),
        ("%rain", '%'),
        ("@rain", '@'),
        ("`rain`", '`'),
        ("> rain", '>'),
        ("| rain", '|'),
    ] {
        for text in [
            format!("words:\n  - hail\n  - {start}\n"),
            format!("words:\n  - hail\n  - {start}\n  - snow\n"),
        ] {
            one_slip(
                &text,
                &format!("3 error: YAML has a use of its own for \"{sign}\""),
            );
        }
    }
}

#[test]
fn slips_that_yaml_reports_elsewhere() {
    let quotation = "error: YAML takes the quotation mark at the start";
    one_slip("words:\n  - 'tis\n  - rain\n", &format!("2 {quotation}"));
    one_slip(
        "words:\n  - rain\n  - 'tis\n  - 'twas\n  - snow\n",
        &format!("3 {quotation}"),
    );
    one_slip("words:\n  - \"grey\" sky\n", &format!("2 {quotation}"));
    assert!(slips("words:\n  - 'tis\n")[0].ends_with(": \"'tis\""));
    assert!(slips("words:\n  - \"grey\" sky\n")[0].ends_with(": '\"grey\" sky'"));

    let tab = "error: There is a tab in front of this line.";
    one_slip("words:\n\t- rain\n", &format!("2 {tab}"));
    one_slip(
        "words:\n  - rain:\n  \t  note: x\n  - hail\n",
        &format!("3 {tab}"),
    );
    one_slip(
        "words:\n  - rain\n  -hail\n  - snow\n",
        "3 error: Put a space after the hyphen.",
    );
    one_slip(
        "words:\n  - rain\ngroups:\n  Light:\n    - mist\n  Dark:x\n",
        "6 error: Put a space after the colon.",
    );
    one_slip(
        "words:\n  - rain:\n      note: from Latin: pluvia\n",
        "3 error: A text with a colon in it needs quotation marks: \"from Latin: pluvia\"",
    );
    one_slip(
        "words:\n  - rain\n  hail\n",
        "3 error: Start a word with \"- \"",
    );
    let line_up = "error: This line does not line up with the lines above it.";
    one_slip(
        "words:\n  - petrichor:\n   note: x\n",
        &format!("3 {line_up}"),
    );
    one_slip("words:\n  - rain\n - hail\n", &format!("3 {line_up}"));
    for (text, line) in [
        ("words:\n  - [sic\n  - rain\n", 2),
        ("words:\n  - rain:\n      tags: [dialect\n  - hail\n", 3),
        ("words:\n  - {sic\n", 2),
    ] {
        one_slip(text, &format!("{line} error: There is no "));
    }
    // A longer text before the slip is not blamed for it.
    one_slip(
        "description: \"It can\n  rain\"\nwords:\n  - 'tis\n  - hail\n",
        &format!("4 {quotation}"),
    );
    one_slip(
        "description: |\n  -rain\n  'tis\nwords:\n  - rain\n - hail\n",
        &format!("6 {line_up}"),
    );
}

#[test]
fn slips_in_the_entries() {
    one_slip(
        "word:\n  - rain\n",
        "1 error: Lexi does not know \"word\" here.",
    );
    let found = slips("words: [rain]\nLight:\n  - mist\n");
    assert!(found[0].contains("put it below \"groups:\""), "{found:?}");
    one_slip(
        "words: [rain]\nwords: [hail]\n",
        "2 error: \"words\" is already on line 1.",
    );
    one_slip(
        "groups:\n  Light: [rain]\n  Light: [hail]\n",
        "3 error: \"Light\" is already on line 2.",
    );
    one_slip(
        "words:\n  - rain:\n      notes: x\n",
        "3 error: Lexi does not know \"notes\" here.",
    );
    one_slip(
        "- rain\n- hail\n",
        "1 error: Write \"words:\" above the list.",
    );
    one_slip(
        "rain\nhail\n",
        "1 error: The file has to consist of entries",
    );
    one_slip("words:[rain]\n", "1 error: Put a space after the colon.");
    one_slip(
        "words:\n  Light:\n    - rain\n",
        "1 error: Write each word on a line of its own",
    );
    one_slip("words: rain\n", "1 error: Write each word on a line");
    one_slip(
        "groups:\n  - Light:\n      - rain\n",
        "1 error: A group is a name with a colon after it",
    );
    one_slip("title: [a]\n", "1 error: \"title\" takes a text");
    one_slip("order: [a]\n", "1 error: Only a folder has an order.");
    one_slip(
        "words: [rain]\n---\nwords: [hail]\n",
        "2 error: \"---\" starts a second document",
    );
}

#[test]
fn comments_are_not_blamed() {
    for comment in ["from: Latin: x", "say: 'tis nice", "[x", "- 'x"] {
        one_slip(
            &format!("words:\n  - rain # {comment}\n  -hail\n"),
            "3 error: Put a space after the hyphen.",
        );
    }
    // A "#" in a quotation starts no comment.
    one_slip(
        "words:\n  - \"C #\" sharp\n",
        "2 error: YAML takes the quotation mark at the start",
    );
}

#[test]
fn slips_in_brackets() {
    let quotation = "error: YAML takes the quotation mark at the start";
    for (text, line) in [
        ("words: [rain,\n  'tis,\n  hail]\n", 2),
        ("words: [rain, 'tis, hail]\n", 1),
        ("words:\n  - rain:\n      tags: [dialect, 'tis]\n", 3),
        ("words:\n  - rain:\n      tags: [\"a, b\", 'tis]\n", 3),
        ("words:\n  - rain: {note: 'tis}\n", 2),
    ] {
        one_slip(text, &format!("{line} {quotation}"));
        assert!(slips(text)[0].ends_with(": \"'tis\""), "{:?}", slips(text));
    }
    one_slip(
        "words:\n  - rain:\n      tags: [a, @b]\n",
        "3 error: YAML has a use of its own for \"@\"",
    );
    one_slip(
        "words: [rain,\n  hail\ngroups:\n  Light: [a]\n",
        "1 error: There is no \"]\"",
    );
}

#[test]
fn a_colon_that_is_missing_or_too_many() {
    for spaces in ["    ", "      ", "        "] {
        one_slip(
            &format!("words:\n  - petrichor # x\n{spaces}note: a smell\n  - hail\n"),
            "3 error: \"note\" belongs to the word above, so put a colon after \"petrichor\" there.",
        );
    }
    one_slip(
        "words:\n  - \"'tis\"\n      tags: [a]\n",
        "3 error: \"tags\" belongs to the word above, so put a colon after \"'tis\" there.",
    );
    one_slip(
        "words:\n  - rain:\n      tags: [a: b]\n",
        "3 error: The tag cannot have a colon after it here.",
    );
    let (_, problems) = read_topic_file("topic.yaml", "order:\n  - Rain:\n", true);
    assert!(shown(&problems)[0].starts_with("2 error: A name cannot have a colon after it here."));
}

#[test]
fn backslashes_in_quotation_marks() {
    let text = "words:\n  - \"C:\\dir\"\n";
    one_slip(text, "2 error: YAML has a use of its own for \"\\\"");
    assert!(slips(text)[0].ends_with(": 'C:\\dir'"));
    one_slip(
        "words: [\"C:\\users\"]\n",
        "1 error: YAML has a use of its own for \"\\\"",
    );
    assert_eq!(slips("words: ['C:\\dir', \"\\u00e4\"]\n"), [""; 0]);
}

/// Found by fuzzing.
#[test]
fn lines_are_those_of_the_file() {
    // Each line end counts, also the one of old Macs.
    one_slip("words:\r  - rain\r  - #hail\r", "3 error: What follows");
    for text in ["?", "? ", "words:\n  - rain\n?\n"] {
        let (_, problems) = read_topic_file("T.yaml", text, false);
        let last = text.lines().count();
        assert!(!problems.is_empty(), "{text}");
        assert!(
            problems.iter().all(|p| p.line <= Some(last)),
            "{problems:?}"
        );
    }
}

#[test]
fn all_problems_are_reported() {
    let text = "words:\n  - rain\n  - #x\n  - rain\ngrops:\n  Light:\n    - a\n";
    let found = slips(text);
    assert_eq!(found.len(), 3, "{found:#?}");
    assert!(found[0].starts_with("3 error"));
    assert_eq!(
        found[1],
        "4 warning: \"rain\" is already in this group, on line 2."
    );
    assert!(found[2].starts_with("5 error"));
}

#[test]
fn the_same_word_in_two_groups_is_fine() {
    let text = "words: [rain, Rain]\ngroups:\n  Nouns: [rain]\n  Verbs: [rain]\n";
    assert_eq!(slips(text), [""; 0]);
}

#[test]
fn a_folder_can_have_an_order() {
    let (topic, problems) = read_topic_file("topic.yaml", "order:\n  - Rain\n  - No\n", true);
    assert_eq!(problems, []);
    assert_eq!(topic.order, [("Rain".into(), 2), ("No".into(), 3)]);
}

#[test]
fn a_pack_file() {
    let text = "format: 1
id: nature-words
name: Nature words
version: 1.10
language: en-GB
author: A. Writer
license: CC-BY-4.0
description: Weather, landscape and seasons.
order: [Weather]
";
    let (pack, problems) = read_pack_file("pack.yaml", text);
    assert_eq!(problems, []);
    let pack = pack.unwrap();
    assert_eq!(pack.id, "nature-words");
    assert_eq!(pack.name, "Nature words");
    assert_eq!(pack.version.as_deref(), Some("1.10"));
    assert_eq!(pack.language.as_deref(), Some("en-GB"));
    assert_eq!(pack.author.as_deref(), Some("A. Writer"));
    assert_eq!(pack.license.as_deref(), Some("CC-BY-4.0"));
    assert_eq!(pack.order, [("Weather".into(), 9)]);
}

#[test]
fn slips_in_a_pack_file() {
    let check = |text: &str| shown(&read_pack_file("pack.yaml", text).1);
    let good = "format: 1\nid: a\nname: A\n";
    assert_eq!(check(good), [""; 0]);

    for empty in ["", "format:\nid:\nname:\n"] {
        let found = check(empty);
        assert_eq!(found.len(), 3, "{found:?}");
        assert!(found[0].starts_with("- error: The pack has no \"format\"."));
        assert!(found[1].starts_with("- error: The pack has no \"id\"."));
        assert!(found[2].starts_with("- error: The pack has no \"name\"."));
    }
    // A newer format may have entries of its own: only the version is reported.
    let newer = check("sounds: x\nformat: 2\n");
    assert_eq!(newer.len(), 1, "{newer:?}");
    assert!(newer[0].starts_with("2 error: This pack is written for a newer version"));

    // Quotation marks with nothing in them are not a value.
    let nothing = check("format: 1\nid: \"\"\nname: \" \"\n");
    assert_eq!(
        nothing,
        ["2 error: \"id\" is empty.", "3 error: \"name\" is empty."]
    );

    for (text, expected) in [
        (
            "format: one\nid: a\nname: A\n",
            "1 error: \"format\" is a number",
        ),
        (
            "format: 0\nid: a\nname: A\n",
            "1 error: \"format\" is a number",
        ),
        (
            "format: [1]\nid: a\nname: A\n",
            "1 error: \"format\" is a number",
        ),
        (
            "format: 1\nid: Nature words\nname: A\n",
            "2 error: The id can have",
        ),
        (
            "format: 1\nid: [a]\nname: A\n",
            "2 error: \"id\" takes a text",
        ),
        (
            "format: 1\nid: a\nname: [A]\n",
            "3 error: \"name\" takes a text",
        ),
        (
            &format!("{good}language: English\n"),
            "4 error: Write the language as",
        ),
        (
            &format!("{good}licence: x\n"),
            "4 error: Lexi does not know \"licence\"",
        ),
        (
            &format!("{good}order: Rain\n"),
            "4 error: \"order\" is a list",
        ),
        (
            &format!("{good}words: [a]\n"),
            "4 error: Lexi does not know \"words\"",
        ),
    ] {
        let found = check(text);
        assert!(
            found.len() == 1 && found[0].starts_with(expected),
            "{text}\n{found:#?}"
        );
    }
}
