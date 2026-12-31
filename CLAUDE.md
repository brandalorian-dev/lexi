# Lexi: notes for Claude Code

Lexi is a free, open-source, single-user desktop word processor for large creative writing projects (Apache-2.0). One developer works on it with Claude Code.

- Plan: `docs/plans/PROJECT_PLAN.md` (milestones M0–M10). Each milestone has its own `docs/plans/M<n>_PLAN.md`.
- Decisions: `docs/adr/`. Follow the accepted ones; propose a new record instead of quietly departing from one.
- Status: M0, M1, M2 (the editor) and M3 (projects and Explorer) are done; `docs/plans/M2_PLAN.md` section 5.6 lists what M2 carried over, such as the owner's chapter. M3 was published as version 0.1; its steps 13 and 15 (style per paragraph) and 14 (Windows by hand) came after that, and all are done (`docs/plans/M3_PLAN.md`). M4 (Compendium and linking, `docs/plans/M4_PLAN.md`) is under way: its plan says which steps are done. Work goes on one pull request per step. Steps 1 and 2 of M8 (`docs/plans/M8_PLAN.md`: the vocabulary pack format and `lexi pack`) are done already.
- Source summary from the owner: `docs/PROJECT_SUMMARY.md`.

## Rules

- **Never commit anything under `docs/standards/`.** It holds third-party OASIS and W3C documents, git-ignored and fetched by `node scripts/fetch-standards.mjs`.
- Ask the owner before committing, pushing, opening pull requests or creating anything on GitHub.
- One pull request per milestone step. When pull requests are stacked (one based on another's branch), change the next one's base to `main` before deleting a merged branch: deleting a base branch closes the pull requests that target it.
- Mark decisions you make yourself as Claude's, so the owner can overrule them.
- Supported systems are Windows (WebView2) and Linux (WebKitGTK). macOS is out of scope until after 1.0, but do not add Windows-only code where a portable way exists.
- No Chromium-only web APIs (for example `EditContext`): the interface must work in WebKitGTK.
- Text input follows ADR-0011: the engine is the only source of truth, and the editor view must not rely on any one order of composition events (WebKitGTK with Fcitx sends no `compositionstart`). Add an input test for each new event sequence found; the debug panel's (Ctrl+Shift+D, or `LEXI_DEBUG=1`) "Log input events" shows what a webview sends. `docs/gates/M1_GATE.md` is the checklist by hand for input changes; the owner has deferred checks by hand in other languages (input methods, other keyboards) until M5, so do not ask for those rows before then.
- Shortcuts, toolbar buttons and menu items come from the command table, `app/src/lib/commands.ts`; do not handle a command's key anywhere else.
- Files are written only through `lexi_project::file::write` (safe replace, changed-on-disk check). Opening, switching and closing documents goes through `Tabs` in `app/src/lib/tabs.ts`, and anything that replaces a document's text through its `DocumentFile` in `app/src/lib/files.ts`, never straight to `load`, or autosave could write it over the user's file. The window has two halves (split view), each with a page and tabs; `Tabs` knows which one is used (`half`), and everything outside the pages follows that one. Opening and leaving a project goes through `Projects` in `app/src/lib/projects.ts`.
- A tab holds a text or a view (M4_PLAN 3.9), such as the details of a file. In `Tabs` a view points to the text tab whose document it shows, and that one may have no place in a row: use `texts` for whatever concerns files, and `tabs` only for the rows. What the details need comes from the document (`DetailedDocument` in `app/src/lib/editor/document.ts`), never from the page, which may show something else. `DetailsPanel` can show twice at once, so its ids are made with `panelIds.ts`.
- The cards of a folder (M4_PLAN 3.10, `cards.ts`, `Cards.svelte`) are the items of the tree. They share its selection, commands and operations in `Projects`, whose `inCards` says whether the user goes on in the cards or in the tree: the focus, the field for a name and what is selected after an operation follow it. A cards tab in `Tabs` has a folder, and may have no document (`text` is null); `attach` opens that of the selected card behind it. The abstract and tags of a folder, or of a file on its card, change through `Projects.setAbout`.
- Files and folders in a project are created, renamed, moved, archived and deleted only through the operations in `crates/lexi-project/src/operations.rs`. Each change to the disk there has `before_change()` in front of it, so the tests can stop at it. An operation that can be undone runs inside `undoable` (`operations/undo.rs`), with all folders whose order it can change. The interface runs them through `Projects`, and those that touch existing items inside `Tabs.relocate`, which saves the open files first, holds autosave and lets the tabs follow.
- What other programs change on disk comes in through `Projects.diskChanged` (from the watcher, `app/src-tauri/src/watch.rs`, and through `windowFocused` when the window gets the focus): it reads the tree again and calls `Tabs.look`, which compares each open file (`DocumentFile.look`). An event only says that something changed; never act on what it says.
- What files say about themselves, where links lead and what links to a file comes from the index (`crates/lexi-project/src/index.rs`; `Indexes` in `app/src-tauri/src/index.rs` keeps one for each open project). It follows each reading of the tree and each file Lexi writes, in the background; a command that renames, moves or deletes files holds `Indexes::operating` meanwhile, because Windows refuses that for a folder with an open file in it. Do not feed the index events, and do not work out anywhere else what a link means (`Index::resolve`) or how to write one (`Index::target_for`).
- Links follow the files they lead to (M4_PLAN 3.4). Whatever renames, moves, archives, restores or creates files in a project runs inside `Project::following` (`crates/lexi-project/src/operations/links.rs`; `follow` in `app/src-tauri/src/projects.rs`) and tells it with `announce` what will move before it changes the disk; that writes `.lexi/links.json`, from which an operation that was stopped is finished when the project opens. In the interface `Tabs.relocate` gives it the links in open documents and lets those follow with their undo history (`Editor::follow_links`), never by loading the text again.
- When an entry gets another name, is archived or deleted, or a rank changes (M4_PLAN 3.4, step 5c), `Projects` asks (`changeNames`, `changeRank`, `RenameDialog.svelte`) and runs one operation, `Project::change_entries` (`operations/rework.rs`), which also changes the words of links or takes links away. What names and linked words become is worked out only in `app/src/lib/renaming.ts`; the engine gets plain lists of words (`Rework` in `lexi-core`). Undo and crash recovery go through the same journal and `Undo` as following links.
- What a file says about itself (abstract, tags, keywords, links in the header) is changed in one of two ways: through its document if it is open (`changeMetadata` of the document, `Tabs.changeDocument` for one that is not at hand), and otherwise on disk through `Project::change_metadata` (`operations/metadata.rs`). The Information pane (`DetailsPanel.svelte`, `details.ts`) asks the index what links lead where (`Projects.lookUp`) and asks again on the event `index-changed`. The folder decides the type of an entry and its form: `Group::of` and `Form::of` in `crates/lexi-project/src/details.rs`, nowhere else. Both need the name of the project's Compendium (`Project::compendium`), which the user can change: never write "Compendium" as a path or a label outside `project.rs`.
- The forms follow `docs/profiles`, which holds the owner's decisions (ADR-0019 has the format). Their fields are in `app/src/lib/forms.ts`, ranks and titles in `titles.ts`, and what follows from what among names in `names.ts`; the headings of a new page, the ready-made kinds of names and of relationships are in `lexi-project` (`details.rs`, `name_kinds.rs`, `relationships.rs`). Two kinds of relationships can share a name between other types of entries, so `otherSide` needs the types of both. Groups in a form go by where they show (`groupPlaces` in `forms.ts`), which is not their number in the file while an empty one stands among them. Nothing in the forms may come from vocabulary packs (owner's decision). `lexi.yaml` is changed only through `Project::change_settings`.
- Moments (ADR-0019, M4_PLAN 3.6): the list is in `lexi.yaml`, and scenes and folders have one by a tag. The list, and a moment's name everywhere, change only through `Project::change_moments` (`operations/moments.rs`; `Projects.changeMoments`), and when something takes place through `Project::set_moment`, or `setMoment` of its document if it is open. What held when is worked out in `app/src/lib/moments.ts` and nowhere else in the interface: a name or link with `until` is over, so whatever is made from names uses only those that `isCurrent`. Links in a header are told apart by kind and times together (`Bond`).
- Links in the text (M4_PLAN 3.7): the page tells what happens to them through `PageLinks` (`app/src/lib/editor/linking.ts`), and `TextLinks.svelte` does what follows for both halves: the list after `[[` (`links.ts`), the card (`card.ts`), following, and which links lead nowhere. What is typed after `[[` is ordinary text in the engine until something is chosen; keep it so, and give the list no key that belongs to an input method. A link leads to a file (`link`) or to a web address (`web`), never both; Lexi does not open addresses. When a scene takes place is `momentOf` in `moments.ts`.
- Names and keywords in the text (M4_PLAN 3.8): what is found is decided in `crates/lexi-core/src/keywords.rs`, and which words an entry has, with the role of each, in `Index::words` (`crates/lexi-project/src/mentions.rs`), nowhere else. The page asks for a block only when it is about to show (`app/src/lib/editor/mentions.ts`). They are no elements in the page, so the mouse finds them by place (`mentionUnder` in `linking.ts`). Which file mentions what is read through `Indexes::ask_mentions`, which takes turns with operations as the index does.
- Unsaved text is copied for after a crash by `DocumentFile` (`copySoon`), through `app/src/lib/recovery.ts` to `app/src-tauri/src/recovery.rs`. Whatever lets a document's text go for good must call its `dropCopy`, or the text is offered again at the next start; closing for any other reason must not.
- Dragging with the mouse goes through `app/src/lib/drag.ts` (pointer events), not the webview's drag and drop.
- The Explorer has only the rows near what shows in the page (`partsOf` in `app/src/lib/project.ts`), and those it must keep: the current one and the field for a name. Find an item through the rows' data, not through the page; to bring its row, make it the current one.
- Speed (M3_PLAN section 5.3, measured by `budgets.e2e.js` with a release build). On Linux the webview draws without the graphics card (`app/src-tauri/src/webview.rs`): where one is only imitated, as in WSL and many virtual machines, each frame took 30 to 90 ms more. That must be settled before the webview starts, so Lexi starts itself once more in the same process with `WEBKIT_DISABLE_COMPOSITING_MODE=1`; set later, through the webview's settings, the mouse wheel stops working. `LEXI_GPU=1` leaves the choice to the webview. When something in the window is slow, find out first whether the time goes into Lexi's work or into the webview's drawing (`made` and `painted` in that suite).
- What the files of a project look like without a style of their own comes from `lexi.yaml`: it is changed through `Projects.setStyle`, and `Tabs` gives it to each document (`setDefaults`). It is never written into a file. What a single paragraph has of its own (ADR-0016, ADR-0017) is part of its `Format` in `lexi-core`, with the alignment. Anything that hides, shows or resizes what is around the page goes through `changeLayout` in `app/src/App.svelte`, which keeps the reader's place.
- Text files use LF line endings (`.gitattributes`). Files written by Windows tools must be converted back to LF before committing.
- What is built into the app must have its license notice in it: `scripts/licenses.mjs` collects them in each `pnpm build` and stops at a license it does not know. Look at the license before adding it to the list there. Anything else that is added, such as a font or a picture, goes in by hand there and in `NOTICE`.
- No network access from the app, except opening a saved web page in Research. No telemetry.

