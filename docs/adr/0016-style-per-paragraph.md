# ADR-0016: The style of a paragraph

Status: Accepted, 2026-12-27 (drafted by Claude, accepted by the owner; built after version 0.1, as step 13 of M3)

## Context

ADR-0007 and ADR-0012 set indent and line spacing per file, and only the alignment per paragraph, until the owner had written a chapter. Letters, poems and similar passages turned out to need their own. A letter is set in from the margins, often with closer lines. A poem has no first-line indent, and a verse too long for the line continues further in.

Indent and line spacing as they are now would not be enough for that: the only indent is the one of the first line. This record says which settings a paragraph gets, and how they are kept in the file.

## Decision

### Settings

Each is optional. What a paragraph does not set comes from the file, then the project, then Lexi's defaults (ADR-0012).

| Setting | Meaning | Allowed |
|---|---|---|
| `indent` | First-line indent. Below zero, the first line starts further out than the others | -2 to 2in |
| `left-indent` | Sets the whole paragraph in from the left | 0 to 4in |
| `right-indent` | The same from the right | 0 to 4in |
| `line-spacing` | As in ADR-0012 | 1 to 3 |
| `paragraph-spacing` | Space after the paragraph | 0 to 72pt |

- `left-indent` and `right-indent` are new, and only for paragraphs. `paragraph-spacing` is there so that a letter can be set off from the text around it.
- **They apply to** paragraphs and block quotes. Headings keep the look the file gives them. For a block quote the indents are added to its own.
- **An `indent` set on a paragraph always counts,** also after a heading or a scene break and in a centred paragraph, where the file's indent does not.
- **Font and size** stay per file. (Changed on 2026-12-28: a paragraph can have its own, [ADR-0017](0017-font-per-paragraph.md).)

### In the file

In the comment that holds the alignment today (ADR-0010), with the settings separated by semicolons:

```markdown
<!-- left-indent: 0.5in; right-indent: 0.5in; line-spacing: 1 -->
My dear Anna, the harbour is frozen.

<!-- center; indent: 0in -->
The sea gives back what it is given
```

- Names, units and ranges are those of ADR-0012. Lexi writes the alignment first, then the settings in the order of the table.
- **A comment in which anything is unknown or out of range** is not a style. It stays in the file as a raw block, like every other comment.
- Files without such settings are read and written as before. Other programs hide the comments.
- **Lexi 0.1** shows such a comment as a block it cannot edit, and keeps it. No text is lost, but the paragraph has the file's look there.

### In the editor

- **The Style panel** gets a third choice, **Selected paragraphs**, next to This file and Whole project. A field in which the selected paragraphs differ is empty. A button puts them back to the file's style.
- **Enter** gives the new paragraph the settings of the one before, as with the alignment. Lines of a verse can also be broken with Shift+Enter inside one paragraph.
- **Turning a paragraph into a heading** drops its settings; undo brings them back.
- **Each change is one undo step.**
- **Copying inside Lexi** takes the settings along, and other programs get them as far as they read them. Pasting from other programs leaves them out, as text from Word or a web page would bring settings the writer never chose.

### Export

As in ADR-0012: EPUB gets the indents and the space after in ems, and leaves line spacing to the reader's settings; PDF and ODT get everything.

## Not chosen

- **Named styles** such as "Letter" or "Poem", set up once for the project. Changing all letters of a novel at once would be easier, but they need a place to be made and managed. They can be added later in the same comment, with a name instead of values.
- **Only the two settings of the original question.** The first-line indent and line spacing alone cannot set a letter in from the margins.

## Consequences

- The property tests of ADR-0010 (stable, settles, no damage) and the fuzz targets cover the new comments.
- A passage of many paragraphs has a comment before each one, which shows when the file is read in a plain text editor.
- Export and import (M6, M7) carry five more settings per paragraph.
