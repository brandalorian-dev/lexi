# M1 plan: Engine core and input gate

Status: **done** on 2026-12-21. The gate passed on both systems (section 5.5) and the owner accepted the input approach in [ADR-0011](../adr/0011-input-approach.md). Steps 0–8 are pull requests #7–#15. Parent: [PROJECT_PLAN.md](PROJECT_PLAN.md), sections 5 and 6.

## 1. Goal

Build the core of the editor engine in `lexi-core`, bind it to the window through WebAssembly, and prove with a working spike that text input through the engine behaves correctly on WebView2 (Windows) and WebKitGTK (Linux).

**Done when:** the gate in section 5 has been run on both systems, the owner has made the call on the input approach, and it is recorded as a decision record.

**Not in M1:** a toolbar, formatting beyond bold and italic in the spike, opening or saving files through Tauri, the project format, find and replace, keyword matching, word count. The spike loads built-in sample documents and shows its Markdown output in a debug panel.

## 2. Steps

The order puts the input spike as early as possible, because it is the largest risk. Markdown comes after the spike but before the measurements, which need it to open large files.

| Step | Delivers | Checked by |
|---|---|---|
| 0 | This plan, and the owner's answers to section 7 | Owner review |
| 1 | **Document model** in `lexi-core`: blocks, inline runs with marks, positions, selection, model invariants | Unit tests |
| 2 | **Steps and transactions:** invertible steps, applying a transaction, mapping a position through a change | Property tests: every transaction inverts exactly |
| 3 | **Editing commands and undo:** insert text, delete, split and join blocks, replace a selection, toggle a mark; undo and redo history grouped by typing bursts | Unit and property tests: undo everything returns the original document, redo everything returns the final one |
| 4 | **WebAssembly binding and build:** the `Editor` interface in `lexi-wasm`, a build script for the WebAssembly package, Vite and CI wiring, CI keeps the Windows build as a download | Binding tests; a Vitest test that loads the package; CI green |
| 5 | **Input spike:** the editor view in `app/src/lib/editor/`, shown in the shell's main pane with a debug panel | Vitest for position mapping; the owner can type in it in WSL |
| 6 | **Markdown dialect:** decision record ADR-0010, parser, serializer, raw blocks, front matter kept as is | Property tests for the guarantees in 3.5; a fixture set |
| 7 | **Automated input tests and timing:** trusted keyboard input driven through `tauri-driver` in the real webviews in CI; a timing harness for the budgets | CI green on both systems; timings logged |
| 8 | **Gate and wrap-up:** manual checklist on both systems, results written into this plan, ADR-0011 for the input approach, plan and `CLAUDE.md` updates | Owner decision |

Each step is one pull request. Claude asks before committing, pushing or opening one.

If the gate fails on a system, a step 8a builds the alternative approach (section 5.4) and the gate is run again.

## 3. Details

Choices in this section are Claude's unless marked otherwise; the owner may overrule them.

### 3.1 Document model (step 1)

