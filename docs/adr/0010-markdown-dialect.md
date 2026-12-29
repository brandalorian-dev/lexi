# ADR-0010: The Lexi Markdown dialect

Status: Accepted, 2026-12-21 (proposed by Claude, accepted by the owner; the parser and the alignment marker were chosen by the owner on 2026-12-20)

## Context

Lexi stores every text as a Markdown file with a YAML header (ADR-0003), and the same files may be opened in Obsidian or any text editor. The editor's model (M1_PLAN 3.1) has paragraphs, headings, block quotes, scene breaks and raw blocks, with bold, italic, underline, strikethrough and links. This record fixes how the model is read from and written to Markdown, so that files stay readable elsewhere and Lexi never damages what it cannot edit. It settles the table in PROJECT_PLAN 4.4 and M1_PLAN 3.5.

## Decision

### Reading

Markdown is read with the `pulldown-cmark` crate, which follows CommonMark as Obsidian does, is pure Rust and builds for WebAssembly. It is a parser, not an editor library, so ADR-0004 still holds. Its extensions for strikethrough, wikilinks, tables, footnotes and task lists are switched on, so that those constructs are recognised (and kept as raw blocks) rather than read as ordinary text. Smart punctuation, math and heading attributes stay off: `$` and `{…}` are plain text.

| Markdown | Model |
|---|---|
| Paragraph | Paragraph |
| ATX heading (`#` to `######`) or setext heading (underlined) | Heading of that level |
| Block quote holding only paragraphs | One block-quote block per paragraph |
| Thematic break (`***`, `---`, `___`) | Scene break |
| `**text**` or `__text__`; `<b>`, `<strong>` | Bold |
| `*text*` or `_text_`; `<i>`, `<em>` | Italic |
| `<u>text</u>` | Underline |
| `~~text~~` or `~text~`; `<s>`, `<del>` | Strikethrough |
| `[[Target]]` or `[[Target\|shown text]]` | Link to `Target` over the shown text |
| Line break: backslash or two spaces at the end of a line | `\n` in the block |
| Several source lines of one paragraph (a soft break) | One line: the break becomes a space |
| Backslash escapes and entities (`\*`, `&amp;`) | The characters they stand for |
| A comment line `<!-- center -->`, `<!-- right -->`, `<!-- justify -->` or `<!-- left -->` directly before a paragraph or heading, or as the first line inside a quote paragraph | That block's alignment. Since [ADR-0016](0016-style-per-paragraph.md) and [ADR-0017](0017-font-per-paragraph.md) the comment can hold indents, spacing, font and size too |
| Anything else: lists, code, tables, images and embeds, ordinary `[text](url)` links, footnotes, other HTML, callouts (`> [!note]`), nested quotes, link reference definitions | Raw block |

