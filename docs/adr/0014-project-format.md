# ADR-0014: The project format

Status: Accepted, 2026-12-24 (drafted by Claude, accepted by the owner; one name per file and the order in the Compendium and Research were decided by the owner the same day)

## Context

ADR-0003 makes a project an ordinary folder of Markdown files, with the order in a `folder.yaml` per folder. This record fixes the details that Lexi and other programs must agree on: which files there are, what is in them, how files are named, and what Lexi does when something is missing or damaged (M3_PLAN 3.1). Projects outlive versions of Lexi, so changes after 0.1 must keep old projects working.

## Decision

### Folders

```
My Series/
  lexi.yaml                 makes the folder a project
  Publications/             each folder directly in it is a manuscript
    Book One/
      folder.yaml           the order in this folder
      Chapter 1.md
      Part Two/             folders in a manuscript, as deep as wanted
  Compendium/
    Settings/  Characters/Major/  Characters/Minor/  Organizations/  Systems/  Themes/
  Research/
  Archive/
  .lexi/                    Lexi's own data (snapshots in M5, the index in M4)
```

- **Fixed folders:** `Publications`, `Compendium`, `Research`, `Archive` and the named folders of the Compendium. They are always shown, first and in this order, and Lexi does not rename, move or delete them. One that is missing on disk is shown as empty and made when something is put in it.
- **Everything else is free:** other files and folders may stand anywhere, also next to the four at the top.
- **Not shown:** names that start with a dot, files marked hidden on Windows, `lexi.yaml` at the top and `folder.yaml` everywhere.
- **Links** to files are shown as files. Links to folders are shown but not followed, so a link cannot make an endless tree. This holds for a fixed folder that is a link too.
- **A fixed folder** is also known in other upper or lower case, such as `publications`. If a file has taken its name, the folder is left out.

### `lexi.yaml`

```yaml
format: 1
name: My Series
```

- **`format`** is the version of this format. It goes up only when an older Lexi would damage or misread the project. Lexi does not open a project with a higher number than it knows.
- **`name`** is the full name of the project. Without it, the name of the folder counts.
- **`style`**, with the settings of ADR-0012, is the project's default style. It comes between a file's own style and Lexi's defaults. Lexi writes it from M3 step 9 on.
- M4 adds the kinds of relationships.

### `folder.yaml`

```yaml
title: "Part 1: The storm"
order:
  - Chapter 1.md
  - Who is there.md
  - Interlude
```

- **`order`** lists files and folders by their name on disk, with the ending.
  - A listed name that is not there is skipped. A file that is not listed comes after the listed ones, folders first, then by name. So a file from another program always shows, and an out-of-date list hides nothing.
  - By name means as a reader expects: "Chapter 2" before "Chapter 10", without regard to case.
  - In `Publications` and below, the user always decides the order. Elsewhere a folder is sorted by name for as long as it has no `order`.
- **`title`** is the full name of the folder, where that cannot be its name on disk (see below).
- **In `Archive`**, `archived` records where each item came from. Restore uses it (M3 step 2):

```yaml
archived:
  - name: The storm.md
    from: Publications/Book One
    after: Chapter 1.md
```

  `after` is missing for an item that was first, and where names decide the order. `was` is the old name of an item that Lexi gave a number in the Archive, because its name was taken there (added in M3 step 2). Restore gives it back. A name that the user chooses in the Archive replaces it.

### Names

A file or folder has one name (owner's decision). On disk it is the file name; Markdown files are shown without `.md`.

- **Names that cannot be on disk:** Lexi uses the nearest name that can, and keeps the full one as `title`, in the file's YAML header or the folder's `folder.yaml`. So "Who is there?" becomes `Who is there.md` with `title: "Who is there?"`.
- **When a title counts:** only if it is not blank and leads to exactly the name on disk by the rules below. A title that does not was written by another program for its own use, or the file was renamed outside Lexi. Then the name on disk is shown, and Lexi leaves the title alone.
- **Changed characters,** on both systems, so that a project can move between them:

| In the name | On disk |
|---|---|
| `:` | ` - ` |
| `/` `\` `\|` | `-` |
| `"` | `'` |
| `<` `>` `[` `]` | `(` and `)` |
| `?` `*` `#` `^` | left out |
| Line breaks, tabs, several spaces | one space |
| Dots, spaces and hyphens at either end | left out |
| Names Windows keeps for devices, such as `CON`, and Lexi's own `lexi.yaml` and `folder.yaml` | `_CON` |
| Longer than 200 bytes | cut |

- `#`, `^`, `[`, `]` and `|` are allowed on disk, but have a meaning in a link (`[[File#Heading]]`), so a file with one could not be linked to in M4. Obsidian does not allow them either.
- **Existing files keep their names,** whatever is in them. The rules apply only to names given in Lexi.
- **Upper and lower case:** two names that differ only in case count as the same, because Windows cannot hold both.

### Reading and writing

- **Lexi changes only its own entries** in the two files. Other entries, comments (except between the lines of a list it writes), the line ends and the byte order mark stay, by the same code and the same check of the result as for the style (ADR-0012).
- **A file that cannot be read** never stops the project. With a damaged `lexi.yaml` it opens under the name of its folder; with a damaged `folder.yaml` that folder is sorted by name. Lexi says so and does not write to that file.
- **An entry with the value `null` or `~`** counts as one without a value.
- **All writes** go through the safe replacement and the check for changes by other programs (M2_PLAN 3.2).
- **A new project** gets its `lexi.yaml` last. If making it fails, what was made is taken away again.

## Consequences

- A project can be copied, synced and kept under version control like any folder. Nothing in it depends on the computer; what belongs to one computer, such as open tabs, is kept outside it.
- Two sync conflicts in `folder.yaml` cost at most the order, never a file.
- Folder order is kept only in Lexi: Obsidian and file managers show files by name.
- Links by name (M4) can rely on the name on disk being the name the user sees, or its nearest form.
- Files whose names are not Unicode text (possible on Linux) cannot be shown. Lexi says that the folder has some.
