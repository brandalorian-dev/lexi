# Lexi project plan

Status: reviewed by the owner on 2026-12-19, with the open questions answered (section 10). Source: [PROJECT_SUMMARY.md](../PROJECT_SUMMARY.md) plus the owner's answers of 2026-12-19.

## 1. Goal

Lexi is a free, open-source desktop word processor for substantial creative writing projects: a series of novels or a collection of related works that share characters, settings and research. It combines a Word-like editor, Scrivener-like manuscripts built from small reorderable files, and Obsidian-like links between pieces of information. It is single-user and runs locally, never in a browser.

## 2. Owner decisions (2026-12-19)

| Topic | Decision |
|---|---|
| Platforms | Windows and Linux, both tested and released from the first version. macOS was descoped (no Mac is available for testing) |
| Storage | Markdown files with a YAML header, in an ordinary folder tree |
| Page view | Continuous page-like column; pages exist only in exported files |
| Formatting in 1.0 | Manuscript essentials: bold, italic, underline, strikethrough, headings, block quotes, scene breaks, paragraph alignment, first-line indent, line spacing; font and size per file (default Georgia 12pt) |
| Editor | Custom engine in Rust, no third-party editor library. Rust owns the document; the webview draws it |
| Shell and UI | Tauri 2 with Svelte 5 + TypeScript |
| License | Apache-2.0 |
| Repository | Public on GitHub from the start; `docs/standards/` is git-ignored and fetched by a script |
| Keyword links | Automatic underlines for Compendium keywords, plus explicit `[[links]]` |
| Compendium entries | Built-in template fields per type plus free text; extra fields per entry |
| Name of the Compendium | Can be chosen for each project, and is also the name of the folder on disk: Compendium (at first), World-Building, Lore, Codex, Index or an own name (added 2026-12-29; [M4_PLAN](M4_PLAN.md) 3.6) |
| Relationships | Typed (for example "member of") and shown in a graph view; in 1.0, built late |
| Dictionary | Bundled offline definitions |
| Word libraries | The owner writes them. Lexi provides the format, a sample pack and the authoring tool |
| Import | Markdown and plain text, ODT, DOCX |
| Export | EPUB, ODT, TXT, PDF through built-in presets with options |
| Writing tools | Spellcheck, project-wide find and replace, snapshots, a plain word count for the current file in the status bar |
| Editor extras | Split view, focus mode, tabs (added 2026-12-24) |
| Research viewers | Images, PDFs, web pages (link plus optional offline snapshot) |

## 3. Scope

**In 1.0:** everything in the summary and the table above.

**After 1.0:** macOS support; word-count targets and statistics; comments and inline notes; footnotes; editable lists, tables and inline images; an on-screen paginated view; audio and video in Research; Scrivener import; online dictionary providers; user-defined Compendium templates and entry types; auto-update; a translated interface.

**Not planned:** collaboration, cloud sync, running in a browser, reuse of LibreOffice code.

## 4. Architecture

### 4.1 Overview

```
Tauri 2 window (WebView2 on Windows / WebKitGTK on Linux)
  Svelte 5 UI: explorer, outline cards, information pane, graph, dialogs
  Editor view (TypeScript): draws blocks as page elements, forwards input
  lexi-core compiled to WebAssembly: the open documents, edits, undo
        |  Tauri commands (save, open, index queries, compile)
Tauri backend (native Rust)
  lexi-project: folder format, ordering, index, file watcher, snapshots, search
  lexi-export / lexi-import / lexi-vocab
  lexi-core (the same crate, native): Markdown, keyword matching, compile input
```

The engine runs as WebAssembly inside the window so that a keystroke never waits on a call to the backend. The same crate is built natively for export, import, indexing and tests, so there is one implementation of the document model and of Markdown.

### 4.2 Editor engine (`lexi-core`, pure Rust, no file or network access)

- **Document model:** a list of blocks (paragraph, heading, block quote, scene break, raw block), each with inline runs carrying marks (bold, italic, underline, strikethrough, link).
- **Edits:** every change is a transaction of invertible steps (insert, delete, set mark, split or join block, set block attribute). Undo and redo replay inverted transactions, grouped by typing bursts.
- **Markdown:** parse and serialize the Lexi dialect below. A construct the editor cannot edit (list, table, code block, image) is kept as a raw block and written back unchanged, so files edited in Obsidian or imported from elsewhere are never damaged.
- **Also here:** keyword matching (Aho-Corasick over all Compendium keywords), word counting, in-file search.

### 4.3 Editor view (TypeScript, thin)