## Layout

```
crates/lexi-core     document model, edits, undo, Markdown dialect; pure Rust, no file or network access
crates/lexi-wasm     WebAssembly binding of lexi-core for the editor view
crates/lexi-project  project folders, ordering, index, snapshots, search
crates/lexi-export   compile to TXT, ODT, EPUB, PDF
crates/lexi-import   import Markdown, text, ODT, DOCX
crates/lexi-vocab    vocabulary datapacks and the bundled dictionary
crates/lexi-cli      `lexi` command-line tool (pack authoring, checks)
app/src-tauri        Tauri 2 shell, commands and file watcher
app/src              Svelte 5 + TypeScript interface; app/src/lib/editor is the editor view
packs/sample         a vocabulary pack with every feature of the format; the guide is docs/packs.md
scripts/             development scripts (Node)
fuzz/                fuzz targets for the engine and projects; a workspace of its own (nightly compiler, Linux)
```

`lexi-core` must stay free of I/O so it builds for both native and `wasm32-unknown-unknown`.

## Commands

Run from the repository root unless noted.

```sh
# The seven crates (the workspace's default members; the Tauri shell is left out)
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build -p lexi-core -p lexi-wasm --target wasm32-unknown-unknown

cargo run -q -p lexi-cli -- pack check packs/sample   # the pack tool: new, check, show, build

# Interface and app shell
pnpm --dir app install
pnpm --dir app wasm                               # engine package for the interface (pnpm dev and build run it too)
pnpm --dir app check                              # svelte-check
pnpm --dir app test                               # Vitest
pnpm --dir app tauri dev                          # run the app
pnpm --dir app tauri build --debug --no-bundle    # build with the interface embedded
cargo clippy -p lexi-app --all-targets -- -D warnings
pnpm --dir app e2e                                # input tests and timing in the built app (below)
```

