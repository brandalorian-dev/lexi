# ADR-0003: Projects are folders of Markdown files with YAML headers

Status: Accepted, 2026-12-19 (owner)

## Context

A Lexi project holds manuscripts, Compendium entries, research and archived material, and may grow to several novels. The alternatives considered were rich JSON per file, ODT per file, and a single project file (SQLite or zip).

## Decision

A project is an ordinary folder tree. Each text is a `.md` file with a YAML header holding its metadata (title, abstract, keywords, typed links, template fields, per-file style). Order is kept in a `folder.yaml` per folder. The format is described in PROJECT_PLAN section 4.4; the Markdown dialect is fixed by its own record in M1.

## Consequences

- Files stay readable and editable in Obsidian or any text editor, and are easy to back up and compare.
- Formatting is limited to what the dialect can express (see ADR-0007).
- Markdown that Lexi cannot edit (lists, tables, code, images) must be preserved unchanged, never dropped.
- Files may change outside Lexi, so Lexi needs a file watcher and an index it can rebuild at any time.
