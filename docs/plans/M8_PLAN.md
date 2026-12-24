# M8 plan: Vocabulary (0.6)

Status: reviewed by the owner on 2026-12-24. Steps 1 and 2 are pulled ahead of the rest of M3 (owner's decision, 2026-12-24); M3 is paused after its step 4 and goes on with step 5 afterwards. Parent: [PROJECT_PLAN.md](PROJECT_PLAN.md), sections 4.5 and 5.

## 1. Goal

Word libraries that help when a word or an idea is missing: like a thesaurus, but organized by topic. The owner writes them as datapacks; Lexi shows them.

**This part (steps 1 and 2) is done when** the owner can write a pack by hand, have the tool find mistakes in it, and build it into one file. Lexi itself does not show packs until step 3.

## 2. Steps

| Step | Delivers | When |
|---|---|---|
| 0 | This plan, and the owner's answers in section 6 | Done |
| 1 | **Pack format:** decision record ADR-0015; reading and checking a pack in `lexi-vocab` | Now |
| 2 | **`lexi pack`:** the commands to start, check, show and build a pack; a sample pack; a guide for writing packs | Now |
| 3 | **Viewer:** installing packs; browsing and searching them in the Information pane | In M8 |
| 4 | **Dictionary source:** Open English WordNet or a Wiktionary extract (owner's decision, still open) | In M8 |
| 5 | **Dictionary:** bundled as a replaceable datapack; a click on a word shows its definition | In M8 |
| 6 | **Acceptance** | In M8 |

Each step is one pull request. Steps 3 to 6 get their details when M8 comes up again.

## 3. The pack format (step 1)

[ADR-0015](../adr/0015-vocabulary-packs.md) has the exact rules and goes before this section. Choices in this section are Claude's unless marked otherwise; the owner may overrule them.

### 3.1 Files

Folders and files are the topics (owner's decision):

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
      Sounds.yaml
```

- **A topic's name** is the name of its file or folder. `title` gives another one, for names that cannot be a file name ("Day / Night").
- **Order:** by name, as in the Explorer. `order` in `topic.yaml` or `pack.yaml` lists names that go first.
- **Other files** and names that start with a dot are ignored, so notes and a `.git` folder can stay in the pack's folder.

### 3.2 `pack.yaml`

```yaml
format: 1
id: nature-words         # stays the same for all versions of the pack
name: Nature words
version: 1
language: en
author: A. Writer
license: CC-BY-4.0
description: Weather, landscape and seasons.
```

`format`, `id` and `name` are required. `lexi pack new` fills them in.

### 3.3 A topic

```yaml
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
    - patter
    - lash down
```

- **A word** can be a single word or a phrase. A plain word is enough; `note`, `tags` and `definition` are optional (owner's decision). An own definition goes before the dictionary's.
- **Groups** have names of your choice, or are left out (owner's decision). Words and groups keep the order in which they are written.
- **Everything is text.** YAML reads `no`, `on` or `1984` as something else; Lexi does not.
- **The same word** may be in several topics. It may also be in several groups, such as a noun and a verb. Twice in the same group is reported as a likely mistake.
- **Entries that Lexi does not know** are errors when checking, as they are mostly typing mistakes and would lose words. A Lexi that opens a newer built pack ignores them, so the format can grow.

### 3.4 The built pack

One file, `nature-words.lexipack`: JSON text with the whole tree, checked and in its final order. Lexi reads only this file and never the folder. It holds nothing about the computer it was built on, and building the same folder twice gives the same bytes, so a pack can be kept under version control.

### 3.5 As built (step 1)

In `crates/lexi-vocab`:

| File | What it does |
|---|---|
| `yaml.rs` | YAML as a tree with line numbers, and the search for the slip behind an error of the parser, which often names a later line |
| `source.rs` | `pack.yaml` and the topics as text: `read_pack_file`, `read_topic_file` |
| `folder.rs` | A whole folder: `folder::read` gives the pack, or all problems with file and line |
| `pack.rs` | The pack itself, and its file: `Pack::to_file`, `Pack::from_file` |

- Nothing here writes to disk. Saving the built pack is part of the tool.
- A pack with 1,000 topics and 100,000 words is checked and built in 0.06 s, and the built file is read in 0.007 s (release build in WSL, 2026-12-24).
- Fuzzing (target `pack`) found two wrong line numbers, both fixed.

## 4. The tool (step 2)

| Command | What it does |
|---|---|
| `lexi pack new FOLDER` | Makes a folder with a `pack.yaml` and one topic to start from. Never writes over anything |
| `lexi pack check FOLDER` | Lists all problems, not only the first, each with file and line |
| `lexi pack show FOLDER` | Prints the tree with the number of words. Also takes a built pack |
| `lexi pack build FOLDER` | Checks, then writes the `.lexipack` file into the pack's folder |

- **Code:** `lexi-vocab` reads, checks and builds packs, and the viewer will use the same code. `lexi-cli` holds only the commands, and saves through `lexi_project::file::write`.
- **The author's files are never changed.** A failed build leaves the earlier `.lexipack` as it was.
- **Errors** stop a build: YAML that cannot be read, a missing `name`, a word without text, an unknown entry. **Warnings** do not: a word twice in one group, an empty topic. ADR-0015 lists them all.
- **Messages say what to do.** The mistakes that are easy to make by hand get their own: a tab in the indentation, a missing space after `-` or `:`, and a note that is not indented far enough below its word.
- **Where it runs:** in WSL, as Smart App Control may block a freshly built program on the owner's Windows. The packs can be in a Windows folder and be written with any text editor.
- **Sample pack:** `packs/sample/`, small, and with every feature of the format once. The tests build it.
- **Guide:** `docs/packs.md`, for people who write packs and do not program.

**As built** (choices by Claude):

- **The built file is in the pack's folder,** named after the `id`, so it is always in the same place. Building again replaces it, but never a file that is not a pack.
- **`new`** takes a new or an empty folder. The name of the pack is that of the folder, and the `id` is made from it.
- **`show`** counts the words of each topic without those of the topics below it. It says if there are warnings, and lists the mistakes if the pack cannot be built.
- **Exit codes:** 0 if it worked, also with warnings; 1 if the pack has errors or a file cannot be read or written; 2 if the command was not written correctly.
- **Characters that would control the terminal** are replaced when names are printed, as a built pack can come from anywhere.
- **The examples in the guide** are checked by a test, like the sample pack.

## 5. Testing

- **Unit tests** for each rule and each message, on small packs.
- **Property test:** a random pack, written as YAML, built and read again, is the same pack.
- **Fuzzing** of the topic reader, weekly in CI like the other targets.
- **The tool** runs on both systems in CI, on the sample pack.
- **Size:** a pack with 1,000 topics and 100,000 words is checked and built in under 2 seconds.

## 6. Questions for the owner

Answered on 2026-12-24:

| Question | Answer |
|---|---|
| How much of M8 now? | The format and the tool with a sample pack; then back to M3 step 5 |
| What can a word carry? | A plain word is enough; note, tags and own definition are optional |
| How are words arranged in a topic? | In groups with free names, or without groups |
| How are the files laid out? | Folders and files are the topics, one file per topic |
| Where do the owner's own packs live? | In a folder or repository of their own, not in Lexi's public repository |
| References between topics ("see also")? | Not now. They can be added later without breaking packs |