Releases (0.1.0 for Linux only, from 0.1.1 on also the unsigned Windows app): the version is in `Cargo.toml` and `app/package.json` (then `cargo metadata` for both `Cargo.lock` files). `.github/workflows/downloads.yml` builds and packs the downloads (`scripts/package.sh`); for a tag `v<version>` it also makes a draft of the release, which the owner publishes. What works and what does not is in `scripts/readme/all.txt`, with the parts about each system next to it: update them with each version.

Fuzzing (Linux or WSL) needs the nightly toolchain named in `.github/workflows/fuzz.yml` and `cargo install cargo-fuzz --locked`. Targets: `read`, `settle`, `paste`, `links` (with `markdown.dict`) and `style`, `metadata`, `pack`, `entries` and `project` (with `yaml.dict`; run `project` with `-len_control=0`, and under `taskset -c 0`, which makes it several times faster). From `fuzz/`: `cargo +nightly-2026-12-15 fuzz run settle -- -dict=markdown.dict -max_total_time=60`. In WSL its clock can jump and end the run early: use `timeout -s INT 60 …` instead of `-max_total_time`. CI runs them weekly. Write a unit test for whatever they find.

Input tests (`app/e2e/`, WebdriverIO through `tauri-driver`) drive the debug build in `target/debug/` with real key presses, then run the timing harness and log its numbers. They need `cargo install tauri-driver --version 2.2.0 --locked` and the webview's driver: `WebKitWebDriver` on PATH on Linux (package `webkit2gtk-driver`), or `msedgedriver.exe` matching the WebView2 runtime on Windows, named by `LEXI_NATIVE_DRIVER`. `LEXI_APP` overrides the app's path. `LEXI_OPEN` names the file the app opens at start (by hand: `lexi-app path/to/file.md`, or the folder of a project). `LEXI_SAMPLE` names a folder with the large sample project (`cargo run --release -p lexi-project --example sample_project -- FOLDER`), in a copy of which `budgets.e2e.js` measures the budgets of M3; without it that suite is skipped. In a tree as long as that one a test reaches a row by scrolling to it (`walk` there). `LEXI_DATA` names the folder for Lexi's records of projects; the tests set it to an empty one. In WSL without sudo, `apt-get download webkit2gtk-driver` and `dpkg -x` it into a folder put on PATH; run on the WSLg display (xvfb is not installed). Once Fcitx is installed it becomes every GTK app's input method, and with the owner's shared input state a running Fcitx in Japanese mode swallows the tests' key presses: run them with `GTK_IM_MODULE=gtk-im-context-simple`. After a right click, WebKitWebDriver ignores Shift and keeps the right button down: in a suite, tests that drag come before those that right-click. Its `getText` returns nothing for elements with `text-overflow: ellipsis`. On Windows a paste event carries no data until the driver has clicked in the window once: a test that pastes clicks in the page first. Tests find the page as `.current .editor`, that of the half in use; the suites for writing run once more in the right half, through the files in `app/e2e/specs/right/`.

