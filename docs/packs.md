# Writing vocabulary packs

A vocabulary pack is a library of words, sorted by topic. You write it as a folder of small text files. The `lexi pack` tool finds mistakes in it and turns it into one file for Lexi.

You need a text editor and a terminal. You do not need to know how to program.

> Lexi itself cannot show packs yet. That comes with a later version. Packs you write now will work with it.

## Getting the tool

There is no ready-made download yet, so you build the tool from Lexi's source. This needs [Rust](https://rustup.rs/) and [Git](https://git-scm.com/).

```sh
git clone https://github.com/brandalorian-dev/lexi
cd lexi
cargo install --path crates/lexi-cli --locked
```

After that, `lexi pack` works in every folder. To update the tool, run `git pull` and the last line again.

**On Windows,** Smart App Control may block a program you have built yourself. The tool then works in WSL (Linux inside Windows). Your packs can stay in a Windows folder: `C:\Users\Ann\Words` is `/mnt/c/Users/Ann/Words` there.

## Your first pack

```sh
lexi pack new "Nature words"
```

This makes a folder with two files: `pack.yaml`, which describes the pack, and `Example.yaml`, a topic to start from. Change them as you like. Then:

```sh
lexi pack check "Nature words"
```

This lists all mistakes with file and line, and says what to do about each. When it finds none, build the pack:

```sh
lexi pack build "Nature words"
```

This writes `nature-words.lexipack` into the folder. It is the file for Lexi. Your own files are never changed.

To see all topics with their number of words, use `lexi pack show "Nature words"`. It also works for a built pack.

The folder [`packs/sample`](../packs/sample) in Lexi's source is a small pack that uses everything described here.

## Topics are files and folders

```text
Nature words/
  pack.yaml
  Weather/
    topic.yaml
    Rain.yaml
    Wind.yaml
  Landscape/
    Forest/
      Trees.yaml
```

- **Each file is a topic,** and its name is the name of the topic: `Rain.yaml` is "Rain".
- **Each folder is a topic** with other topics in it, as deep as you want (up to 32 levels).
- **A folder's own words** go into a file called `topic.yaml` in that folder. You only need it if there are any.
- **Other files** are left out, so you can keep notes in the folder. So are files whose name starts with a dot.

The files have to end in `.yaml` and be saved as UTF-8, which almost every editor does by itself.

## Words

The words of a topic are a list. Each word or phrase has a line of its own, with a hyphen and a space in front:

```yaml
words:
  - rain
  - drizzle
  - cats and dogs
```

If you want to say more about a word, put a colon after it and write below it, indented further:

```yaml
words:
  - rain
  - petrichor:
      note: the smell of rain on dry earth
  - mizzle:
      definition: fine rain, between mist and drizzle
      tags: [dialect, British]
```

| Entry | What it is for |
|---|---|
| `note` | Anything you want to remember about the word |
| `definition` | Your own definition. Lexi will show it before the one from its dictionary |
| `tags` | Short labels, in square brackets with commas between them |

## Groups

Words can be in groups, with names you choose: by mood, by part of speech or anything else.

```yaml
words:
  - rain
groups:
  Light:
    - drizzle
    - mizzle
  Verbs:
    - patter
    - lash down
```

A topic can have words, groups or both. The same word can be in several groups and topics. Words and groups stay in the order in which you write them.

## More for a topic

```yaml
title: Rain / drizzle
description: From mist to cloudburst.
words:
  - rain
```

- **`title`** is the name of the topic if it cannot be a file name.
- **`description`** says what the topic is about.

Topics are sorted by name. If some should go first, list them under `order`, in the `topic.yaml` of their folder:

```yaml
order:
  - Rain
  - Wind
```

For the topics at the top, `order` goes into `pack.yaml`. Use the names of the files and folders, without `.yaml`.

## `pack.yaml`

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

Only the first three are required.

- **`format`** is always 1 for now.
- **`id`** is how Lexi knows your pack. A pack with the same `id` replaces the earlier one, so choose it once and keep it. `lexi pack new` makes one from the name of the folder. It can have small letters from a to z, digits and hyphens.
- **`name`** is what Lexi shows. You can change it at any time.

## Rules that are easy to forget

**Spaces matter.** What belongs to something is indented further than it. Lines that belong together start at the same place. Use spaces, not tabs.

**Put a space after `-` and after `:`.** `-rain` is not a word in the list, `- rain` is.

**Some words need quotation marks.** Put them around a word or text

- that starts with `'` `"` `#` `*` `&` `!` `%` `@` `[` `{` `?` or a similar character,
- that has a colon with a space after it,
- that has a `#` with a space before it.

```yaml
words:
  - "'tis pouring"
  - "@ the shore"
  - gale:
      note: "stronger than a breeze: hard to walk against"
```

If the text itself has double quotation marks, put single ones around it: `'the "big" one'`.

**`#` starts a comment.** What follows it is only for you and is not part of the pack:

```yaml
# Still to do: more words for snow
words:
  - rain   # check the spelling of the others
```

The tool finds almost all slips, but not this one: `- C #sharp` becomes the word "C", as the rest looks like a comment. Write `- "C #sharp"`.

## Sharing a pack

Send others the `.lexipack` file. It holds the words and what is in `pack.yaml`, and nothing about you or your computer that you did not write there. Your comments stay in your own files.

If others may use your words, name a `license` in `pack.yaml`, so that they know what they are allowed to do.
