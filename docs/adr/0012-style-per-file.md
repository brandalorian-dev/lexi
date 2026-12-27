# ADR-0012: The style of a file

Status: Accepted, 2026-12-22 (drafted by Claude; accepted by the owner with the default indent of 0.2in, the choice of unit and the ebook rules)

## Context

ADR-0007 sets font, size, first-line indent and line spacing per file, and ADR-0003 puts them under `style` in the file's YAML header. ADR-0010 keeps that header as text and writes it back exactly. Other programs, Obsidian among them, write to the same header, so changing a style must not disturb anything else in it. This record fixes the settings, how they are written, and how Lexi reads and changes the header (M2_PLAN 3.5).

## Decision

### Settings

```yaml
---
title: The storm
style:
  font: Georgia
  size: 12pt
  indent: 0.2in
  line-spacing: 1.25
  paragraph-spacing: 0pt
---
```

| Setting | Meaning | Allowed | Default |
|---|---|---|---|
| `font` | A font family, by name | Any name | Georgia |
| `size` | Size of the text | 6 to 72pt | 12pt |
| `indent` | First-line indent | 0 to 2in | 0.2in |
| `line-spacing` | A multiple of single spacing, where single is 1.2 times the size | 1 to 3 | 1.25 |
| `paragraph-spacing` | Space after each paragraph | 0 to 72pt | 0pt |

- **`paragraph-spacing` is new** compared with ADR-0007. Saving drops empty paragraphs because spacing is meant to come from the style, so the style needs it. (Since [ADR-0013](0013-blank-paragraphs.md) they are saved; the setting stays, for space between all paragraphs.)
- **The defaults look like a novel:** an indent and no space between paragraphs. 0.2in (5mm) is what Amazon's ebook guide for Word tells Kindle authors to set, and it is close to a round number in both systems of units. Until now the page has shown no indent and about 7pt of space. The line spacing stays as it is today.
- **Single spacing is a fixed 1.2 times the size,** not the font's own line height, so that a file has the same line spacing with a substitute font, on both systems and in exported files.
- **Units in the file:** lengths are read in `pt`, `in`, `cm` or `mm`; a bare number is in points. The indent is written in the unit it was typed in, size and paragraph spacing in points.
- **Units on screen:** the indent is shown in inches or centimetres, by a choice kept with the app's settings. It starts from the system's language and region: inches for the United States, Liberia and Myanmar, centimetres elsewhere. Changing it never changes a file.

### What the style applies to

- **Indent:** paragraphs aligned left or justified. Headings, block quotes and centred or right-aligned paragraphs have none.
- **The first paragraph** of the file, and one directly after a heading or a scene break, is not indented, as in printed novels. This is a fixed rule, not a setting.
- **Headings** use the file's font and scale with its size: 1.5, 1.25, 1.125, 1, 0.92 and 0.83 times for levels 1 to 6, which is what the page shows today at 12pt.

### Reading

- The header is read with **`saphyr-parser`** (MIT or Apache-2.0): YAML 1.2, pure Rust, released in November 2026. It reports where each entry stands in the text, which the writing below needs. Tried for this record, it builds for WebAssembly at about 160 KB before compression, does not expand aliases, and returns an error rather than crashing on input nested 100,000 levels deep.
- The usual choice, `serde_yaml`, is no longer maintained, and like the other `serde` readers it gives values without their place in the text.
- **A value Lexi cannot use** (an unknown unit, a size out of range) is shown as the default, with a message in the style panel. It stays in the file until the owner changes that setting. Unknown entries under `style` are kept.
- **A header Lexi cannot read safely** leaves the file editable and the header untouched, but the style controls are off, with a message. This covers invalid YAML (`title: The storm: part 1` is invalid, because of the second colon), a header that is not a list of entries, two `style` entries, and a `style` that is not a list of settings.

### Writing

- **No change, no difference:** a header is written back exactly as read unless a setting was changed. A file without `style` uses the defaults and gets no header.
- **A changed setting** changes only its own value. Everything else keeps its bytes, comments and order included. If `style` is written in another form, such as `{font: Georgia}`, that entry alone is rewritten in the form above.
- **A setting put back to its default** is removed from the file. So is `style` when nothing is left in it, and the header when nothing is left in that.
- **With a project style** (M3 step 9), "default" here means what the file would have without the setting: the project's value, or Lexi's where the project has none. The project's settings are under `style` in its `lexi.yaml`, read and written by the same rules.
- **A new header** is written at the top of the file, followed by a blank line. In an existing header, `style` is added at the end.
- **Checked writing,** as in ADR-0010: the new header is read again before it is used. If the style is not the one intended, or any other entry differs, the header stays as it was and Lexi says so.
- **Undo:** the style belongs to the document in the engine, so a change is one undo step, like formatting.

### Fonts

- **Gelasio** is shipped with the app, in regular and italic, each covering all weights up to bold (about 340 KB together, SIL Open Font License, whose text ships with it). It covers Latin and Vietnamese. Other scripts fall back to the system's fonts.
- **The font list** holds the families installed on the system plus Gelasio, read by the backend with the `fontdb` crate (MIT). In WSL this took 63 ms for 47 font files.
- **A font the system lacks** is shown in Gelasio, and the style panel says so. The name stays in the file, so the text looks right again on a computer that has the font.

### Export

Decided here because it follows from the settings; built in M6.

- **EPUB:** the indent is written in ems of the file's text size (0.2in at 12pt is 1.2em), so that it scales with the reader's text size. Paragraph spacing is written the same way. Text size and line spacing are left to the reader's own settings, as Amazon asks.
- **PDF and ODT** use all five settings as they are.

## Consequences

- `lexi-core` gains a dependency and owns reading and changing the style, so export (M6) uses the same code.
- Files without a `style` look different after this step: indented, with no space between paragraphs. Their contents do not change.
- Obsidian shows `style` as a property it cannot edit in its property view, and keeps it.
- A default changed later changes how every file without that setting looks. Project-wide defaults (since M3 step 9) come between the file and these defaults.
- Whether indent and spacing are also needed per paragraph was left open here. Decided on 2026-12-27: they are ([ADR-0016](0016-style-per-paragraph.md)).