Smoke test (opens the window, exits 0 once the interface and the WebAssembly engine have loaded, 1 if the engine failed or after 30 s): set `LEXI_SMOKE=1` and run `target/debug/lexi-app`.

The engine package (`app/src/lib/engine/pkg/`, git-ignored) is built by `scripts/build-wasm.mjs`, which needs the `wasm-bindgen` tool at exactly the version of the `wasm-bindgen` crate in `Cargo.lock`: `cargo install wasm-bindgen-cli --version <version> --locked`. `pnpm check` and `pnpm test` need the package built first.

## Environment notes

- **Windows: Smart App Control blocks build scripts of Tauri's dependencies** (os error 4551), so `lexi-app` cannot be built natively. The seven crates build natively, but Smart App Control may also block their freshly built test binaries, without warning and not every time. When it does, run the crate checks in WSL against the Windows checkout with a WSL build folder: `wsl.exe -d Ubuntu-24.04 -e bash -lc 'cd /mnt/c/Users/rossb/Home/Code/Claude/lexi && CARGO_TARGET_DIR=$HOME/.cache/lexi-wintree-target cargo test'`. Build and run the app in WSL; CI covers Windows app builds. Smart App Control also blocks the CI-built app, so checks by hand on Windows are done in Windows Sandbox, as step 14 of M3, after version 0.1 (M3_PLAN 3.11): do not ask for them before; WSL and CI are enough until then. Smart App Control also blocks installing the `wasm-bindgen` tool, so the engine package, and with it `pnpm check` and `pnpm test`, are built and run in WSL too.
- WSL Ubuntu-24.04 has Rust, Node 26, the WebKitGTK packages, and pnpm 12.21.0 in `~/.local/bin` (no Corepack on Node 26). Run commands with `wsl.exe -d Ubuntu-24.04 -e bash -lc '...'` so the login PATH finds that pnpm, not the Windows one. Build from the WSL clone at `~/code/lexi` (cloned from GitHub; `git pull` to update), never from the Windows checkout: its `node_modules` holds Windows binaries. To try uncommitted changes, push a branch and check it out in the clone.
- The frontend uses TypeScript 6: svelte-check's TypeScript 7 support is still experimental.
- The GitHub CLI is at `C:\Program Files\GitHub CLI\gh.exe` and may not be on the Bash PATH.
