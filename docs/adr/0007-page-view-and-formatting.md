# ADR-0007: Continuous page view and manuscript-essential formatting

Status: Accepted, 2026-12-19 (owner)

## Context

Word offers a paginated print layout and almost unlimited formatting. Both are expensive to build, and full formatting cannot be stored in Markdown (ADR-0003).

## Decision

- The editor shows a continuous, paper-width column styled like a page, without page breaks. Pages exist only in exported files.
- Formatting in 1.0: bold, italic, underline, strikethrough, headings, block quotes, scene breaks and paragraph alignment.
- Font, size, first-line indent and line spacing are set per file (default Georgia 12pt). Whether indent and spacing also need per-paragraph control is re-evaluated after the owner has written in the editor (M2).

## Consequences

- Georgia is not available on Linux and may not be bundled, so Lexi bundles Gelasio, which has the same metrics, as the fallback.
- An on-screen paginated view, lists, tables, inline images and footnotes are after 1.0.
