# ADR-0019: Profiles, moments and the name of the Compendium

Status: Accepted, 2026-12-29 (drafted by Claude from the owner's answers in `docs/profiles` and M4_PLAN section 7, accepted by the owner)

## Context

[ADR-0018](0018-metadata-and-links.md) fixes how an entry of the Compendium keeps its names, fields and relationships. The profiles that the owner has decided since ([character.md](../profiles/character.md) and the others in that folder) need more: groups that repeat, such as outfits; a history by moments; notes on relationships; and own kinds of names. The owner also wants to choose the name of the Compendium folder for each project, and folders of their own for places and periods.

No published version of Lexi writes the format of ADR-0018 yet. Later, every change would meet files that people already have.

## Decision

### Groups in the fields

A field can hold a list of groups instead of a text. Each group has fields of its own:

```yaml
fields:
  Role: The protagonist
  Outfits:
    - Name: Dress uniform
      Head: Cap with a silver badge
    - Name: Work clothes
      Torso: Oilskin coat
```

- **The form says which fields are groups:** Outfits, Landmarks, Events, Ranks and positions, Rules, Motifs. Any other list stays as it is and cannot be edited, as before.
- **Within a group** there are only texts. Entries Lexi does not know are kept.
- **If a field of groups holds a text,** or the other way round, it shows as it is, and Lexi does not convert it.

### History

What was different earlier in the story has an entry of its own in the header:

```yaml
history:
  - until: Book 1
    note: She married Jon Hale and left the lighthouse.
    fields:
      Age: 24
      Occupation: Lighthouse keeper
      Secret:
```

- **`until`** names a moment. What stands under it held up to and including that moment.
- **`note`** says what happened.
- **`fields`** has only what was different then. An empty value means that there was nothing yet: until Book 1 she had no secret.
- **`fields` in the header is always the current status.** Other programs see it without knowing about moments.
- **Groups have no history.** An outfit says itself when it is worn.
- **It is not under `fields`,** so that a writer can still have a field called History.

### Names and relationships in time

An item in `names` and in `links` can have `until`, `after` or both. A link can also have a `note`:

```yaml
names:
  - kind: full name
    after: Book 1
  - name: Mara Voss
    kind: full name
    until: Book 1
links:
  - to: "[[Harbor Guard]]"
    kind: member of
    until: Book 1
    note: Left after the storm
```

- **`after`** is the moment after which it holds. Without it, it always did; without `until`, it still does. Two nicknames can so hold at the same time, while a new family name takes the place of the old one.
- **All names are found in texts,** also those that no longer hold.

### Moments

The project lists its moments in `lexi.yaml`, in the order of the story:

```yaml
moments:
  - Before the war
  - Book 1
  - Book 2
```

- **A tag** in a scene or in the `folder.yaml` of a folder that is the name of a moment says when it takes place (owner's idea). The scene goes before its folder, and an inner folder before an outer one. With several such tags in one place, the first counts. Without any, it is now.
- **What held at a moment:** for a field, the value from the history whose `until` is that moment or the next one after it that has the field; otherwise the current value. For a name or a relationship, whether the moment lies after `after` and not after `until`.
- **`Earlier`** is always there, before all others, and is not listed.
- **A moment that is not in the list,** for example from another program, shows in the history, and Lexi offers to add it. Until then it does not count for what held when.
- **Upper and lower case** do not count.

### Own kinds of names

```yaml
name_kinds:
  - name: guild rank
    use: in front
    for: characters
  - name: house name
    pattern: "{given name} of House {family name}"
    for: characters
```

- **`use`** is `in front` or `behind`, for titles that are found only together with a name. Without it the name stands alone, and so does a kind that is not listed.
- **`pattern`** builds the name from others. A part that is missing is left out with its space. A pattern cannot contain a kind that has a pattern itself.
- **`for`** is the type of entry it is offered for: `characters`, `settings`, `organizations`, `systems` or `themes`. Without it, for all.
- **Built names are written into the file** as text, like all others.

### Folders of the Compendium

This changes the fixed folders of [ADR-0014](0014-project-format.md).

- **`Settings` has two fixed folders,** `Places` and `Periods` (owner's decision). What is directly in `Settings` counts as a place.
- **The Compendium can have another name** in each project (owner's decision), in `lexi.yaml`:

```yaml
compendium: Lore
```

- **It is the name of the folder on disk.** Without the entry it is `Compendium`. Lexi offers World-Building, Lore, Codex and Index, and takes any other name that can be a folder's. The names of the other fixed folders are refused, and so is one that something else in the project's folder has.
- **Changing it in Lexi** renames the folder, and the links with its path follow, also in open files. So do the places in `Archive` that items came from. It is one operation that can be undone, and if it is stopped halfway, Lexi finishes it when the project is opened again.
- **If another program renames the folder,** Lexi shows an empty Compendium, as for any fixed folder that is missing. The new name can then be chosen in the settings: if the Compendium is empty or missing, Lexi takes the folder that has the name already.
- **The names of the folders in it** stay fixed, because they are the types of the entries.

### `format` stays 1

Lexi 0.1 keeps all of this in the files. It shows a renamed Compendium as an ordinary folder, next to an empty one called Compendium. It damages nothing, which is what the number is for (ADR-0014).

## Not chosen

- **A file for each part of the story.** Links and names would fit several files, and what never changes would be kept several times.
- **Several values in each field.** Other programs could no longer read a simple field.
- **Fields with numbers** (`Outfit 1 head`) instead of groups. Removing one leaves a gap, and the file is hard to read.
- **Only `until`, without `after`.** Lexi would have to guess whether a second name replaces the first.
- **Only showing another name for the Compendium,** with the folder left as it is. Lexi and other programs would then use two names for one thing.

## Consequences

- `lexi-core` learns records within records, and entries for `history`, `until`, `after` and `note`. Property tests and fuzzing cover them, as for ADR-0018.
- The type of an entry (`Group::of`) and the fixed folders depend on the project from now on, and no longer only on the path.
- Renaming a moment touches many files. It is one operation that can be undone, like renaming an entry.
- Obsidian shows `history` and groups as properties it cannot edit, and keeps them.
