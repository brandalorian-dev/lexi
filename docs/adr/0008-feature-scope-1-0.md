# ADR-0008: Feature scope of 1.0

Status: Accepted, 2026-12-19 (owner)

## Context

The project summary lists the core features. The owner answered further questions on 2026-12-19 about linking, the Compendium, the vocabulary viewer, import, export, writing tools and research material.

## Decision

1.0 contains the features in the project summary plus:

- **Linking:** Compendium keywords are underlined automatically in the text; explicit `[[links]]` link any two files; links have a named kind ("member of") and are shown in a graph view, built late in 1.0.
- **Compendium:** each entry type has built-in template fields plus free text; extra fields can be added per entry.
- **Vocabulary:** the owner writes the topical word libraries; Lexi provides the datapack format, a sample pack and an authoring tool. Definitions come from a bundled offline dictionary, whose source is decided in M8.
- **Import:** Markdown and plain text, ODT, DOCX. **Export:** EPUB, ODT, TXT and PDF through built-in presets with options.
- **Writing tools:** spellcheck, project-wide find and replace, snapshots, and a plain word count for the current file in the status bar.
- **Editor:** split view and focus mode; tabs (added by the owner on 2026-12-24).
- **Research viewers:** images, PDFs, and web pages (address plus optional offline snapshot).
- **Information viewer:** anything the Information pane shows can also open full-size in the main pane.

The after-1.0 list is in PROJECT_PLAN section 3.

## Consequences

Features outside this list need the owner's agreement before they enter a milestone.
