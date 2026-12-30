# M2 plan: Editor

Status: **closed** by the owner on 2026-12-24. The checks by hand in WSL and the budgets passed; the chapter had not been reported by then and is carried over (section 5.6). Reviewed by the owner on 2026-12-21, questions answered (section 7). Step 1 done (#17); its Windows check by hand passed. Step 2 done (#18), checked by hand on Linux; its file dialogs are not yet checked on Windows (deferred, section 4). Step 3 done (#19). Step 4 done (#20). Step 5 done (#21). Step 6 done (#22). Step 7 done (#23). Step 8 done (#24). Step 9 done (#25). Step 10 done (#26). Step 11 done (#27): [M2_GATE.md](../gates/M2_GATE.md) is the guide for its checks. Parent: [PROJECT_PLAN.md](PROJECT_PLAN.md), sections 4 and 5.

## 1. Goal

Turn the M1 input spike into an editor the owner can write in: all manuscript-essential formatting with a toolbar and shortcuts, a style per file, a clipboard that keeps formatting, find and replace in a file, and one file at a time opened from and saved to disk.

**Done when:** the owner has written a full chapter in it, the budgets in section 5.3 are met (by hand in WSL, and in CI on both systems), and the input checklist from M1 still passes (section 5).

**Not in M2:**

- Projects, the Explorer, crash recovery, the file watcher, split view, focus mode, the word count in the status bar (M3).
- An interface for `[[links]]`, keyword underlines (M4). Spellcheck (M5). Export (M6). Import of `.txt`, ODT and DOCX (M7).
- Editing lists, tables and images (after 1.0). M2 shows them and keeps them unchanged.
- Dragging selected text with the mouse, and search with regular expressions (owner's decisions, section 7). Regular expressions can be considered with project-wide find and replace in M5.

## 2. Steps

The order lets the owner start writing real text after step 2 and report problems while the rest is built.

| Step | Delivers | Checked by |
|---|---|---|
| 0 | This plan, and the owner's answers in section 7 | Owner review |
| 1 | **From spike to editor:** the spike becomes the editor component; the view is split into modules; one command table feeds shortcuts, the toolbar and menus; the debug panel moves behind a switch | All existing tests pass unchanged; no change in behaviour |
| 2 | **Open and save one file:** New, Open, Save, Save As; a file named on the command line; safe writes; a warning before unsaved text is lost | Unit tests for writing; input tests that open, edit, save and reopen a file |
| 3 | **Engine formatting commands:** the state of the selection for the toolbar, insert scene break, Backspace at the start of a heading or quote, one undo step for typing over a selection | Unit and property tests |
| 4 | **Toolbar and shortcuts:** every essential on the toolbar and on a key; the toolbar shows the state at the selection | Input tests on both systems |
| 5 | **Style per file:** decision record ADR-0012; font, size, first-line indent, line spacing; the bundled fallback font; zoom | Property tests that a style change leaves the rest of the header untouched; input tests |
| 6 | **Raw blocks in the editor:** lists, tables, code and images shown clearly as kept-as-is, with the caret, selection, copy and delete working around them | Fixture files open, look right and save unchanged |
| 7 | **Clipboard with formatting:** copy and cut write formatted and plain text; paste keeps the essentials from Word, LibreOffice, browsers and Lexi; paste as plain text; a right-click menu | Unit tests on saved clipboard samples; input tests |
| 8 | **Typing aids:** curly quotes, dashes and ellipses as you type, on by default, with a switch | Unit tests for the rules; input tests |
| 9 | **Find and replace in a file:** find bar, next and previous, match case, whole words, replace and replace all; the marking layer that M4 and M5 reuse | Engine tests; input tests; the find budgets |
| 10 | **Hardening:** fuzzing of the Markdown reader and the paste path; budgets measured again with everything on; fixes | Fuzz job runs clean; budgets logged |
| 11 | **Acceptance and wrap-up:** the owner's chapter, the checklists by hand, the decisions that are due (5.4), plan and `CLAUDE.md` updates | Owner decision |

Each step is one pull request. Claude asks before committing, pushing or opening one.

## 3. Details

Choices in this section are Claude's unless marked otherwise; the owner may overrule them. All of it follows ADR-0011: the engine is the only source of truth, and the view does not rely on any one order of composition events.

### 3.1 From spike to editor (step 1)

- `EditorSpike.svelte` becomes `Editor.svelte`: the page, the caret and, from step 4, the toolbar. The shell's main pane holds it.
- `view.ts` (700 lines) is split by concern: input, composition, caret, clipboard, selection, drawing. Behaviour does not change in this step; the 14 input tests and the unit tests are the check.
- **Command table:** one list of commands, each with a name, a label, a key, a function to run and a function that tells whether it is active or available. Shortcuts, the toolbar, the right-click menu and later menus all read this table, so a command behaves the same from every place.
- **Shortcuts and AltGr:** on Windows, AltGr arrives as Ctrl+Alt. Shortcuts never fire when AltGr is held, so typing `¡` or `²` on the US International keyboard cannot trigger one.
- **The webview's own keys** (reload, its own find, print, zoom, the default right-click menu) are switched off or replaced, so they cannot reload the page and lose text. To check in this step: which of them each webview has.
- **Debug panel:** kept, because the input tests, the timing harness and the input event log use it. It is hidden behind a switch (a key, and a setting the tests turn on).

**As built** (choices are Claude's):

- **Modules:** `view.ts` wires the parts together: `input.ts`, `composition.ts`, `clipboard.ts`, `selection.ts`, `page.ts` (drawing) and `caret.ts`, which share the small interface in `core.ts`. The debug panel is its own component, `DebugPanel.svelte`.
- **Commands** are in `app/src/lib/commands.ts` and key matching in `shortcuts.ts`. So far: undo, redo, bold, italic, underline and the debug panel. A shortcut needs exactly its modifiers; in the spike, Ctrl+Shift+B also meant bold.
- **Debug panel:** Ctrl+Shift+D shows and hides it. `LEXI_DEBUG=1` shows it from the start; the input tests set it.
- **The webview's own keys:** WebView2 has a setting that turns them all off (`browserAcceleratorKeys` in `tauri.conf.json`), and zoom keys are already off by default in Tauri. WebKitGTK has no such setting. Lexi therefore also cancels the known ones itself: F3, F5, F7, the browser keys, Alt+Left, Right and Home, and Ctrl with the keys for find, print, reload, save, open, zoom and the like.
- **Right-click menu:** blocked everywhere except on editable text, because elsewhere it offers Reload, which would lose the document. In the page the webview's menu stayed until step 7, for its Cut, Copy and Paste.

### 3.2 Open and save one file (step 2)

PROJECT_PLAN puts files and projects in M3. The owner cannot write a chapter without saving it, so the smallest useful part is pulled forward, with autosave (owner's decision, section 7).

- **Commands:** New (Ctrl+N), Open (Ctrl+O), Save (Ctrl+S), Save As (Ctrl+Shift+S). `lexi-app path/to/file.md` opens that file; the input tests use this, because a test cannot drive a file dialog.
- **Dialogs:** the official `tauri-plugin-dialog`, the first Tauri plugin in the app. Its permissions are limited to the open and save dialogs.
- **Reading and writing** are Lexi's own Tauri commands, with the logic in `lexi-project` so it is tested natively:
  - Files are read as UTF-8. A file that is not UTF-8 is refused with a message, not opened damaged.
  - A write goes to a temporary file in the same folder, is flushed, and then replaces the old file, so a crash during saving cannot leave half a file.
  - The byte order mark and Windows line endings are kept as they were read (ADR-0010 already does this).
- **Files:** `.md`. Other files can be picked and are read as Markdown. Reading `.txt` as plain text is import (M7).
- **Unsaved text:** the title bar shows the file name and a mark while there are unsaved changes. New, Open and closing the window ask first if text would be lost.
- **Autosave:** once a file has a name, Lexi saves it a few seconds after the last change. Before each save it checks that the file on disk is still the one it read or wrote; if another program changed it, autosave stops and Lexi asks which version to keep. This is the simple part of M3's autosave. Crash recovery for text that has no file yet, and watching files for changes, stay in M3.
- The open budget now includes reading the file from disk (5.3).

**As built** (choices are Claude's):

- **Where:** `crates/lexi-project/src/file.rs` reads and writes; `app/src/lib/files.ts` holds the rules (when to save, when to ask), with no Tauri or Svelte in it so they are unit tested; `fileBackend.ts` connects the two.
- **Changed on disk** is judged by the file's contents, not its time, so cloud sync that only touches a file raises no question.
- **A named file is saved without asking** when New, Open or closing the window replaces it, because autosave would have saved it anyway. Lexi asks only about text that has no file, or that could not be saved.
- **Autosave** runs 3 seconds after the last change, and at the latest 30 seconds after the first while typing goes on. It writes nothing if the text is back to what is on disk.
- **When another program changed or removed the file,** autosave stops and a bar above the page says so. It opens no window by itself, so a key pressed while writing cannot answer a question. The bar's button, or Ctrl+S, asks: keep mine, use the one on disk, or save mine as another file.
- **Until that question is answered** the text counts as unsaved, so closing the window asks, even if nothing was typed since.
- **Links, permissions and read-only files:** saving through a link writes the file it points to. The new file keeps the old one's permissions (on Windows its access list). A file the user may not write is not replaced.
- **While a file dialog is open** Lexi's window is covered, because on Linux the dialog does not block it. Autosave goes on.
- **If the engine crashes,** closing, New and Open say that the text cannot be saved and let the user go on.
- **Known limits:** a change another program makes in the instant between the last look and the replacement can be missed. On Linux a file that belongs to someone else, but which the user may write, becomes the user's.
- **Buttons** for New, Open, Save and Save As are in the window's header until the toolbar comes in step 4. The status bar shows the path.
- **At start** Lexi opens the file named on the command line, or an empty document. The input tests name it with `LEXI_OPEN`, because msedgedriver turns arguments into switches.
- **Debug panel samples** open as untitled documents, so they can never be saved over the open file. Opening one replaces untitled text without asking.
- **Not covered by automated tests:** the system's own file dialogs.

Measured in WSL with a debug build of the shell, 100,000 words: opened in 76 ms (budget 1 s), saved in 23 ms (budget 200 ms).

### 3.3 Engine formatting commands (step 3)

The engine already changes block kind and alignment over a selection, and handles Enter in headings and quotes. What is added:

- **Selection state:** one query that returns, for the selection, which marks are on (all, some or none of the text), the block kinds and alignments it touches, and whether undo and redo are available. The toolbar reads it after every change.
- **Insert scene break:** at the caret; in the middle of a paragraph it splits the paragraph around the break.
- **Backspace at the start** of a heading or a block quote turns it into a paragraph first, and joins it to the block before only on the next press. Word and most editors do this.
- **Undo grouping** (owner's decision, section 7): typing over a selection becomes one undo step, as in Word. Today it takes two: the typed text, then the replacement.
- **Tab** inserts nothing (owner's decision, section 7): first-line indent comes from the file's style, and the saved form removes tabs at the start of a paragraph anyway. Tab does not move the focus out of the page either.

**As built** (choices are Claude's):

- **Selection state:** `Editor::selection_state` in `lexi-core`, `selectionState` in the interface. At a caret it gives the marks the next typed text would get. Block kinds and alignments list only the text blocks the selection touches, which are the ones the commands change.
- **Insert scene break:** at the end of a paragraph an empty one starts after the break; at the start the break goes before it, without an empty paragraph; over a selection it replaces the text. The new scene never starts in an empty heading or quote. It has no key until step 4.
- **Backspace** keeps the alignment when it makes a heading or quote a paragraph. It also works in the first block.
- **One undo step** covers the selection and the typing that follows it without a pause, also with an input method, however long the composition took. The engine keeps the step open until the text comes; moving the caret first ends it.
- **Found on the way:** WebKitGTK sends no `beforeinput` for Backspace at the start of the document, and names the key of Shift+Tab "Unidentified". Both have an input test. Editing the first block dropped the blank line after the YAML header, against ADR-0010; the writer now keeps it.
- **To check by hand in step 11:** with Fcitx, Tab still moves through the candidates. Lexi leaves Tab alone when the input method has taken the key (key code 229); no test can drive a real input method.

### 3.4 Toolbar and shortcuts (step 4)

The toolbar sits above the page: undo and redo; a block style list (Paragraph, Heading 1–6, Block quote); bold, italic, underline, strikethrough; alignment; scene break. Each button shows whether it is on at the selection, has a text label for screen readers and shows its key in a tooltip.

Proposed keys, settled in this step. Where Word has a key, Lexi uses it:

| Command | Key |
|---|---|
| Bold, italic, underline | Ctrl+B, Ctrl+I, Ctrl+U |
| Strikethrough | Ctrl+Shift+X |
| Paragraph; Heading 1–6 | Ctrl+Alt+0; Ctrl+Alt+1 to 6 |
| Block quote | Ctrl+Shift+Q |
| Scene break | Ctrl+Enter (Word's page break key) |
| Align left, centre, right, justify | Ctrl+L, Ctrl+E, Ctrl+R, Ctrl+J |
| Undo; redo | Ctrl+Z; Ctrl+Y or Ctrl+Shift+Z |
| Find; replace | Ctrl+F; Ctrl+H |
| Paste as plain text | Ctrl+Shift+V |
| Zoom in, out, reset | Ctrl+Plus, Ctrl+Minus, Ctrl+0 |

**As built** (choices are Claude's):

- **Keys** are as in the table. Find, replace, paste as plain text and zoom come with their own steps. The digits are also found by their place on the keyboard, for layouts such as French that need Shift for them. On layouts where Ctrl+Alt (AltGr) with a digit types a character, that character wins; the style list still works there.
- **F10** goes to the toolbar, because Tab does nothing in the page. The arrow keys, Home and End move inside it, and Escape goes back to the page.
- **The toolbar** (`Toolbar.svelte`) is made from the command table. After a command the focus is back in the page with the same selection. A button with a dashed edge is on in part of the selection; the style list then says "Several styles". On a scene break or raw block the style and alignment are off.
- **Style list with the keyboard:** the arrow keys or a letter move through the closed list, Enter applies the style shown, and Escape or leaving the list drops it. Without this both webviews would apply the first style passed on the way. To check by hand in step 11: choosing from the open list, with the mouse and with keys.
- **A selection that ends at the start of a paragraph** (a triple click, Shift+Down) does not change that paragraph's style or alignment.
- **Pressing an alignment or style again** keeps it; it does not go back to left or Paragraph.
- **A key that an input method has taken** (key code 229) never runs a command. To check by hand in step 11: Ctrl+Enter and the other shortcuts with Fcitx on.
- **Headings 3 to 6** got their own sizes on screen, down to 10pt, until step 5 settles the style.
- **Text typed over a selection** takes the formatting of the first character it replaces, as in Word (owner's decision, 2026-12-22); links do not carry over. In M1 it took that of the text before it. Text from an input method and plain pasted text do the same.
- **Found on the way,** older than this step: Ctrl+A selects nothing in the sample document, which ends in a raw block (step 6).

### 3.5 Style per file (step 5)

Step 5 starts with **ADR-0012** as Proposed and waits for the owner, as step 6 of M1 did with ADR-0010. The record settles:

- **The settings:** font, size, first-line indent and line spacing (ADR-0007). Claude will also propose the space between paragraphs as a fifth: the saved form drops empty paragraphs because spacing is meant to come from the style, so the style needs a setting for it.
- **Units and the header's shape:** how each setting is written under `style` in the YAML header (PROJECT_PLAN 4.4), and whether the first paragraph after a heading or scene break is indented.
- **Reading and writing the header:** ADR-0010 keeps the header as text and writes it back exactly. Reading `style` needs a YAML reader; the record names the crate, chosen for being maintained, pure Rust and able to build for WebAssembly. Writing changes only the lines of the `style` entry and leaves every other byte of the header as it was. This lives in `lexi-core`, because export needs the same style later.
- **No style, no change:** a file without a `style` entry uses the defaults (Georgia or its fallback at 12pt) and gets no header until the owner changes a setting, so opening and saving a file still changes nothing.
- **A header that is not valid YAML:** the file opens and can be edited, the header is kept as it is, and the style controls are off for that file with a message.
- **Fonts:** Lexi bundles Gelasio, the fallback for Georgia with the same metrics (PROJECT_PLAN 4.5). It is named in the page's styles today but not yet shipped. The font list shows the system's fonts, read by the backend, because the web API for this exists only in Chromium. If a file names a font the system lacks, Lexi shows the fallback, says so, and keeps the name in the file.

Also in this step:

- **Style panel:** the controls for the settings, in the Information pane.
- **Zoom:** enlarges the page on screen without changing the file. It is kept with the app's settings, like the theme.

Project-wide default styles arrive with projects in M3.

**As built** (ADR-0012 has the owner's decisions; the choices here are Claude's):

- **Engine:** `style.rs` in `lexi-core` holds the settings, their units and limits; `markdown/header.rs` reads and writes them in the header with `saphyr-parser`. Before a change is accepted, the header is written and read back; if anything but the style would differ, the change is refused. A style change is one undo step.
- **Style panel:** a value takes effect on Enter, on leaving the field or with the field's arrows. A value outside the limits is refused with a message, and the field returns to what the file has. The panel has a drawing layer of its own, because WebKitGTK otherwise draws its controls again on every key press (8 ms of each frame in WSLg). The unit chosen next to the first-line indent only changes how it is shown. The number fields keep the focus; a font chosen from the open list and "Use the defaults" give it back to the page. A value still being typed counts when the file is saved, closed or replaced.
- **Undo and redo** now work from anywhere in the window, except in a field with something typed in it that is not applied yet.
- **Space on the page:** with no space between paragraphs, quotes, scene breaks and raw blocks still get a little space around them. Heading sizes follow the text size.
- **Zoom:** steps from 50% to 200%, with the keys in 3.4 and buttons in the status bar. The sizes themselves are multiplied, so text and caret stay sharp. When the page fills the pane, its side margins shrink before the lines do. A change of zoom or style keeps the caret, or the text at the top of the view, where it was on the screen. The zoom and the unit are kept in the webview's storage, like the theme.
- **Fonts:** the backend lists each family once. The file's own font is always in the list, installed or not.
- **To check by hand in step 11:** the font list and a font chosen from it; Ctrl+Plus and Ctrl+Minus on the number pad. On Windows, later (section 4): the same, Georgia itself, and the zoom keys on a keyboard that is not US or UK.

### 3.6 Raw blocks in the editor (step 6)

M1 keeps what Lexi cannot edit (lists, tables, code, images, HTML) as raw blocks and writes them back unchanged. M1's view shows them as grey source text. M2 makes them clear and safe to work around:

- Each raw block shows a small label saying what it is (List, Table, Code, Image, Other) and that Lexi keeps it as it is. The engine works out the label from the source.
- The caret steps onto a raw block as one unit, from either side and with Up and Down. Shift+arrows and the mouse select across it. Delete removes it whole, and undo brings it back.
- Ctrl+A selects the whole file. In WebKitGTK it selects nothing in the sample document, which ends in a raw block (found in step 4).
- Copy and cut include its source text.
- It stays read-only. Images show their source line, not the picture: pictures need project paths (M3 and M7).

**As built** (choices are Claude's):

- **Labels** read "List · kept as it is", and the same for Table, Code, Image and Other. The first construct in the source decides. A paragraph is an Image only if it holds nothing but pictures; a paragraph kept because of a link, code or a footnote is Other, as are callouts and HTML.
- **A selection that starts or ends on a raw block or scene break includes it whole.** Until this step one that ended there left it out, so nothing could select a raw block at the end of a file. The view tells a selection that stops just before such a block (a triple click on the paragraph above) from one that reaches it.
- **A caret on such a block** stands for all of it: Copy and Cut take it, Delete and Backspace remove it, and typing, Enter or pasting starts a paragraph after it. Clicking puts the caret on it, scene breaks included. Up and Down keep the caret's column when they pass it.
- **Keys at these blocks** are handled by the view (`atomic.ts`), not left to the webview. Where two of them meet, neither webview has a place for a caret: WebKitGTK passes on no typing at all, and Chromium moves the caret to the start of the text when Lexi's window gets the focus back, which the view undoes. An input method gets an empty paragraph to write in there; if it then writes nothing, the paragraph is not saved.
- **Deleting one** leaves the caret on what comes next, also if that is another such block. Backspace prefers the end of the text before it.
- **Select all** is now a command of Lexi's own.
- **Text before a raw block or scene break that starts the file** was not possible until step 8: Up or Left with the caret on it, or a click above it, now adds an empty paragraph to write in. A key held down stops at the block, and dragging from above it selects. Backspace and Delete remove the empty paragraph, not the block. Until something is written in it, what was undone before can still be redone. The paragraph is not saved until it is used (ADR-0013).
- **To check by hand in step 11:** an input method with the caret between two raw blocks, and dragging a selection onto a raw block.

### 3.7 Clipboard with formatting (step 7)

- **Copy and cut** put two forms on the clipboard: plain text (as in M1) and HTML carrying the essentials, so pasting into Word or LibreOffice keeps bold, italics, headings and quotes.
- **Paste** prefers HTML when the clipboard has it. The view reads the HTML with the webview's own parser into an inert document, keeps only text and the essentials (bold, italic, underline, strikethrough, headings, block quotes, paragraphs, line breaks, and a horizontal rule as a scene break), and hands the engine a plain description of blocks and runs. Scripts, styles, pictures, colours and fonts are dropped. List items and table rows become paragraphs. The engine applies it as one undo step.
- **Paste as plain text** (Ctrl+Shift+V) ignores formatting.
- **Lexi to Lexi** goes through the same HTML, so there is one path to test.
- **Right-click menu:** Cut, Copy, Paste, Paste as plain text, Select all, replacing the webview's own menu. To check in this step: a menu item cannot trigger a real paste in either webview, so Paste from the menu needs Tauri's clipboard plugin to read the clipboard.
- **Samples:** the debug panel gains "show the last pasted HTML", so real clipboard contents from Word, LibreOffice, a browser and Obsidian can be saved as test fixtures.

**As built** (choices are Claude's):

- **Where pasted blocks go.** One block goes into the text at the caret; in an empty paragraph it brings its heading, quote or alignment along. Of several, the first joins the text before the caret and the last the text after it, if they are paragraphs or of the same kind; a heading or quote otherwise stays a block of its own. The text after the paste keeps the kind it had. Part of one paragraph is copied without its alignment or heading.
- **Only from Lexi's own HTML** (it carries `data-lexi` marks): raw blocks, links, and justified alignment. From other programs a link becomes its text, and justified text becomes left-aligned, because web pages and Word documents are often justified throughout. A raw block pasted into Word shows as its source text.
- **Table rows** become one paragraph with tabs between the cells, unless a cell holds several paragraphs; then each is a paragraph of its own. Empty cells keep their place, except in a table that only lays out a page (no row has more than one full cell). Saving still drops a tab at the start or end of a paragraph (ADR-0010), so an empty first cell loses its place in the file. List bullets and numbers are dropped.
- **Footnotes and reference links** whose definition was not copied stay as they were written, as raw blocks, so pasting them back into their file restores them.
- **Empty paragraphs** from other programs are kept in the middle of a paste and dropped at its ends. A heading that is bold throughout loses the bold, as headings are bold already.
- **Lost spaces** (found by the owner in step 11). WebKitGTK lays out HTML from other programs in a hidden page and gives Lexi only what showed there, so a space between two pieces of formatting is missing where a line happened to end. Lexi puts it back from the plain text, which has it. Reading the clipboard itself, as the menu does, was tried first: what is typed right after Ctrl+V then came before the pasted text, and formatting that LibreOffice keeps in a style sheet (the bold of a table's header row) was lost. What Lexi copies is not affected, because its HTML asks for spaces to be kept.
- **A clipboard with only a picture** pastes nothing and leaves the selected text.
- **Right-click menu** (`ContextMenu.svelte`) reads the command table. Right-clicking inside the selection keeps it; elsewhere the caret goes under the mouse first. The focus stays in the page while the menu is open, because WebKitGTK otherwise loses the selection; the arrow keys, Enter and Escape work in the menu all the same. Text boxes keep the webview's own menu.
- **Paste from the menu, and Ctrl+Shift+V,** read the clipboard with a small command of Lexi's own (`app/src-tauri/src/clipboard.rs`): GTK's clipboard on Linux; on Windows the `arboard` crate for the text and `clipboard-win`, which it is built on, for the HTML. `arboard` gives only the copied part of the HTML, and spreadsheet cells need the table around them. This departs from the plan: Tauri's clipboard plugin cannot read HTML. Only the page's own Ctrl+V comes through the webview.
- **The samples** for Word, LibreOffice, Google Docs and a web page (`app/src/lib/editor/fixtures/`) were written by Claude after what these programs produce. They are not real captures; the one for Excel, from step 11, is (copied on Windows, pasted in WSL). Obsidian has none yet. Real ones can be saved from "Show last paste" in the debug panel.
- **To check by hand in step 11:** copying to and from the real LibreOffice, and spreadsheet cells from Excel with Paste in the menu. Word waits with the Windows checks (section 4).

### 3.8 Typing aids (step 8)

A novel needs proper quotation marks and dashes, and typing them by hand is not practical. The aids are part of M2 and on by default (owner's decision, section 7).

- Straight quotes become curly quotes by their place: opening after a space, an opening bracket or the start of a paragraph; otherwise closing. An apostrophe inside or after a word is a closing single quote.
- `--` becomes an em dash and `...` becomes an ellipsis.
- Each replacement is its own undo step: Ctrl+Z right after it gives back what was typed, as in Word.
- They are on by default. One switch turns them off; it is kept with the app's settings.
- The characters are stored as themselves in the Markdown. Quote styles for other languages are not in M2.

**As built** (choices are Claude's):

- **Only what is typed changes,** also through an input method or a dead key. Pasted text, spelling corrections and text already in the file stay as they are. The rules are in the engine (`crates/lexi-core/src/typing.rs`).
- **A quote mark after a dash closes,** because speech that breaks off ("Wait—") is more common in a novel than speech that starts right after a dash.
- **A quote mark right after an opening one of the other kind opens too** ("‘Go,’ she said").
- **An apostrophe at the start of a word** ('tis, '90s) becomes an opening quote, as in Word. Ctrl+Z gives the straight one back.
- **Longer rows:** a third hyphen or a fourth dot after a change that was undone changes nothing. `....` gives an ellipsis and a full stop.
- **The switch** is in the status bar, "Smart punctuation: on". It has no key. Until step 11 it said "Curly quotes", which did not tell that it covers dashes and ellipses too (renamed by the owner).

### 3.9 Find and replace in a file (step 9)

- **Search in the engine** (PROJECT_PLAN 4.2): all matches of a text in the document's text blocks, with options for matching case and whole words. A match stays inside one paragraph. Raw blocks are not searched, so replace cannot touch what Lexi keeps as it is.
- **Find bar** above the page (Ctrl+F): the count of matches, next and previous (Enter and Shift+Enter, F3 and Shift+F3), Escape to close. Ctrl+H adds the replace row: Replace and Replace all. Replace all is one undo step.
- **Marking layer:** matches are marked without changing the page elements the engine draws. To check in this step: the CSS Custom Highlight API in both webviews. If WebKitGTK on Ubuntu 24.04 lacks it, Lexi draws rectangles over the text, as it does for the caret. M4's keyword underlines and M5's spelling underlines will use the same layer.
- In a long file only the matches near the screen need marking; the count comes from the engine.

**As built** (choices are Claude's):

- **Marks use the CSS Custom Highlight API.** WebKitGTK 2.52 on Ubuntu 24.04 has it and draws it correctly, so Lexi draws no rectangles. The layer is `app/src/lib/editor/marking.ts`; a new kind of mark needs a name there and a rule in `app.css`. Only blocks on the screen and within half a screen of it are marked. In a paragraph with many matches only that part is marked, so one very long paragraph works too.
- **What a keyboard has finds what the typing aids make of it:** a straight quote also finds curly ones, `--` a dash, `...` an ellipsis and a space a no-break space. A curly quote in the search text finds only curly ones of its kind.
- **Case** is ignored unless "Match case" is on, also outside English. Accents always count: "naive" does not find "naïve". That holds for accents stored as characters of their own too, but the two ways of storing them do not find each other.
- **Whole words:** an apostrophe ends a word, so "Anna" is found in "Anna's".
- **Replaced text** gets the formatting of the first character it replaces, and goes through the typing aids if they are on. It is put in exactly as typed: "The" replaced with "a" gives "a", not "A".
- **Replace** changes the selected match and goes to the next. If no match is selected, it only goes to the next one. After Replace all the focus is in the page, so Ctrl+Z undoes it; in a field Ctrl+Z undoes the typing there.
- **Focus:** Ctrl+S and other file commands leave the focus in the find bar, because the next letter would replace the selected match in the page. Opening another document moves it to the page.
- **The bar** sits under the toolbar and covers no text. It stays open while writing, and count and marks follow the text. Ctrl+F takes over selected text from one paragraph. Escape closes it from the page too, and leaves the match selected. Search goes round at the end of the file.
- **Find has a button** at the end of the toolbar.

Measured in WSL with a release build of the engine: finding and marking "the" in 100,000 words 20 ms (budget 100 ms); replacing all 4,597 matches 99 ms (budget 1 s); a keystroke in 50,000 words with the find bar open and matches marked 3 ms (95th percentile without the frame wait, budget 16 ms).

### 3.10 Hardening (step 10)

- **Fuzzing**, left to M2 by ADR-0010: `cargo-fuzz` targets for reading Markdown, for read–write–read settling, for the paste description from step 7, and for the header's style edit from step 5. Fuzzing needs a nightly compiler and Linux, so it runs in WSL and as a scheduled CI job, not on every pull request. The project itself stays on stable Rust (ADR-0009).
- **Budgets** measured again with the toolbar, the style and the marking layer all active, on both systems.
- Fixes for what the owner has reported while writing since step 2.

**As built** (choices are Claude's):

- **Four fuzz targets** in `fuzz/`: `read` (any text is read and written back exactly), `settle` (every block rewritten in Lexi's form keeps its content and does not change again), `paste` (any description pasted anywhere, saved, read again and undone) and `style` (any header with any style change). They check the guarantees of ADR-0010 and ADR-0012, not only that nothing crashes. `fuzz/` is a workspace of its own, so the project stays on the stable compiler.
- **When it runs:** the Fuzz workflow, weekly and by hand, 20 minutes per target; one minute per target on pull requests that change the fuzzing. The normal CI only checks that the targets compile.
- **Found by fuzzing and fixed,** each with a unit test:
  - An edited paragraph that starts with a byte order mark of its own (joined files can have one in the middle) lost its bold, italics and links on saving.
  - Editing part of a quote that ends with an empty `>` line dropped that line, and a paragraph right after it became part of the quote.
  - A later paragraph of a quote that starts with `[!` turned the quote into a callout, which Lexi cannot edit, once the paragraphs before it were removed.
  - A link with a backtick or `<` in its target was lost on saving if something later in the paragraph made a code span or HTML with it. Now only a link that cannot be written at all goes, and its text stays (ADR-0010).
  - An open HTML block such as `<script` followed by a vertical tab was not closed, so the text after it joined it.
  - A paragraph with only a vertical tab or form feed was not stored as the saved form says.
- **Found by timing large awkward files and fixed:** saving took 28 seconds when text followed a 200 KB code block that was never closed. It takes 3 ms now. All other cases tried (200 KB of brackets, nested quotes, tables, entities and so on) are read and written within 100 ms.
- **Pasted plain text** loses control characters and byte order marks, as formatted text did already. Page breaks and Word's vertical tab become line breaks, and a line break starts a new paragraph as every line of plain text does.
- **Fixes for the owner's reports:** none were open.

Fuzz result: with all fixes in, 2 million inputs to the four targets without a failure, after about 30 million during the step (WSL, 2026-12-22).

| Budget (100,000 words, keystroke in 50,000) | Limit | WSL, owner's machine | CI, Windows | CI, Ubuntu |
|---|---|---|---|---|
| Keystroke, 95th percentile without the frame wait | 16 ms | 4 ms | 2.2 ms | 6 ms |
| Open, including reading from disk | 1 s | 101 ms | 174 ms | 211 ms |
| Save | 200 ms | 25 ms | 49 ms | 35 ms |
| Find and mark a common word | 100 ms | 17 ms | 19 ms | 48 ms |
| Replace all, 4,597 matches | 1 s | 84 ms | 129 ms | 201 ms |

Measured with a release build of the engine, the toolbar, the file's style and the marks of the find bar on. The CI columns are the slowest of the last three runs of step 9. On the owner's machine Windows is not measured, because Smart App Control blocks Lexi there; that waits with the other Windows checks (section 4).

## 4. Testing

| Layer | Tests |
|---|---|
| Engine (`lexi-core`) | Unit and property tests for each new command; every new edit inverts exactly, as in M1. Fuzzing from step 10 |
| Files (`lexi-project`) | Native unit tests for reading, safe writing and the changed-on-disk check |
| View (TypeScript) | Vitest for the command table, shortcut matching, HTML-to-blocks conversion, typing-aid rules |
| Whole app | The `tauri-driver` input tests from M1, extended in each step, in CI on both systems with real key presses. Compositions are replayed as event sequences, as in M1 |
| By hand | The checklists in section 5.2, in WSL |

Playwright with a stand-in backend (PROJECT_PLAN section 7) is not added in M2: the `tauri-driver` tests already run in both real webviews.

**Checks by hand on Windows wait for a later milestone** (owner's decision, 2026-12-24). Smart App Control blocked the CI-built app twice after step 2, so the steps were already checked by hand in WSL only (owner's decision, 2026-12-21); now step 11 is too. Which milestone takes them up is not decided. Installers and signing wait until close to M10 (owner's decision, 2026-12-22).

Until then CI covers Windows: it builds the app and runs the input tests and the timing in it on every pull request. Not checked on Windows since M1:

- the system's Open and Save As dialogs, and the window's close button;
- the font list, and Georgia itself;
- copying to and from the real Word, Excel and browsers;
- input methods with what M2 added, and the zoom keys on a German keyboard (see below);
- the budgets on the owner's machine.

The steps for all of these are ready in [M2_GATE.md](../gates/M2_GATE.md), parts C and D.

**Checks by hand in other languages wait until M5** (owner's decision, 2026-12-24): rows I1 to I3 (shortcuts, Tab and scene breaks while an input method is on) and S5 (zoom keys on a German keyboard, Windows only). Until then the input tests in CI replay the events of Japanese input on both systems, also for Tab and next to a raw block; Korean and real input methods are not covered. M1's own rows for input methods and dead keys (5, 5b and 6) passed in WSL during step 11.

Known limit, from M1: the Windows input tests run on the `windows-2022` runner, whose WebView2 is older than version 150 (ADR-0011). If that runner's WebView2 is updated, the tests need the self-test mode or a fixed-version runtime; that work would be added to the step in progress.

## 5. Acceptance (step 11)

### 5.1 The chapter

The owner writes a full chapter in Lexi over real writing sessions: typing new text, revising, formatting, pasting from other programs, finding and replacing, saving and reopening. The chapter is written in WSL only (the plan first asked for a session on each system). Problems are reported as they come up; step 10 fixes them, and step 11 lists any that remain, each fixed or deferred by the owner's decision.

### 5.2 Checklists by hand

Both in WSL; on Windows they wait for a later milestone (section 4).

- The M1 checklist ([M1_GATE.md](../gates/M1_GATE.md), rows 1–9 and 5b), to show that nothing in input broke.
- The M2 checklist ([M2_GATE.md](../gates/M2_GATE.md) section 1), in the same form, with rows for each of: toolbar and shortcuts, style, raw blocks, the clipboard to and from Word or LibreOffice, typing aids, find and replace, open and save.

### 5.3 Budgets

Measured on the owner's machine with a release build of the engine, as in M1. The first two are M1's; the owner accepted the other three on 2026-12-21 (section 7).

| Budget | How it is measured |
|---|---|
| The work of a keystroke takes at most 16 ms in a 50,000-word file | As in M1 (95th percentile, without the wait for the next frame), now with the toolbar, the style and the marking layer active |
| A 100,000-word file opens within 1 second | From choosing the file to the document drawn and the caret usable, now including reading it from disk |
| A 100,000-word file saves within 200 ms | From Ctrl+S to the file replaced on disk |
| Find marks the matches within 100 ms in a 100,000-word file | From the last key in the find bar to the count shown and the matches on screen marked, for a common word |
| Replace all finishes within 1 second in a 100,000-word file | For a word with about 5,000 matches, to the page redrawn |

### 5.4 Decisions due at the end of M2

Earlier plans left these until the owner had written in the editor:

1. **Blank paragraphs:** whether a deliberately empty paragraph should survive saving (ADR-0010, M1_PLAN 3.5). **Decided** by the owner on 2026-12-23: it should. [ADR-0013](../adr/0013-blank-paragraphs.md) says how.
2. **Indent and line spacing per paragraph,** or per file only as now (PROJECT_PLAN section 10, ADR-0007). **Not decided** when M2 was closed: it stays per file until the owner has written the chapter.

### 5.5 Passing

M2 is done when the chapter is written, every checklist row passes in WSL or has an exception the owner accepts, and the budgets are met. Step 11 records the results here.

### 5.6 Results

Checked in WSL from 2026-12-22, at `1725d65`; from the second try of M1 row 2, with the fix named there as well. I1 to I3 and S5 wait until M5 (section 4).

**Closed by the owner on 2026-12-24.** Carried over, as they were open then:

- the chapter (5.1), with fixes for what the owner finds while writing it;
- the decision on indent and line spacing per paragraph (5.4), which needs the chapter;
- the checks by hand on Windows, and those in other languages (section 4).

| Row | WSL |
|---|---|
| M1, 1 | Pass |
| M1, 2 | Failed: Home on a wrapped line drew the caret at the end of the line above. The place in the text was right. WebKitGTK also gives the first character of a line a box without width on the line above, and Lexi took that one. Fixed, with an input test. Pass when checked again on 2026-12-23 |
| M1, 3 to 9 and 5b | Pass |
| F1 to F6 | Pass; F6 with the build that keeps blank paragraphs (ADR-0013) |
| T1, T2, T4, T5 | Pass |
| T3 | Pass, except that Alt+Down did the same as Down. The guide was wrong: WebKitGTK opens a list with Space, and Alt+Down only moves through the closed one. Lexi leaves this to each system (Claude's choice). Choosing from the list opened with Space was checked by Claude with real key presses |
| S1 to S4 | Pass |
| R1 to R4 | Pass |
| C1 | Failed: a space next to formatted text from LibreOffice was missing. Fixed (section 3.7, "Lost spaces"), with tests, and checked by Claude with the real LibreOffice and key presses. Pass when checked again on 2026-12-23. The table arrived as paragraphs, as planned for 1.0 |
| C2 | Pass |
| C3 | Pass, with cells from Excel on Windows. Copying in LibreOffice Calc crashed WSL's display server (WSLg 1.0.79), not Lexi. On an invisible display Calc's cells pasted the same with Ctrl+V and from the menu (checked by Claude) |
| C4, C5 | Pass |
| A1 to A5 | Pass. In A2 the switch was called "Curly quotes", though it covers dashes and ellipses too; renamed "Smart punctuation" |
| Budgets | Pass, in the release build of `fcbd5db`. A keystroke in 50,000 words with the find bar open: median 3 ms, 95th percentile 3 ms, longest 8 ms (limit 16 ms). In 100,000 words: find 7 ms (100 ms), replace all of 4,597 matches 71 ms (1 s), save 20 ms (200 ms), open a file 73 ms (1 s) |

## 6. Risks in this milestone

| Risk | Response |
|---|---|
| Pasted HTML from Word is messy and differs between versions | Take only text and the essentials; test against saved real samples; Paste as plain text always works |
| A change to the view breaks input methods again, as the M1 gate found | The composition tests in CI; the M1 checklist again in step 11; the input event log for diagnosis |
| The marking layer costs too much in long files, or WebKitGTK lacks the highlight API | Mark only matches near the screen; fall back to drawn rectangles; the find budgets catch it |
| Editing the YAML header damages what other tools wrote there | Only the `style` lines change; property tests on arbitrary headers; fuzzing in step 10 |
| The owner loses text while testing, before crash recovery exists (M3) | Safe writes, the unsaved-text warning and autosave from step 2 |
| The webview's own shortcuts differ per system and one is missed | Checked in step 1 on both; an input test presses each known one |
| The Windows CI runner's WebView2 is updated past version 149 | The self-test mode or a fixed-version runtime (section 4) |
| A fault that only shows on Windows stays unseen while the checks by hand there wait | CI runs the input tests in the real Windows app on every pull request; section 4 lists what they do not cover |
| Only WSLg has been tried on Linux | Unchanged in M2; a real Linux desktop belongs to release testing in M3 (ADR-0011) |
| The scope grows: twelve steps is larger than M1 | Steps 8 and 6 are the smallest and can move after the chapter if the owner prefers |

## 7. Owner answers (2026-12-21)

| Question | Answer |
|---|---|
| Files are in M3, but the chapter needs saving. Pull open and save forward, and autosave? | Yes to both: New, Open, Save and Save As for one file, and autosave of a named file with the check for changes made by other programs (3.2) |
| Undo after typing over a selection: one step as in Word, or two as in M1? | One step (3.3) |
| Typing aids (curly quotes, dashes, ellipses), which PROJECT_PLAN does not name: part of M2, and on by default? | Yes, and on by default (3.8) |
| The three new budgets: save within 200 ms, find within 100 ms, replace all within 1 second, each in a 100,000-word file? | Accepted (5.3) |
| What should Tab do in the page? | Nothing; indent comes from the file's style (3.3) |
| Dragging selected text with the mouse in M2? | Left out of M2 |
| Search with regular expressions in M2? | Left out; plain text with match case and whole words (3.9) |

Still to come from the owner during M2: ADR-0012 at the start of step 5 (3.5), and the two decisions due at the end (5.4).