Draws each block as a page element and lets the webview do font shaping, line breaking, input methods and screen-reader support. Proposed input approach: an editable host element whose `beforeinput` events are intercepted and applied through the engine, with the engine as the only source of truth. The native caret is hidden and Lexi draws its own vertical bar with the slow idle flash. The `EditContext` API is not used because WebKitGTK does not have it. The M1 gate confirmed this approach on both systems ([ADR-0011](../adr/0011-input-approach.md)).

### 4.4 Project format on disk

```
My Series/
  lexi.yaml                      project name, format version, relationship kinds
  Publications/<Manuscript>/     scenes and chapters as .md, folder.yaml holds the order
  Compendium/{Settings, Characters/Major, Characters/Minor, Characters/Referenced, Organizations, Systems, Themes}/
  Research/                      notes, images, PDFs, web page entries
  Archive/                       archived files, with their original location recorded
  .lexi/snapshots/               named versions of files (kept)
  .lexi/cache/                   index cache (disposable)
```

- **YAML header per file:** `title`, `type`, `abstract`, `keywords`, `links` (target and kind), `fields` (template fields), `style` (font, size, indent, line spacing).
- **Order** lives in a `folder.yaml` per folder, so file names stay stable when the narrative is reordered. The Explorer and the Outline viewer both edit this one list.
- **Links** are stored by project-relative path and rewritten by Lexi on rename or move. A relationship is stored once and shown from both ends; each kind has an inverse name ("member of" / "has member") defined in `lexi.yaml`.
- **Keywords** on a Compendium entry are the words that trigger automatic links. On other files they act as tags for filtering and search (Claude's reading of the summary).
- **Safety:** autosave with atomic writes, crash recovery, and a file watcher that reloads files changed outside Lexi. Delete sends files to the system recycle bin.

**Lexi Markdown dialect (proposed, fixed by a decision record in M1):**

| Formatting | On disk |
|---|---|
| Bold, italic, strikethrough | `**text**`, `*text*`, `~~text~~` |
| Underline | `<u>text</u>` (Obsidian shows it correctly) |
| Headings, block quote, scene break | `#`, `>`, `***` |
| Paragraph alignment | A short attribute line after the paragraph, for example `{.center}` |
| Font, size, first-line indent, line spacing | Per file, in the YAML header `style`. Whether indent and spacing also need per-paragraph control is re-evaluated during testing |
| Explicit link | `[[File Name]]` or `[[File Name\|shown text]]` |

### 4.5 Other components

| Component | Approach |
|---|---|
| Export | Manuscript → one compiled document → four writers. TXT: direct. ODT and EPUB 3.3: zip plus XML written with `quick-xml`. PDF: Typst used as a Rust library, with fonts embedded |
| Import | Markdown/plain text (file, folder, Obsidian vault); ODT and DOCX read from their zip and XML, optionally split at headings, keeping the essentials |
| Spellcheck | Hunspell-format dictionaries read by a pure-Rust checker, with a per-project word list; Lexi draws its own underlines so both systems behave the same |
| Vocabulary | Datapacks: hand-written YAML topic trees, validated and bundled by the authoring tool (`lexi pack`). Lexi only reads packs |
| Dictionary | A bundled offline dictionary shipped as a replaceable datapack. The source (Open English WordNet or a Wiktionary extract) is decided in M8 |
| Research viewers | Images through Tauri's asset protocol scoped to the project; PDFs with pdf.js; web pages in a separate isolated webview with no access to Lexi's commands; offline snapshots as single-file HTML with scripts disabled |
| Graph view | Force-directed graph on a canvas; library chosen in M9 |
| Fonts | Georgia is on Windows but not Linux and may not be bundled. Lexi bundles Gelasio (open license, same metrics as Georgia) as the fallback for the editor and PDF export |
| Network | None, except when the owner opens a saved web page in Research. No telemetry |

### 4.6 Repository layout

```
lexi/
  CLAUDE.md, LICENSE, README.md, Cargo.toml (workspace)
  crates/lexi-core, lexi-wasm, lexi-project, lexi-export, lexi-import, lexi-vocab, lexi-cli
  app/src-tauri/        Tauri shell, commands, capabilities
  app/src/              Svelte UI; app/src/lib/editor/ is the editor view
  docs/plans/, docs/adr/, docs/standards/ (git-ignored)
  scripts/fetch-standards   downloads the ODF 1.4 and EPUB 3.3 documents
  tests/fixtures/       sample projects and documents
```

## 5. Milestones

Each milestone starts with its own `docs/plans/M<n>_PLAN.md` and ends with a tagged pre-release for Windows and Linux from M3 onward. The first, 0.1, is for Linux only (owner's decision, 2026-12-24); from 0.1.1 on there is one for Windows too (owner's decision, 2026-12-28). Until the installers of M10, a pre-release is the plain, unsigned app as CI builds it (Claude's choice, following the owner's decision to defer installers and signing).

**Progress:** M0 done on 2026-12-19 ([M0_PLAN](M0_PLAN.md), pull requests #1–#6). M1 done on 2026-12-21 ([M1_PLAN](M1_PLAN.md), pull requests #7–#15): the input gate passed on both systems and [ADR-0011](../adr/0011-input-approach.md) fixes the input approach. M2 closed by the owner on 2026-12-24 ([M2_PLAN](M2_PLAN.md), pull requests #16–#27): the checks by hand in WSL and the budgets passed. The owner's chapter was still to come and is carried over to M3. M3 planned on 2026-12-24 ([M3_PLAN](M3_PLAN.md)); after its step 4 the pack format and `lexi pack` of M8 were pulled ahead (owner's decision, 2026-12-24; [M8_PLAN](M8_PLAN.md)). Version 0.1 was published for Linux on 2026-12-27 (#49), when M3's checks by hand in WSL and on Ubuntu had passed. Three steps of M3 came after it, all done on 2026-12-28 (#50, #52, #53): the style per paragraph, the checks by hand on Windows, and the font and size per paragraph. The owner closed M3 that day ([M3_PLAN](M3_PLAN.md), pull requests #28–#55, with the steps of M8 among them). Version 0.1.1, the first for Windows too, was published the same day (#56). M4 planned on 2026-12-29 ([M4_PLAN](M4_PLAN.md)).

| # | Milestone | Delivers | Done when |
|---|---|---|---|
| M0 | Foundations | Git repository, license, a `CLAUDE.md` at the repository root (replacing the empty `claude/CLAUDE.md`), decision records for section 2, Cargo workspace, Tauri + Svelte shell with light/dark theme, fetch script, CI on Windows and Linux | CI is green on Windows and Linux and an empty window opens on each |
| M1 | Engine core and input gate | Document model, transactions, undo, Markdown dialect with round-trip, WebAssembly binding, input spike on both webviews | The gate in section 6 is passed and recorded |
| M2 | Editor | Caret, selection, clipboard, input methods, all essentials with toolbar and shortcuts, per-file style, find and replace in a file, raw-block preservation | The owner writes a full chapter in it; performance budgets met |
| M3 | Projects and Explorer → 0.1 | Project format, create/open, Explorer tree (create, rename, move, reorder, archive, delete), autosave, crash recovery, file watcher, three-pane layout, tabs, status bar with the current file's word count, split view, focus mode | A project can be written in day to day, by hand in WSL and by the tests in CI on Windows; 0.1 is published for Linux |
| M4 | Compendium and linking → 0.2 | Metadata panel (abstract, keywords, typed links), template forms, index, keyword underlines with hover card, `[[links]]` with completion and rename rewriting, backlinks, Outline viewer with drag reorder, Information viewer in the main pane; managing moments in the Information pane (section 10) | Reordering cards updates the Explorer; renaming a file breaks no link |
| M5 | Writing tools → 0.3 | Spellcheck with project word list, project-wide find and replace, renaming a character in plain text too ([M4_PLAN](M4_PLAN.md) 3.4), snapshots (create, compare, restore) | All three work on the large sample project |
| M6 | Compile and export → 0.4 | Compile pipeline, presets and options, TXT, ODT, EPUB, PDF | ODT validates against the ODF 1.4 schema, EPUB passes EPUBCheck, both in CI |
| M7 | Import and Research → 0.5 | Markdown/text, ODT and DOCX import; image, PDF and web page viewers with snapshots | A Word manuscript imports into ordered files with essentials intact |
| M8 | Vocabulary → 0.6 | Datapack format, `lexi pack` tool, sample pack, topical viewer with search, dictionary source decision, bundled dictionary | The owner builds a pack with the tool and browses it in Lexi |
| M9 | Graph view → 0.7 | Relationship graph with kind labels, type filters, click to open | The graph stays responsive on the large sample project |
| M10 | 1.0 | Accessibility pass, performance pass, installers for both systems, Windows signing decision carried out, user guide | Release 1.0 |

The first step of M8 (pack format and `lexi pack`) depends only on M0. The owner pulled it forward on 2026-12-24, into M3 after its step 4, to start writing libraries while the rest is built.

## 6. M1 gate: input on both webviews

The custom engine is the largest risk in the project, and text input is the hardest part of it. Before the full editor is built, a spike must show the proposed input approach working on WebView2 (Windows) and WebKitGTK (Linux):

- Typing, deleting, Enter, arrow keys, mouse selection, copy and paste
- Japanese or Chinese input-method composition, dead keys, emoji
- Undo and redo across all of the above
- Proposed budgets: a keystroke shows within 16 ms in a 50,000-word file; a 100,000-word file opens within 1 second

If the approach fails on a system, the alternative (a hidden input element with a fully self-drawn selection) is tried. The owner makes the final call and it is recorded as a decision record.

## 7. Testing

- **Engine:** unit and property tests (every transaction inverts exactly; Markdown parse → serialize → parse is stable), plus fuzzing of the Markdown parser.
- **Editor view and UI:** Vitest for units; Playwright in Chromium and WebKit against the UI with a stand-in backend.
- **Whole app:** WebDriver tests through `tauri-driver` on Windows and Linux, plus a manual smoke checklist per release. Manual Linux checks run in the owner's WSL Ubuntu unless a native Linux machine is available (Claude's assumption), those for Windows in Windows Sandbox (owner's decision, 2026-12-27).
- **Export:** ODT validated against `docs/standards/schemas/OpenDocument-v1.4-schema.rng`; EPUB checked with EPUBCheck; PDF checked for page count and extractable text.
- **Fixtures:** a small sample project and a large one (about 5 novels, 2,000 files, 1 million words) for performance checks.

## 8. Working agreements

- Solo developer working with Claude Code, in the same style as the owner's other projects: milestone plans, decision records in `docs/adr/`, one pull request per step.
- Claude asks before committing or pushing.
- Nothing under `docs/standards/` is committed.
- Decisions made by Claude are marked as such so the owner can overrule them.

## 9. Risks

| Risk | Response |
|---|---|
| The custom engine takes far longer than a library would | Engine first (M1, M2), a hard gate at M1, formatting limited to the essentials, the webview does text layout |
| The two webviews behave differently, and WebKitGTK is the weaker one | CI and the M1 gate cover both from the start; no Chromium-only APIs |
| Markdown cannot express some formatting | Dialect fixed early; anything unsupported is preserved as a raw block, not dropped |
| ODT, EPUB and PDF fidelity | Validators in CI from the first export step; presets kept few |
| Smart App Control on the owner's Windows machine blocks build scripts of Tauri's dependencies (found in M0) | The crates build natively; the app is built and run in WSL; Windows app builds are covered by CI (M0_PLAN section 5) |
| Unsigned builds show a warning on Windows, and Smart App Control blocks them on the owner's machine | Until signing at M10 the Windows app is checked in CI. Checks by hand are done in Windows Sandbox, from step 14 of M3 on ([M3_PLAN](M3_PLAN.md) 3.11). Daily writing is done in WSL. In M3 the tests in CI stand for "day to day on Windows" ([M3_PLAN](M3_PLAN.md)) |

## 10. Owner answers and deferred decisions

The owner answered the plan's six open questions on 2026-12-19.

| Question | Answer |
|---|---|
| Is a Mac available, and is signing wanted? | No Mac. macOS is descoped and moves to the after-1.0 list |
| Indent and line spacing per file, alignment per paragraph? | Accepted for now; re-evaluated during testing |
| Plain word count in the status bar in 1.0? | Yes |
| Dictionary source? | Deferred to the step that needs it (M8) |
| `CLAUDE.md` at the repository root, written in M0? | Agreed |
| Can anything the Information pane shows also open full-size in the main pane? | Yes |

Still to decide, each at its own step:

1. **Per-paragraph indent and line spacing:** decided by the owner on 2026-12-27: paragraphs get them too ([ADR-0016](../adr/0016-style-per-paragraph.md)), in step 13 of M3. Font and size followed on 2026-12-28 ([ADR-0017](../adr/0017-font-per-paragraph.md)), in step 15.
2. **Dictionary source:** Open English WordNet (smaller, plain definitions) or a Wiktionary extract (richer, much larger, share-alike license on the data), in M8.
3. **Installers and Windows code signing:** deferred until the features are more mature, close to M10 (owner's decision, 2026-12-22). Installers were planned for M3. How to sign is chosen then.
4. **Checks by hand on Windows:** decided by the owner on 2026-12-27: in Windows Sandbox, as step 14 of M3, after version 0.1. [M2_PLAN](M2_PLAN.md) section 4 lists what is waiting from M1 and M2.
5. **Checks by hand in other languages** (input methods, other keyboards): deferred until M5 (owner's decision, 2026-12-24). M5_PLAN takes up the rows listed in M2_PLAN section 4.
6. **Managing moments in the Information pane** (owner's request, 2026-12-29): a view of the project's moments, such as "Before the war" and "Book 1" ([character.md](../profiles/character.md) 2.4). Claude's first list of what it should do: show them in the order of the story; add, rename, reorder and remove them; and show for each which folders and scenes are tagged with it and which profiles have history there. It is part of step 5b of M4, with the history in the profiles. The owner has decided on 2026-12-30 that it is a third tab of the Information pane, next to Details and Style; [M4_PLAN](M4_PLAN.md) section 3.6 has the plan.
