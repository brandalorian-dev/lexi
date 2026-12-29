# ADR-0018: What a file says about itself, and links

Status: Accepted, 2026-12-29 (drafted by Claude from the owner's answers in M4_PLAN section 7, accepted by the owner)

## Context

M4 gives files an abstract, tags, names, fields and relationships, and makes links follow a file that is renamed. ADR-0003 puts such things in the YAML header, and ADR-0010 has `[[links]]` in the text. This record fixes how they are written and how a link names its file. Projects outlive versions of Lexi, and other programs read the same files, so this is hard to change later.

## Decision

### In the header of a file

```yaml
---
names:
  - name: Mara
    kind: given name
  - name: Red
    kind: nickname
    underline: false
keywords:
  - the keeper
tags:
  - needs work
abstract: |-
  Keeps the lighthouse, and a secret
  about the night of the storm.
links:
  - to: "[[The Harbour Guild]]"
    kind: member of
  - to: "[[The lighthouse]]"
fields:
  Role: Protagonist
  Age: 43
---
```

| Entry | On | Meaning |
|---|---|---|
| `abstract` | Every file | Plain text, of several lines if wanted |
| `tags` | Every file | Labels for the cards and, from M5, for searching |
| `links` | Every file in a project | Relationships, and what is assigned to a scene |
| `names` | Entries of the Compendium | Further names of the entry, each with a kind |
| `keywords` | Entries of the Compendium | Other words that lead to the entry |
| `fields` | Entries of the Compendium | What is filled in in the form |

- **An entry** is a Markdown file in one of the fixed folders of the Compendium, at any depth. The folder decides its type (owner's decision), so there is no `type` in the file. If a file leaves the Compendium, its names, keywords and fields stay in it without effect.
- **Tags and keywords** have an entry each. The first plan had one, `keywords`, that meant tags outside the Compendium. A scene's tags would then become keywords when it is moved there. `tags` is also what Obsidian uses, though it does not accept tags with spaces.
- **Only what is filled in is written.** What is emptied is removed, and so is a header with nothing left in it.

### Names

- **The first name** of an entry is that of its file (ADR-0014). It is not repeated in `names`, where it could go out of date. If it has a kind or a switch of its own, these stand in an item without `name`:

```yaml
names:
  - kind: full legal name
    underline: false
```

- **`kind`** is any text. Lexi offers a ready-made list, which the owner provides in step 5, and the kinds used elsewhere in the project. It can be left out.
- **`underline`** says whether the name is underlined in texts. Without it, names are, except those of themes (owner's decision). Keywords always are.

### Links in the header

- **`to`** is a link as in the text. In quotation marks, YAML takes it as text, and Obsidian knows links in its properties in this form. Whether Obsidian also finds them inside such a list has not been tried. Without the brackets it is read too.
- **`kind`** makes it a relationship, named as seen from this file. A link without it is an assignment, such as a character in a scene. The type of the entry says what it is assigned as.
- **Kept once,** in the file where it was made, and shown in both. If both files have it, because another program wrote it, it shows once, and removing it removes both.

### Kinds of relationships

Lexi has a ready-made list (M4_PLAN 3.6). A project's own kinds are in its `lexi.yaml`:

```yaml
relationships:
  - name: mentor of
    other: student of
  - name: rival of
```

- **`other`** is the name for the other side. Without it, both sides have the same.
- **Only own kinds are listed,** so that a project gets what a later Lexi adds to the ready-made ones.
- **A kind that is in neither list** is shown as it is written. The other side shows the same words, and from which file they are.

### In `folder.yaml`

A folder can have `abstract` and `tags` (owner's decision), written as in a file.

### How a link names its file

A target is what stands in `[[…]]` before a `|`.

1. **What follows a `#`** is a place in the file. Lexi goes to the file and keeps the rest as it is.
2. **A name** (`Mara Voss`) means the Markdown file with that name on disk, without `.md`, anywhere in the project. Other files are named with their ending: `[[map.png]]`.
3. **A path** (`Compendium/Settings/Harbour`) counts from the project's folder. If nothing is there, it may be the end of a longer path (`Settings/Harbour`), as Obsidian writes too.
4. **If several files fit,** one directly in the project's folder is meant. If there is none, the link is unclear, and Lexi asks when it is followed.
5. **Upper and lower case** do not count, unless only that tells two files apart.
6. **Nothing outside the project** is a target, and neither are folders or hidden files. `..` leads nowhere.

**Lexi writes** the name alone while it leads to that file, and otherwise the whole path (owner's decision). It adds the ending only where nothing else tells two files apart.

- **When a name comes to be shared** by something done in Lexi, the links to the first file get its path in the same operation. They keep it if the name is no longer shared.
- **The words shown** are the full name of the file: "Who is there?" is `[[Who is there|Who is there?]]`.
- **A file whose name cannot stand in a link,** because another program gave it one with `[`, `]`, `|`, `#`, `^` or `\`, cannot be linked to. Lexi says so and offers to rename it.

### Changing links

- **A link to a file that gets another name or place** changes only within its brackets. The other bytes of the file stay, also in blocks that Lexi cannot edit. Embedded files (`![[map.png]]`) follow too.
- **The words shown stay,** so `[[The storm]]` becomes `[[The gale|The storm]]`. If an entry is renamed with all its references, linked words that are one of its names change too (M4_PLAN 3.4).
- **What is no link:** text in code, in comments, and in entries of the header other than `links`.
- **Ordinary Markdown links to files,** such as `[storm](The%20storm.md)`, do not follow. Lexi never writes them.

### Web addresses

This changes ADR-0010. `[words](address)` in a paragraph, heading or quote becomes a link that can be edited, if the address begins with `http:`, `https:` or `mailto:`. It is written back in the same form, with its title if it has one. All other ordinary links stay blocks that Lexi keeps and does not edit.

### Reading and writing

The rules of ADR-0012 hold for all of this:

- **A change touches only its own entry.** The others keep their bytes and comments. Within a list that is changed, comments between its lines are lost (ADR-0014), but entries Lexi does not know in a link or a name are kept.
- **Checked writing:** the result is read again. If anything else would read differently, nothing is changed and Lexi says so.
- **Everything is text.** `Age: 43` is the text "43". `underline` takes `true` and `false`, also `yes` and `no`; anything else counts as not set.
- **A value of another form than expected,** such as a list in a field, is shown as not editable and kept.
- **A header Lexi cannot read** stays as it is, and everything about it is switched off, with a message. Links in the text still follow.
- **An abstract of several lines** is written as a block (`|-`), or in quotation marks where a block would not keep it exactly.
- **Undo:** in an open file each change is one undo step, like a change of the style.

### `format` stays 1

Lexi 0.1 keeps all these entries. It does not let links follow when it renames a file, but it damages nothing, which is what the number is for (ADR-0014).

## Not chosen

- **A database** for the links. The files would no longer say everything about the project, and other programs would not see it.
- **An identifier in each file** that links lead to. Links would never break, but `[[7f3a9c]]` can be neither read nor typed.
- **Relationships in both files.** Two copies can disagree.
- **`aliases`,** Obsidian's entry for other names. It has no room for the kind of a name. Reading it is a matter for importing a vault (M7).

## Consequences

- `lexi-core` reads and changes these entries and the targets in a text; `lexi-project` finds the files. Export (M6) can use both.
- The code for YAML entries learns three more forms: named texts, text of several lines, and records with entries that Lexi does not know.
- Obsidian shows and edits `abstract`, `tags` and `keywords`. It shows `names`, `links` and `fields` as properties it cannot edit, and keeps them.
- Files renamed in Obsidian: it updates the links in texts by itself. Those in `links` may stay behind, and Lexi then shows them as leading nowhere.
- Property tests and fuzzing cover the entries and the changing of links, as for the style.
