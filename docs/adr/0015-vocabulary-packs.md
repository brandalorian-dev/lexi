# ADR-0015: The format of vocabulary packs

Status: Accepted, 2026-12-24 (drafted by Claude, accepted by the owner; folders as topics, optional extras per word, free groups and no references between topics were decided by the owner the same day)

## Context

The owner writes word libraries, organized by topic, by hand in a text editor. The `lexi pack` tool checks them and builds each into one file, which Lexi shows ([M8_PLAN](../plans/M8_PLAN.md)). This record fixes both forms: the folder that the author writes, and the built file.

The files are YAML, as elsewhere in Lexi. YAML is easy to write, but it accepts some slips without complaint and changes their meaning. Tried with the parser that Lexi uses:

| Written | What YAML makes of it |
|---|---|
| `-rain` and `-hail` on two lines (no space after `-`) | One text, "-rain -hail" |
| `- hail` indented further than `- rain` above it | One word, "rain - hail" |
| `note:` directly below its word, not further in | A second word called "note" |
| `- #hail` | An empty word |
| `- 'tis` | An error, often reported on another line, as `'` opens a quotation |

So the format has to be stricter than YAML.

## Decision

### The folder

```
nature-words/
  pack.yaml              about the pack
  Weather/
    topic.yaml           optional: words and settings of "Weather" itself
    Rain.yaml
    Wind.yaml
  Landscape/
    Forest/
      Trees.yaml
```

- **Topics:** each folder and each `.yaml` file is a topic, except `pack.yaml` at the top and `topic.yaml`. Topics can be up to 32 levels deep.
- **A topic's name** is the name of its file, without `.yaml`, or of its folder. `title` replaces it where the name cannot be a file name, as in "Day / Night".
- **Two topics in one folder cannot have the same name,** also not in other upper or lower case, nor as `Rain.yaml` next to a folder `Rain`. The words of the folder belong in `Rain/topic.yaml`.
- **Order:** by name, "Chapter 2" before "Chapter 10", with files and folders mixed. `order` in `pack.yaml` (for the top) or `topic.yaml` lists the names of files or folders that go first, without `.yaml`.
- **Left out:** names that start with a dot, all other files, and folders without any topic in them. Links to folders are not followed.
- **Files** are UTF-8 text. A byte order mark and Windows line ends are fine.

### `pack.yaml`

```yaml
format: 1
id: nature-words
name: Nature words
version: 1
language: en
author: A. Writer
license: CC-BY-4.0
description: Weather, landscape and seasons.
```

| Entry | Meaning |
|---|---|
| `format` | Required. The version of this format |
| `id` | Required. Small letters `a`–`z`, digits and hyphens. Lexi knows the pack by it: a pack with the same `id` replaces the earlier one, so it stays the same when the name changes |
| `name` | Required. The name shown |
| `version`, `author`, `license`, `description` | Optional text, shown as written |
| `language` | Optional, such as `en` or `en-GB` |
| `order` | Optional, see above |

### A topic

```yaml
title: Rain & drizzle
description: From mist to cloudburst.
words:
  - rain
  - petrichor:
      note: the smell of rain on dry earth
groups:
  Light:
    - drizzle
    - mizzle:
        tags: [dialect, British]
        definition: fine rain, between mist and drizzle
  Verbs:
    - rain
    - lash down
```

- **All entries are optional:** `title`, `description`, `words`, `groups`, and in `topic.yaml` also `order`.
- **A word** is a word or a phrase on one line. It can carry `note`, `definition` and `tags` (a list). A definition here goes before the dictionary's.
- **Groups** have free names. Groups and words keep the order in which they are written.
- **The same word** can be in several topics and in several groups, such as "rain" as a noun and as a verb.
- **Everything is text:** `no`, `on`, `null` and `1984` are words like any other.
- **Quotation marks** are needed around a word or text that starts with a character YAML uses itself (`'` `"` `#` `*` `&` `!` `%` `@` `[` `{` and a few more), or that contains `: ` or ` #`. So `"'tis"`. The curly apostrophe, as in `’tis`, needs none.
- **Comments** after `#` are for the author and do not go into the built pack.

### Checking

All problems are reported, each with file and line. Errors stop a build, warnings do not.

| Errors | Warnings |
|---|---|
| YAML that cannot be read, or a file that is not UTF-8 | A word twice in the same group, or twice outside groups |
| A required entry of `pack.yaml` that is missing or not valid | A topic without any words or topics below it |
| An entry that the format does not know, or one given twice | A name in `order` that is not there |
| A word that is empty or goes over several lines | A file that was probably meant as a topic: `Rain.yml`, `Rain.yaml.txt` |
| A `note`, `definition` or `tags` that is not indented further than its word | |
| Text where a list belongs, or the reverse, such as `- petrichor: the smell of rain` | |
| Two topics with the same name in one folder | |
| YAML's anchors, aliases and type marks (`&a`, `*a`, `!a`), and several documents in one file | |

- **Unknown entries are errors,** because `grops:` would otherwise lose a whole set of words.
- **A higher `format`** than the tool knows is an error that says to update Lexi.

### The built pack

One file, `nature-words.lexipack`, named after the `id`. It is JSON in UTF-8:

```json
{"lexipack":1,"id":"nature-words","name":"Nature words","topics":[
  {"name":"Weather","topics":[
    {"name":"Rain & drizzle","words":["rain",{"word":"petrichor","note":"the smell of rain on dry earth"}],
     "groups":[{"name":"Light","words":["drizzle"]}]}]}]}
```

- **`lexipack`** is the version of the format. It goes up only when an older Lexi would misread the pack. Lexi does not open a higher one.
- **Everything is in its final order,** and `title` and `order` are already applied. Entries without a value are left out.
- **Entries that Lexi does not know** are skipped here, so later versions can add some.
- **The same folder always gives the same bytes.** The file holds no dates, paths or names of the computer or its user.
- **Lexi reads only this file,** and checks it as it would any file from elsewhere.

## Consequences

- Packs can be written with any text editor, and kept under version control.
- The folder is strict and the built file is tolerant: slips show while writing, and a pack from a newer tool still opens where it can.
- Authors have to learn two rules of YAML: the indentation, and when to use quotation marks. The messages of the tool and the guide explain both.
- An older tool cannot build a folder that uses newer entries.
- References between topics can be added later: names are unique in their folder, so a path such as `Weather/Wind` points to one topic.
- The bundled dictionary may need another form for its size. That is decided with its source, later in M8.
