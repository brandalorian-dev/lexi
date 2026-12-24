# ADR-0013: Blank paragraphs are saved

Status: Accepted, 2026-12-23 (the owner decided that blank paragraphs stay after reopening; how they are saved was proposed by Claude and accepted by the owner)

## Context

Markdown has no empty paragraphs: any number of blank lines between two paragraphs means the same as one. So ADR-0010 dropped empty paragraphs and empty block quotes on saving, and left the question open until the owner had written in the editor. The owner has now decided that a blank paragraph must still be there when the file is opened again.

## Decision

### In the file

An empty paragraph is written as a line with `&nbsp;`, the name of the no-break space:

```markdown
The door closed.

&nbsp;

Nobody spoke for a long time.
```

- To Markdown this is an ordinary paragraph that holds one invisible character, so other programs that follow CommonMark show a blank paragraph too.
- On reading, a paragraph that holds only one no-break space is an empty paragraph, whether it is written `&nbsp;` or as the character itself. An unedited one keeps its source, as every block does.
- The same holds for an empty paragraph of a block quote (`> &nbsp;`), and for one with an alignment comment.
- `&nbsp;` typed as text is written `\&nbsp;` and stays text.
- A document that is only one empty paragraph is still written as an empty file.
- Empty headings are unchanged (`#`).

### Which ones

Every blank paragraph that the writer made, also at the start and at the end of the file.

Lexi also adds empty paragraphs by itself, to have a place to write in: above a list, table or scene break that starts the file (Up), after a new scene break or a pasted table, and for an input method. These are not saved until something is done in them, such as typing or Enter. Otherwise going up to the top of a file, or adding a scene break between two paragraphs, would leave blank paragraphs that nobody asked for.

### Other forms considered

| Form | Why not |
|---|---|
| More blank lines | The nicest to read, but other programs show nothing of it and tidying tools remove it. Files from elsewhere with two blank lines between paragraphs would suddenly show blank paragraphs |
| `<br>` on its own line | HTML, not a paragraph: it cannot stand in a block quote next to other paragraphs without turning the quote into a block Lexi cannot edit |
| `<!-- blank -->`, like the alignment comments | Other programs would hide it, so the gap would be gone there |
| The no-break space itself | Cannot be seen in a text editor, and tools that trim spaces at the ends of lines may remove it |

## Consequences

- Replaces the rule of ADR-0010 that empty paragraphs and empty block quotes are dropped. Its guarantees are the same, with this saved form, and their property tests and fuzz targets now cover blank paragraphs.
- Pressing Enter at the end of a chapter and stopping there leaves a blank paragraph at the end of the file.
- A paragraph from elsewhere that holds only a no-break space now shows as an empty paragraph.
- What blank paragraphs become in exported files is settled in M6.
- Space between all paragraphs still comes from the file's style (ADR-0012).
