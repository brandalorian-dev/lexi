# ADR-0017: Font and size of a paragraph

Status: Accepted, 2026-12-28 (asked for by the owner, drafted by Claude, accepted by the owner)

## Context

ADR-0016 gave paragraphs their own indents and spacing, and left font and size to the whole file. Trying it out showed that this is not enough: a typed letter, a telegram, a sign or a newspaper cutting is often set in another font. Another font can look bigger or smaller than the one around it at the same size, so the size belongs to it.

## Decision

This adds to ADR-0016. What that record says about settings holds for these two as well, unless it is said here.

### Settings

| Setting | Meaning | Allowed |
|---|---|---|
| `font` | A font family, by name | Any name of up to 200 characters, without `;` or two dashes in a row |
| `size` | Size of the text | 6 to 72pt |

- **They apply to** paragraphs and block quotes, always as a whole. Headings keep the look the file gives them.
- **What is not set** comes from the file, then the project, then Lexi's defaults.
- **The line spacing goes with the size,** as it is a multiple of it. The indents and the space after the paragraph do not change with the size.
- **A semicolon or two dashes** would end the setting or the comment too early. A family with one of them in its name can still be the font of the whole file.

### In the file

In the same comment, before the other settings:

```markdown
<!-- font: Courier New; size: 11pt; left-indent: 0.5in; right-indent: 0.5in -->
ARRIVING TUESDAY STOP KEEP THE LAMP LIT STOP
```

- The name is written as it is, without quotation marks.
- **Lexi versions before this one** show such a comment as a block they cannot edit, and keep it.

### In the editor

- **The Style panel** shows Font and Size for **Selected paragraphs** too. Where the paragraphs differ, the field says "Mixed".
- **A value that is the file's anyway** is not kept. If the whole file gets another font later, the paragraph then goes along.
- **"Use the file's style"** takes these two back with the others.
- **A font the system lacks** is shown in Gelasio, and the panel says so. The name stays in the file.
- **Copying inside Lexi** takes both along, and other programs get them too. Pasting from other programs leaves them out.

### Export

- **PDF and ODT** use both as they are.
- **EPUB** gets the size in relation to the file's, so that it grows and shrinks with the reader's own setting. It gets the font by name only: the font itself may not always be given away, so an e-reader without it shows its own.

## Not chosen

- **Font and size for single words.** That would need marks in the middle of the text, which Markdown does not have and other programs would show. A whole paragraph covers the cases above.
- **Only the font.** The size would have to be changed for the whole file to make a passage fit.
- **Named styles** such as "Letter": still possible later, as ADR-0016 says.

## Consequences

- Built as a step of its own, M3 step 15, after the Windows checks of step 14.
- The engine keeps a name with a paragraph, no longer only numbers. The time budgets are measured again with it.
- The property tests and fuzz targets of ADR-0016 cover the two settings, with names of all kinds.
- A file can look different on a computer without the font, now also in single passages.