- A document is a flat list of blocks. Each block has a stable id, so the view can update only the blocks that changed.
- Block kinds: paragraph, heading (levels 1–6), block quote, scene break, raw block. A paragraph, heading or block quote carries an alignment attribute.
- Block text is one string per block, with a sorted list of format runs over it. Marks: bold, italic, underline, strikethrough, and link (with its target). Adjacent runs with equal marks are always merged, so two equal documents compare equal.
- A block quote with several paragraphs is several block-quote blocks in a row. A block quote that contains anything other than paragraphs becomes a raw block.
- A raw block holds its source text, which is never blank, and is never changed by the engine.
- Scene breaks and raw blocks are atomic: the only position in one is offset 0, and a caret there stands for the whole block. Backspace or Delete on one removes it whole; a selection that starts at one covers it, and one that ends at one stops before it (Claude's decision, from the step 3 review).
- The model also allows states Markdown cannot store (an empty paragraph, leading or trailing whitespace, a line break at the end of a paragraph), because the editor passes through them. Saving reduces them to the saved form in 3.5.
- A position is a block id plus an offset. A selection is an anchor and a head.
- **Offsets:** `lexi-core` uses UTF-8 byte offsets on character boundaries. `lexi-wasm` converts to and from the UTF-16 offsets that the webview uses. A block is one paragraph, so the conversion is cheap.
- Links are in the model now so that `[[links]]` survive a round trip. Their interface comes in M4.

### 3.2 Steps, transactions, undo (steps 2 and 3)

- Steps: insert text, delete text, set marks on a range, split block, join blocks, set block kind, set block attribute, insert block, remove block.
- Applying a step returns its inverse, which carries whatever is needed to restore the earlier state (deleted text with its marks, earlier marks).
- A transaction is a list of steps plus the selection before and after. Undo applies the inverses in reverse order and restores the selection.
- **Grouping:** `lexi-core` has no clock, so the caller passes a timestamp with each transaction. Consecutive typing or consecutive deleting within a short pause joins one undo group; a caret move, a paste, Enter or a longer pause closes the group.
- Property tests use `proptest` (a development-only dependency).

### 3.3 WebAssembly binding and build (step 4)

- `lexi-wasm` exports one `Editor` class: create from Markdown or text, run a command, undo, redo, read the selection, read the changed blocks since the last call, write Markdown.
- After each command the view asks for the list of changed, added and removed block ids and redraws only those. Block data crosses as a JSON string per changed block to start with; this is replaced only if step 7 shows it costs noticeable time.
- `scripts/build-wasm.mjs` runs `cargo build` for `wasm32-unknown-unknown` and then the `wasm-bindgen` command-line tool, writing to a git-ignored folder under `app/src/lib/engine/`. The tool's version must equal the crate's exactly, so the script checks it against `Cargo.lock`. `pnpm dev` and `pnpm build` run the script first.
- `wasm-pack` and `wasm-opt` are not used. Size and speed tuning belongs to the M10 performance pass.
- The window's content security policy gains `script-src 'self' 'wasm-unsafe-eval'`, which WebAssembly needs.
- CI installs the `wasm-bindgen` tool (cached), builds the package before the interface checks, and uploads the Windows build of `lexi-app.exe` so the owner can try running it (section 7, question 1).
- To check in this step: whether Smart App Control lets the `wasm-bindgen` tool be installed on Windows. If not, the package is built in WSL only, like the app.

### 3.4 Input spike (step 5)

The approach under test is the one in PROJECT_PLAN 4.3:

- One editable host element holds the blocks as ordinary page elements. The webview does line breaking, caret movement with the arrow keys and mouse selection.
- Every `beforeinput` event is cancelled and turned into an engine command, using the event's target ranges. The view then redraws the changed blocks and sets the selection from the engine. The engine is the only source of truth.
- The view listens to `selectionchange` and passes the selection to the engine, so undo can restore it.
- **Composition** (input methods, dead keys) cannot be cancelled. During a composition the webview edits the one block freely; when it ends, the view compares that block's text with the engine's, applies the difference as one transaction and redraws the block.
- **Clipboard:** copy and cut write plain text; paste reads plain text. Formatted paste is M2.
- **Caret:** the native caret is hidden and Lexi draws its own bar with a slow idle flash, placed from the selection's rectangle.
- **Undo and redo:** Ctrl+Z and Ctrl+Y (and Ctrl+Shift+Z) go to the engine. The webview's own undo is never used.
- Bold and italic (Ctrl+B, Ctrl+I) are wired up, only to show that marks draw correctly and survive editing.
- **Debug panel:** load the sample document, a generated 50,000-word or 100,000-word document, or a dropped `.md` file; show the Markdown output; show the last keystroke timing; run the timing harness.
- No grapheme library is added unless the spike shows the webview's target ranges cannot be trusted for deleting.

The spike is written in the editor view's real location. If the gate passes, M2 builds on it.

### 3.5 Markdown dialect (step 6)

Step 6 starts with ADR-0010 as Proposed. Implementation starts when the owner has accepted it (accepted on 2026-12-21; [ADR-0010](../adr/0010-markdown-dialect.md) is the reference from here on). The record settles the table in PROJECT_PLAN 4.4 and these points. The owner has already chosen the parser and the alignment marker (section 7); the other rows are Claude's recommendations:

| Point | Choice |
|---|---|
| Parser | Use the `pulldown-cmark` crate to read Markdown, and write Lexi's own serializer. It follows the CommonMark rules that Obsidian also follows, it is pure Rust and it builds for WebAssembly. It is a parser, not an editor library, so ADR-0004 still holds |
| Paragraph alignment | A hidden marker line before the paragraph, such as `<!-- center -->`, instead of `{.center}` after it. Other Markdown tools show `{.center}` as text at the end of the paragraph; they hide a comment. Neither shows the paragraph centred outside Lexi |
| Line break inside a paragraph | Supported (Shift+Enter), written as a backslash at the end of the line |
| Wrapped source lines | A paragraph wrapped over several source lines is read as one paragraph, and written as one line once edited |
| YAML header | Split off and written back exactly as read. Reading its fields belongs to M2 (style) and M3 (the rest) |
| Unedited blocks | A block that has not been edited is written back exactly as it was read, so opening and saving a file changes nothing, and editing one paragraph changes only that paragraph |

**Saved form** (Claude's decision, part of ADR-0010). The model holds states that Markdown cannot store, because the editor passes through them while the user types: an empty paragraph after Enter, a space before the next word, a line break at the end of a paragraph. Before writing, the serializer reduces the document to its saved form:

- In paragraphs, headings and block quotes: whitespace at the start and end of the block is removed, spaces and tabs on either side of a line break are removed, and several line breaks in a row become one. Runs are shortened to match.
- Empty paragraphs and empty block quotes are dropped. Empty headings are kept (`#` alone is a valid heading).
- If nothing is left, the file is written empty, and an empty file reads as one empty paragraph.
- Raw blocks are never empty (the model refuses blank raw source) and are written exactly as read.

Spacing between paragraphs and first-line indent come from the file's style, so writers have no need for empty paragraphs or leading spaces. Whether a deliberately blank line should survive is re-examined when the owner writes in the editor (M2).

Guarantees, each with a property test:

1. **Stable:** for any document built from paragraphs, headings, block quotes and scene breaks, serialize then parse gives the document's saved form, and saving the saved form again changes nothing. Raw blocks only come from parsing, so they are covered by guarantees 2 and 3.
2. **Settles:** for any input text, parse then serialize gives text that parse then serialize leaves unchanged.
3. **No damage:** an unedited block, a raw block and the YAML header are written back exactly as read.
4. **No crash:** the parser accepts any text without panicking.

The milestone table gives "raw-block preservation" to M2. Claude reads that as: M1 keeps raw blocks in the model and in Markdown; M2 makes the editor show them and move the caret around them.

Fuzzing with `cargo-fuzz` needs a nightly compiler and Linux. It is left to M2; guarantee 4 covers arbitrary input on the stable compiler in CI.

### 3.6 Automated input tests and timing (step 7)

- `tauri-driver` with WebdriverIO, following Tauri's WebDriver guide, drives the built app on `windows-latest` (WebView2) and `ubuntu-24.04` (WebKitGTK under `xvfb`). It sends real key presses, so the events are the same kind the webview produces for a person typing.
- Covered: typing, Backspace and Delete, Enter, arrow keys, Shift+arrow selection, select and replace, copy, cut and paste, undo and redo, and emoji inserted as text.
- This pulls forward the whole-app test setup from PROJECT_PLAN section 7. The reason is that the owner cannot run the Windows app locally (M0_PLAN section 5), so CI is the only place where input can be checked in the real WebView2.
- If `tauri-driver` cannot be made reliable within the step, the fallback is a self-test mode like the smoke mode, in which the page plays scripted input events and reports the result to the backend.
- **Timing harness:** a debug panel action that plays 500 keystrokes at the start, middle and end of the document and reports the median and the 95th percentile. CI logs the numbers but does not fail on them, because CI machines are slow and uneven.
- **As built (2026-12-21):** `tauri-driver` worked, so the fallback was not needed. The tests are in `app/e2e/`.
  - Emoji are inserted as text (a `beforeinput` of type `insertText`, as an emoji picker commits them), because WebKitWebDriver drops characters outside the Basic Multilingual Plane and refuses sequences joined with zero-width joiners. Moving over them and deleting them use real key presses.
  - On Windows CI the app job runs on `windows-2022`: WebView2 150 and later ignore msedgedriver's remote-debugging switch in an elevated app, and GitHub's Windows runners run as administrator (tauri-apps/wry#1782). Running the tests de-elevated through `gsudo` was tried on `windows-latest` and hung without output.
  - The harness's keystrokes are synthetic `beforeinput` events. They time the engine edit, the redraw and the layout, not the webview's own key handling.

## 4. Test setup for the gate

| System | Automated | By hand |
|---|---|---|
| Windows, WebView2 | Step 7 in CI | The CI-built `lexi-app.exe`, if Smart App Control lets it run. If not: Microsoft Edge, which is the same engine as WebView2, opening the interface served from WSL (accepted by the owner for now) |
| Linux, WebKitGTK | Step 7 in CI | The app in WSL through WSLg |

For the checks by hand the owner needs:

- **Windows:** the Japanese and Korean Microsoft IMEs and the "United States-International" keyboard added in Windows settings.
- **WSL:** an input method (`fcitx5` with `mozc` and `hangul`), which needs `sudo`. The exact commands are in [M1_GATE.md](../gates/M1_GATE.md).

Japanese does not need to be read. The checklist gives the keys to press, for example `nihongo`, Space, Enter, and the text that should appear, 日本語.

## 5. The gate

### 5.1 Checklist (run by hand on each system)

The setup, the exact keys for each row and how to read the budgets are in [M1_GATE.md](../gates/M1_GATE.md).

| # | Check |
|---|---|
| 1 | Type, Backspace, Delete, Enter at the start, middle and end of a paragraph |
| 2 | Arrow keys, Home, End, Ctrl+arrow; the caret is always visible and in the right place |
| 3 | Select with the mouse (drag, double-click, triple-click, Shift+click) and with Shift+arrow; type over a selection |
| 4 | Copy, cut and paste inside Lexi, and to and from another program |
| 5 | Japanese composition: the text being composed is shown in place and is committed once |
| 5b | Korean composition: each syllable is built up and committed once as the next starts (added on 2026-12-21 at the owner's request) |
| 6 | Dead keys: `'` then `e` gives é |
| 7 | Emoji from the system picker, including a family emoji and a flag; the caret and Backspace treat each as one character |
| 8 | Undo and redo after each of checks 1–7 restore both text and selection |
| 9 | The Markdown output in the debug panel matches what is on screen after all of the above |

### 5.2 Budgets (from PROJECT_PLAN section 6, confirmed by the owner on 2026-12-20)

| Budget | How it is measured |
|---|---|
| A keystroke shows within 16 ms in a 50,000-word file | From the `beforeinput` event to the end of layout, without waiting for the next frame; 95th percentile of the timing harness (its `without the frame wait` line). Changed by the owner on 2026-12-21, see below |
| A 100,000-word file opens within 1 second | From the Markdown text being in memory to the document drawn and the caret usable. Reading from disk is added in M3 |

Both are measured on the owner's machine with a release build of the engine.

**Change of 2026-12-21 (owner's decision):** the keystroke budget first counted up to the end of layout in the next frame. In step 7 the work took about 1 ms in CI, but each sample also waited for the next frame, which at 60 Hz is 16.7 ms, longer than the budget; the 95th percentile came out at 16.6 ms on Windows. So the budget now measures the work alone: work under 16 ms lands in the next frame. The time including the frame wait is still reported, for information.

### 5.3 Passing

The gate passes on a system when every checklist row passes, or has an exception the owner accepts, and both budgets are met. Step 8 records the results per system in this plan and proposes ADR-0011. The owner makes the call.

### 5.4 If it fails

The alternative from PROJECT_PLAN section 6 is built as step 8a: a hidden input element receives all typing and composition, and Lexi draws the selection as well as the caret. The engine, the binding and the Markdown work are unaffected; only the editor view changes.

### 5.5 Results

The owner made the call on 2026-12-21: [ADR-0011](../adr/0011-input-approach.md) keeps the tested approach, and the alternative in 5.4 is not built.

Filled in as the owner runs the gate ([M1_GATE.md](../gates/M1_GATE.md)).

| # | Linux (WSL, WSLg) | Windows (CI-built app, WebView2; budgets in Edge, release engine) |
|---|---|---|
| 1 | Pass (2026-12-21) | Pass (2026-12-21) |
| 2 | Pass (2026-12-21) | Pass (2026-12-21) |
| 3 | Pass (2026-12-21) | Pass (2026-12-21). Double-clicking a word also selects the space after it, unlike Linux. That is WebView2's normal behaviour, as in Word and Edge on Windows; the owner chose to keep each system's own convention |
| 4 | Pass (2026-12-21) | Pass (2026-12-21) |
| 5 | Pass after a fix (2026-12-21). Composing and committing work, and the caret follows the committed text. While composing, the text shows in Fcitx's own box near the caret, not in the page: under WSLg Fcitx keeps the text being composed and sends WebKit only the result (no `compositionupdate`). Accepted by the owner. Before the fix, the committed text was on screen but not in the engine, so the caret was stuck (see 5.6) | Pass (2026-12-21) |
| 5b | Pass (2026-12-21), with the row 5 fix | Pass (2026-12-21) |
| 6 | Pass (2026-12-21) | Pass (2026-12-21) |
| 7 | Pass (2026-12-21) | Pass (2026-12-21) |
| 8 | Pass (2026-12-21) | Pass (2026-12-21) |
| 9 | Pass (2026-12-21) | Pass (2026-12-21) |
| Keystroke budget | Pass (2026-12-21): 95th percentile 2.0 ms without the frame wait (median 1.0, max 3.0), 500 keystrokes at each of start, middle and end of 50,000 words, release engine. With the frame wait: median 40 ms, 95th percentile 48 ms, because WSLg draws frames slowly. WebKitGTK reports times in whole milliseconds | Pass (2026-12-21): 95th percentile 1.4 ms without the frame wait (median 0.9, max 2.4), 50,000 words. With the frame wait: median 31.2 ms, 95th percentile 32.3 ms |
| Open budget | Pass (2026-12-21): 100,000 words open in 52 ms | Pass (2026-12-21): 100,000 words open in 42 ms |

**Linux meets the passing rule in 5.3** (2026-12-21); the owner makes the call in ADR-0011. Every row passes, row 5 with the owner's acceptance of the composing text being shown in Fcitx's box under WSLg, and both budgets are met.

**Windows meets the passing rule in 5.3** (2026-12-21); the owner makes the call in ADR-0011. Every row passes in the CI-built app, which Smart App Control let run, so the checks were made in the real WebView2. Row 3 follows the Windows convention of selecting the space after a double-clicked word (owner's choice). Both budgets are met, measured in Edge with the release engine.

### 5.6 Found and fixed during the gate

- **Composition without `compositionstart` (row 5, Linux).** WebKitGTK with Fcitx under WSLg sends no `compositionstart` or `compositionupdate`, only `beforeinput` of type `insertFromComposition` and `compositionend` when the text is committed. The view started tracking a composition only at `compositionstart`, so the committed text reached the page but not the engine, and the caret could not move. The view now starts tracking at the first composition input, or at `compositionend` if nothing came before it. Three input tests replay these sequences in the real webviews; without the fix two of them fail.
- **An input event log** in the debug panel (Log input events) shows what the webview and the input method send and the engine's selection after each event. It found the bug above.
- **WSL setup:** Fcitx quits silently at start under WSLg unless its Wayland add-ons are off (`--disable=wayland,waylandim`); M1_GATE has the corrected commands.

## 6. Risks in this milestone

| Risk | Response |
|---|---|
| Composition events differ between the two webviews (order of events, what can be cancelled) | The view relies only on the text of the block when a composition ends, not on the order of events |
| WSLg is a poor stand-in for a Linux desktop: input methods and dead keys may not work, and its drawing speed may not be typical | Try WSLg first (owner's answer). If the input method cannot be made to work, raise an Ubuntu machine with the owner |
| The CI-built Windows app does not run under Smart App Control | Microsoft Edge for the checks by hand, step 7 for the real WebView2 |
| Drawing a 100,000-word file at once is too slow in WebKitGTK | Measured in step 5. The file is a stress case: real scenes and chapters are far smaller. Drawing only the blocks near the screen is the fallback, at the cost of harder selection handling |
| `tauri-driver` setup takes too long | The self-test fallback in 3.6 |

## 7. Owner answers (2026-12-20)

| Question | Answer |
|---|---|
| If Smart App Control blocks the CI-built app, is Microsoft Edge acceptable as the stand-in for WebView2 in the checks by hand, with CI covering the real one? | Yes for now. Checks in the real WebView2 can be revisited later in the project |
| Budgets: 16 ms per keystroke at 50,000 words, 1 second to open 100,000 words, measured as in 5.2? | Confirmed |
| If input methods cannot be tested in WSLg, a Linux virtual machine, or CI plus WSLg? | Try WSLg. An Ubuntu machine can be revisited if needed |
| Markdown parser: `pulldown-cmark` or hand-written? | Try `pulldown-cmark` |
| Alignment on disk: hidden comment line or `{.center}`? | Hidden comment line |

ADR-0010 (step 6) records the last two as accepted choices rather than open points.