- A paragraph, heading or quote that contains anything the model cannot hold, such as a code span, an image, an ordinary link, other inline HTML or a footnote reference, becomes a raw block as a whole. Ordinary links get an editable form with links in M4 (Claude's choice): since [ADR-0018](0018-metadata-and-links.md) those to web addresses, from step 6 of M4 on.
- A raw block holds its exact source and is never changed by the engine. Source between recognised blocks that is not blank, such as a link reference definition or an alignment comment that is not followed by a block it can align, is also kept as a raw block, so no text of the file is lost.
- A footnote definition that is indented like code (four spaces or a tab) is one raw block with the definition before it: with other text between them it would read as code. (Added on 2026-12-25, Claude's.)
- **YAML header:** when the file's first line is `---` and a later line is `---` or `...`, everything up to and including that line is the header. It is kept as text and written back exactly; reading its fields belongs to M2 (style) and M3 (the rest).
- **File encoding:** a byte order mark is removed on reading and restored on writing. Lines end in `\n` in the model. A file whose first line ends in `\r\n` is written with `\r\n` again.
- **Any text can be read.** Reading never fails and never panics; an empty file is one empty paragraph.

### Writing

- **Unedited blocks are written exactly as they were read**, with the blank lines around them. Opening and saving a file changes nothing, and editing a paragraph changes only that paragraph. A block counts as unedited when its content equals what was read, so an edit that is undone also restores the original source.
- **Edited and new blocks** are written in Lexi's form:
  - paragraphs as one line, with a line break written as a backslash at the end of the line;
  - headings as `#` to `######`;
  - each block-quote paragraph as `> ` lines;
  - scene breaks as `***`;
  - alignment other than left as a comment line before the block (inside the quote for a quote paragraph);
  - marks as `**`, `*`, `<u>…</u>` and `~~`;
  - links as `[[Target]]` when the shown text equals the target, else `[[Target|shown text]]`.
- Blocks written in Lexi's form are separated by one blank line, and the file ends with one line break.
- **Escaping:** a character that Markdown would read as markup is written with a backslash before it (`\*`, `\_`, `\[`, `\<`, `\~`, `` \` ``, `\\`), and so is a character that would start a heading, quote, list, code block or thematic break at the start of a line.
- **Checked writing:** after writing an edited block, the writer reads it back. If the result differs from the block, for example because bold starts with punctuation in the middle of a word (`a**(x)**b`), which CommonMark does not read as bold, the block is written again with HTML tags for its marks (`<b>`, `<i>`, `<u>`, `<s>`), which need no such rules and which Obsidian also shows.
- **Added after the step 6 review** (Claude's, 2026-12-21):
  - Block-quote paragraphs in a row are written as one quote, with `>` lines between them. When one paragraph of a quote is edited, the others keep their source.
  - The blank text around an edited block is kept when it holds a blank line. Otherwise one blank line is written, because a single line break could join the block to its neighbour (a paragraph turned into a quote takes in the line below it).
  - A raw block that runs to the end of the file, such as an unclosed code fence or HTML comment, gets its closing line (for example `` ``` `` or `-->`) when blocks are written after it, so that they do not become part of it.
  - A file without a YAML header never starts with a `---` line that a later `---` or `...` line would turn into a header: a scene break there is written `***`.
  - On reading, a paragraph with no text (such as `<b></b>`) is a raw block, so that it is kept as written rather than dropped.
- **Saved form** (from M1_PLAN 3.5). The model holds states that Markdown cannot store, because the editor passes through them while the user types. Before an edited block is written:
  - spaces and tabs at the start and end of a text block, and on either side of a line break, are removed, and several line breaks in a row become one. Other spaces, such as the ideographic space that starts a Japanese paragraph, are kept.
  - Empty paragraphs and empty block quotes are dropped (replaced by [ADR-0013](0013-blank-paragraphs.md): they are kept, written `&nbsp;`); an empty heading is kept (`#` alone is a valid heading). A document with nothing left is written as an empty file, after its YAML header if it has one.
  - A link whose target cannot be written in a wikilink (empty, or containing `[`, `]`, `|`, `\` or a line break, or starting or ending with a space) is dropped, keeping its text.
  - Runs are shortened to match.
  - Added in M2 step 10, from fuzzing (Claude's choice): a vertical tab and a form feed count as spaces here, as Markdown takes them for spaces. A link whose target has a backtick or `<` that would start a code span or HTML together with what follows it in the block is dropped, keeping its text; such a link stays wherever the block reads back with it.

### Guarantees

Each guarantee has a property test in `lexi-core`.

1. **Stable:** for any document built from paragraphs, headings, block quotes and scene breaks, writing it and reading the result gives the document's saved form, and writing that again gives the same text.
2. **Settles:** for any input text, reading then writing gives text that reading then writing leaves unchanged. This also holds when every block is written in Lexi's form, as if all had been edited.
3. **No damage:** an unedited block, a raw block, the source between blocks and the YAML header are written back exactly as read.
4. **No crash:** any text is read without a panic.

A fifth property test covers files that were read, edited and saved: reading the saved text gives every unedited block as it was and every edited block in its saved form.

## Consequences

- Files written by Lexi read correctly in Obsidian. Underline and the fallback tags are HTML, which Obsidian shows. The alignment comments are hidden, so outside Lexi every paragraph shows left-aligned.
- Files from elsewhere keep every construct Lexi cannot edit; M2 shows such raw blocks in the editor and moves the caret around them.
- A paragraph with one code span or ordinary link cannot be edited in Lexi until M4. This is rare in fiction, and it is the price of never damaging such content.
- A soft-wrapped paragraph is rewritten as one line once edited. In Chinese or Japanese text, a soft break read as a space adds a space where none was meant; this is re-examined if the owner writes in those languages.
- Whether a deliberately blank paragraph should survive saving is re-examined when the owner writes in the editor (M2). Decided on 2026-12-23: it does ([ADR-0013](0013-blank-paragraphs.md)).
- Two raw blocks that meet when the text between them is deleted can read back as one (two lists become one list), as in any Markdown editor. No text is lost.
- Fuzzing with `cargo-fuzz` (nightly, Linux) is left to M2; guarantee 4 covers arbitrary input on the stable compiler in CI.
