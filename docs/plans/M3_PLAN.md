# M3 plan: Projects and Explorer (0.1)

Status: **closed** by the owner on 2026-12-28. Questions answered by the owner on 2026-12-24 (section 7). Step 1 done: [ADR-0014](../adr/0014-project-format.md) accepted. Steps 1 to 12 done: all checks by hand for version 0.1 ([M3_GATE](../gates/M3_GATE.md) parts A to C) passed on 2026-12-27. [Version 0.1](https://github.com/brandalorian-dev/lexi/releases/tag/v0.1.0) was published the same day (#49). Steps 13 and 14 were added on 2026-12-27 and come after it. Step 13 is done (#50, 3.12), and so is step 14 (#52, 3.11), whose checks by hand on Windows passed on 2026-12-28. Step 15 was added and done that day (#53, 3.13). With that all steps are done. Between steps 4 and 5, steps 1 and 2 of [M8](M8_PLAN.md) were done (owner's decision, 2026-12-24). Parent: [PROJECT_PLAN.md](PROJECT_PLAN.md), sections 4.4 and 5.

## 1. Goal

Turn the editor for one file into a program for a whole book project: a folder of files shown in the Explorer, where scenes and chapters are created, renamed, reordered, moved, archived and deleted, and where text is safe without thinking about saving.

**Done when:** the owner can write in a project day to day in WSL, the budgets in 5.3 are met, and version 0.1 is published for Linux. On Windows the same is shown by the tests in CI, until the owner checks the Windows app by hand in step 14 (owner's decision, 2026-12-27; before, these checks had no date).

**Not in M3:**

- Abstract, keywords, links, template fields, the index, the Outline viewer (M4). M3 only reads and writes a file's title.
- Project-wide find, snapshots (M5). Combining a manuscript into one text (M6). Importing a folder or an Obsidian vault, and viewers for images and PDFs (M7).
- Word counts of a manuscript, targets and statistics (after 1.0).
- The same file in both halves of the split view, and extras in focus mode (owner's decisions, section 7).
- Installers and signing (close to M10). A published Windows app.

## 2. Steps

The owner can write in a project from step 6 on.

| Step | Delivers | Checked by |
|---|---|---|
| 0 | This plan, and the owner's answers in section 7 | Owner review |
| 1 | **Project format:** decision record ADR-0014; reading and creating a project, reading its tree and order; a script that makes the large sample project | Owner accepts the record; unit and property tests |
| 2 | **File operations in the backend:** create, rename, move, reorder, archive, restore, delete, each for one or several items | Property tests: after any series of operations, also when stopped halfway, no file is lost |
| 3 | **Several open documents, in tabs:** a document is separated from the page that shows it, so that switching files keeps undo and caret | All existing tests pass; input tests for tabs |
| 4 | **Open a project:** New Project, Open Project; the start screen with the recent projects; the Explorer shows the tree and opens files | Input tests on both systems |
| 5 | **Work in the Explorer:** selecting one or several items; create, rename, archive, restore, delete, by menu and keys | Input tests |
| 6 | **Reorder and move:** by dragging and with the keyboard, with undo of the last operation | Input tests with a real mouse drag |
| 7 | **File watcher:** changes made by other programs appear in the Explorer and in open files | Tests that change files behind Lexi's back |
| 8 | **Crash recovery:** text that is not on disk yet survives a crash; one project cannot be open twice | A test that kills the app while there is unsaved text |
| 9 | **Layout and project style:** panes that can be resized and hidden, focus mode, the word count in the status bar, a default style for the project | Unit tests for counting; input tests |
| 10 | **Split view:** two files next to each other | The input tests run in both halves |
| 11 | **Hardening:** budgets with the large sample project, fuzzing of the project files, fixes | Budgets logged; fuzz job clean |
| 12 | **Acceptance and 0.1:** the checklist by hand in WSL, the owner's chapter, a short check on a real Linux desktop, license notices, the published Linux app | Owner decision |
| 13 | **Style per paragraph,** after 0.1: indents, line spacing and space after for single paragraphs, for letters and poems ([ADR-0016](../adr/0016-style-per-paragraph.md)) | Property tests and fuzzing of the format; input tests |
| 14 | **Windows by hand:** the real Windows app in Windows Sandbox, on the owner's computer, and what has to be fixed there | The owner's checklist, [M3_GATE](../gates/M3_GATE.md) part D |
| 15 | **Font and size per paragraph** ([ADR-0017](../adr/0017-font-per-paragraph.md)), asked for by the owner in step 14 | As for step 13, and the budgets again |

Each step is one pull request. Claude asks before committing, pushing or opening one.

## 3. Details

Choices in this section are Claude's unless marked otherwise; the owner may overrule them.

### 3.1 Project format (step 1)

[ADR-0014](../adr/0014-project-format.md) fixes this. The outline comes from PROJECT_PLAN 4.4:

```
My Series/
  lexi.yaml                      format: 1, name: My Series
  Publications/
    Book One/                    a manuscript: any folder directly in Publications
      folder.yaml                the order
      Part One/                  folders inside a manuscript, as deep as wanted
      The storm.md
  Compendium/ Settings, Characters/Major, Characters/Minor, Organizations, Systems, Themes
  Research/
  Archive/
```

- **Fixed folders:** the four at the top and those of the Compendium cannot be renamed, moved or deleted in Lexi. If one is missing, for example because a sync program dropped an empty folder, the Explorer still shows it and Lexi makes it when something is put in it.
- **Order:** `folder.yaml` lists the names in a folder in order. Names that are listed but not there are skipped; files that are there but not listed come last, by name. So a file added by another program always shows, and a damaged list never hides one. Folders in Publications have their own order from the start. Elsewhere files are sorted by name until something is dragged to a new place; "Sort by name" goes back (owner's decision).
- **Unknown content is kept:** Lexi changes only its own lines in `lexi.yaml` and `folder.yaml`, as ADR-0012 does for the style. If one cannot be read, the project still opens, Lexi says so and does not write to that file.
- **A project made by a newer Lexi** (`format` above 1) is not opened, with a message.
- **Names** (owner's decision): a file has one name, and the Explorer shows it. It is the file name without `.md`. If the name has characters a file name cannot have, such as "Who is there?", the file gets the nearest possible name and the full one is kept as `title` in its header.
- **Names that work on both systems:** Lexi refuses or replaces what Windows does not allow, also on Linux, and treats "Storm" and "storm" as the same name. Otherwise a project could not be moved between the two.
- **What the Explorer shows:** all files except hidden ones, `lexi.yaml` and `folder.yaml`. Files that are not Markdown can be moved, archived and deleted, but opening them waits for M7. Links to folders are shown but not followed.
- **Large sample project:** about 5 novels, 2,000 files and 1 million words of made-up text, generated by a script and not committed.

**As built** (choices are Claude's):

- **Where:** in `lexi-project`, `project.rs` creates, opens and reads projects, `names.rs` turns names into file names and sorts them, and `settings.rs` reads and writes the two YAML files. Changing one entry of a YAML text is now `yaml.rs` in `lexi-core`, taken out of the code for the style, which uses it too.
- **When a title counts:** only if it leads to the name on disk. A `title` that another program wrote for its own use is not shown and not changed.
- **More characters are replaced** than Windows requires: also `#`, `^`, `[`, `]` and `|`, because they have a meaning in links (M4).
- **The first manuscript** of a new project holds an empty "Chapter 1".
- **Found on the way:** a comment after a quoted value in the header (`font: "Times" # for the agent`) was lost when that setting was changed. Fixed, with a test.
- **Found by the code review:** eleven cases in which a folder was shown twice, without a name or not at all, a damaged `lexi.yaml` kept a project from opening or went unreported, or a YAML entry could not be changed or lost its comment. All fixed, with tests.
- **The sample project:** `cargo run --release -p lexi-project --example sample_project -- FOLDER`. It has 2,000 files and 1.03 million words. Reading its tree, with all titles, takes 14 ms in WSL once the files are in the system's cache.

### 3.2 File operations (step 2)

All in `lexi-project`, tested without the interface.

- **Inside the project only:** every operation takes paths relative to the project and refuses anything that leads outside it.
- **Nothing is overwritten.** If the name is taken, a move adds a number and a rename is refused with a message.
- **Several items:** they are moved, archived or deleted together and keep their order. An item inside a selected folder goes with the folder. If one fails, for example because another program holds it, the rest is left alone and Lexi says what was done and what was not.
- **Order of work:** a rename touches the file and `folder.yaml`. The list first gets the new name next to the old one, then the file is renamed, then the old name goes. Stopping at any point leaves every file in place and in order.
- **Archive** moves a file or folder into `Archive/`, and records in `Archive/folder.yaml` where it came from. **Restore** puts it back there, next to its old neighbour if that still exists.
- **Delete** sends it to the system's recycle bin (the `trash` crate, MIT) after one question that names what goes (owner's decision). Where there is no recycle bin, as on some network drives, Lexi says so and offers the Archive instead; it never deletes for good.
- **Links between files** do not exist until M4. Rewriting them on a rename is added to these operations then.

**As built** (choices are Claude's):

- **Where:** `operations.rs` in `lexi-project`. Changing a file's title is `with_title` in `lexi-core`. The interface uses `create_file` from step 4 on, the others from step 5.
- **Checked before anything changes:** every path, the target and the free names. Hidden files, `lexi.yaml`, `folder.yaml` and the fixed folders are refused, and so is a path through a link to another folder. The link itself can be moved.
- **Nothing is overwritten** also holds if another program makes the file at the last moment: the system itself refuses the rename. Only on drives where Linux cannot do that, such as Windows folders in WSL, Lexi looks first, which leaves an instant in between.
- **New files:** a taken name is refused, as for a rename. Without a place, a new item comes last.
- **Dragging to a place** in a folder sorted by name makes its order the user's own. "Sort by name" takes the order away again; in Publications it sorts the list once.
- **A numbered item** is "The storm 2.md", and a full name gets the number too: "Who is there? 2". Only where a full name is too long for that is it left out, with a notice.
- **Files that are not Markdown** have no title, so a name that cannot be on disk as typed is changed with a notice. A long one keeps its ending.
- **Links to files:** a rename or move touches only the link. A full name is not written, because it would go into the file the link leads to; Lexi gives a notice.
- **The Archive's records** follow when the folder an item came from, its old neighbour or the archived item itself is renamed or moved in Lexi. If the old neighbour is archived too, the item goes behind the neighbour's neighbour. An item whose old folder is gone, or that Lexi did not archive, is not restored: it has to be moved by hand. A record has one entry more than in the first version of ADR-0014: `was`, the old name of an item that got a number in the Archive. Restore gives that name back if it is free.
- **A deleted item keeps its place in the order**, so it is back there if the system restores it from the recycle bin.
- **A damaged `folder.yaml`** is not written to. Files can still be renamed and moved, and Lexi reports that the order was not kept, or the full name of the folder. Reordering and "Sort by name" in that folder are refused, and so is archiving if the damaged file is the Archive's. If such a file still says where archived items came from, and a rename, a move or restoring would have to change that, it is done and Lexi says that it could not keep track.
- **The recycle bin:** the `trash` library only recycles. Where it cannot, it fails and the file stays, on Windows too. On Linux it would copy a folder from another drive to the bin and then delete it piece by piece; Lexi looks first, and refuses if the folder cannot simply be moved.
- **Tests:** 300 random series of operations on each run, each operation stopped at a random change to the disk or not at all. After each one, every file is there exactly once, is shown, and the untouched ones are in their old order. One test uses the real recycle bin and takes its file out again.
- **Found by the code review:** fourteen cases, among them restored items in the wrong place or folder, long paths on Windows, a change of case on drives that ignore it, and files that had taken the name of a fixed folder. All fixed, with tests.
- **For later steps:** a rename can change the title in the file's header, so step 5 has to do the same in a document that is open.

### 3.3 Several open documents, in tabs (step 3)

Today the page holds the one document, and `DocumentFile` holds the one file. Both are split:

- **A document** is the engine's editor with its undo history, the file it belongs to, its autosave and its caret and scroll position. **A page** shows one document at a time.
- **Tabs** (owner's decision) are above the page. A document stays in memory as long as its tab is open, so going back to it finds undo, caret and place as they were.
- **A temporary tab** (owner's decision): a click in the Explorer opens a file in one tab with its name in italics, which the next click reuses. Typing in it, double-clicking the file or the tab, or opening the file with Enter keeps it. A file that has a tab already is shown there.
- **Keys and mouse:** Ctrl+Tab and Ctrl+Shift+Tab go through the tabs, Ctrl+W or a middle click closes one, and tabs can be dragged into another order. When there is no room for all, the row scrolls and a list shows the rest.
- **Closing a tab** saves its file first. Lexi asks only if that fails or if the text has no file. Without any tab the page is empty and says how to open a file.
- **New and Open** no longer replace the document but open a tab.
- **A failed save** or a conflict stays with its document. The tab and the Explorer mark it, and closing the window asks about each.
- `DocumentFile` remains the only way to replace a document (the rule in `CLAUDE.md`).

This is the step with the most risk for what already works. Apart from the tabs it changes no behaviour, and the M2 suites must pass, changed only where they expect New and Open to replace the document. If the step gets too large for one pull request, the separation comes first and the tabs second.

**As built** (choices are Claude's):

- **Where:** `document.ts` is the document with its undo history, caret and place; `view.ts` is the page and shows one of them; `DocumentFile` in `files.ts` belongs to one document; `tabs.ts` has the rules for opening, switching and closing, without the interface; `TabBar.svelte` is the row. All commands for files and tabs go through `Tabs`, one at a time.
- **Where a tab opens:** behind the shown one. It takes the place of an untitled text that nobody has written in. Closing the shown tab shows the one behind it, or else the one before.
- **The start** is an untitled tab, as before, until step 4 brings the start screen.
- **Untitled texts** are numbered: "Untitled", "Untitled 2".
- **The same file is never open twice,** also when it is reached by another path, a link, or other capitals on a drive that ignores them. Save As to a file that another tab has is refused, because the two would write over each other.
- **A question about a text shows that text first.** Closing the window saves all files, and asks one by one about those it cannot save. If the user cancels, everything stays open.
- **Marks in a tab:** a dot for changes that are not on disk, a red exclamation mark for a file that is not being saved, with the reason when the mouse rests on it.
- **The temporary tab** works and is tested, but nothing opens one until the Explorer does (step 4). A file with a conflict also makes it stay.
- **Showing a tab again** draws nothing anew: 50,000 words take 66 ms in WSL. If the engine crashes in a document, its text still shows after switching tabs.
- **Holding Ctrl+W or Ctrl+N** closes or opens only one tab. Holding Ctrl+Tab goes on through the tabs.
- **When the row is full** it scrolls with the mouse wheel, and an arrow at its end lists all open files. The list is the same kind of menu as the right-click menu (`Menu.svelte`), so the focus stays in the text.
- **Found on the way:** WebKitGTK does not name the Tab key when Shift is held, so shortcuts find it by its place on the keyboard.

### 3.4 Opening a project (step 4)

- **New Project** asks for a name, a place and the name of the first manuscript, and makes the folders with one empty file.
- **Open Project** picks the folder. A folder without `lexi.yaml` is refused with an explanation; turning an existing folder into a project is import (M7). Until then, files can be copied into a project with the file manager.
- **At start** Lexi always shows a start screen with New Project, Open Project, the recent projects, and New and Open for a single file (owner's decision). A recent project that is gone is marked. Only a file or project named on the command line skips the screen.
- **Opening a project** brings back its tabs, with the file, the caret and the place where you stopped. A tab's file is only read when it is shown, so many tabs do not slow the start.
- **Single files still work** as in M2, also from the command line. If the file named there belongs to a project, that project opens with the file.
- **New (Ctrl+N)** makes a file in the project, after the selected one, and asks for its name in the tree. Such a file has a place on disk from the start, so autosave covers it from the first word. Without a project it is an untitled document as now.
- **What Lexi remembers** (recent projects, tabs, open folders, pane widths) stays in the app's own storage on this computer, not in the project.

**As built** (choices are Claude's):

- **Where:** `projects.ts` has the rules for opening, leaving and naming, without the interface, and `project.ts` those of the tree. `Explorer.svelte`, `StartScreen.svelte` and `NewProjectDialog.svelte` show them. In the backend, `projects.rs` holds the commands and `memory.rs` what Lexi remembers.
- **One project at a time.** Opening one saves and closes what is open, single files too, and asks as when closing the window. If the user cancels, everything stays.
- **Close project** goes back to the start screen, which shows whenever neither a project nor a file is open. The menu button next to the project's name has New project (Ctrl+Shift+N), Open project (Ctrl+Shift+O) and Close project.
- **New project** suggests the folder of the last project, or else the documents, and "Book One" as the first manuscript. Without a name for it, no manuscript is made.
- **Open project** also takes a folder inside a project.
- **A new file** goes into the selected folder or behind the selected file. If nothing is selected, or something in the Archive, it goes into the first manuscript. Escape or an empty name makes none, and so does closing the folder; a click elsewhere finishes the name. A shortcut such as Ctrl+S leaves the field as it is.
- **Names:** in a project, the tabs and the window title show a file's name as the Explorer does, without ".md".
- **Keys in the tree:** the arrows, Home and End walk, Enter opens. They are the usual keys of a tree and stay in the Explorer. Step 5 brings the commands, through the command table.
- **The Explorer follows the shown file:** it opens the folders above it and selects it. Text files (`.txt`) can be opened too, other files not yet.
- **What Lexi remembers** is one small file per project in Lexi's data folder, written one second after a change of the tabs or folders, and when the window closes or loses the focus. After a crash the tabs come back, but the caret may be where it was a little earlier.
- **A tab whose file is gone** is left out when the project opens, with a message. If the drive is only away, the tab stays and can be tried again, and the nearest tab that can be read shows.
- **The large sample project** opens in 67 ms in WSL, with a debug build.

### 3.5 Explorer (steps 5 and 6)

- **Written by hand,** as ADR-0005 expects, and marked up as a tree for screen readers.
- **Keys:** arrows to walk and to open and close folders, Enter to open, Shift+arrows and Ctrl+Space to select several, F2 to rename, Delete to delete, Alt+Up and Alt+Down to reorder, a "Move to…" window to move without the mouse. All come from the command table, which gets a new place, "explorer", where they work.
- **Clicking** opens a file in the temporary tab. The keys stay with the tree, so that Alt+Up, F2 and the like are about the file; a double click or Enter goes on in the text. Until step 14 a click went into the text too, and the owner expected the keys to work after it (M3_GATE P2, 2026-12-28). Walking with the arrows only selects.
- **Several items** (owner's decision): Ctrl+click adds one, Shift+click selects up to there. Neither opens a file. Moving, archiving and deleting work on all of them; renaming works on one.
- **Right-click menu:** New file, New folder, Rename, Move to…, Archive or Restore, Delete, Sort by name.
- **Dragging** uses pointer events rather than the webview's own drag and drop, which on Windows collides with Tauri's and behaves differently in each webview. A line shows where the item will land; a closed folder opens after a moment; Escape cancels. M4's Outline cards reuse it.
- **Undo** (owner's decision): after a rename, move, reorder or archive the status bar offers to undo that one operation, also for several items ("Moved 3 files to Part Two · Undo"), until the next one. Ctrl+Z stays with the text. A deleted file is restored from the recycle bin by hand.
- **An open file** that is renamed or moved stays open, with its undo history. Its unsaved text is written before the operation, and autosave waits until it is done.

**As built in step 5** (choices are Claude's):

- **Where:** the rules for selecting are pure functions in `project.ts`, and the operations are in `projects.ts`, which calls those of `lexi-project`. `Tabs.relocate` makes the open files follow. The commands are in the command table with the new place "explorer".
- **Left for step 6,** which brings the order and the undo: Alt+Up and Alt+Down, "Move to…" and "Sort by name".
- **The keys for walking and selecting** stay in the Explorer, as those of step 4 do: they are the usual keys of a tree. Ctrl+Up and Ctrl+Down go to an item without selecting it, so that Ctrl+Space can add it. Shift also works with Home and End.
- **The right-click menu** is about all selected items. A right click on an item that is not selected selects that one. New file and New folder are also in the menu next to the project's name.
- **Only what shows is selected.** Closing a folder takes what is in it out of the selection, so that nothing is deleted unseen.
- **Afterwards** the renamed, new or restored items are selected; after archiving and deleting it is the next item in the folder. The focus stays in the tree, unless a click elsewhere finished the name. If the user has selected something else meanwhile, that stays selected, and a new file is made but does not open. The same holds while the right-click menu is open, so that it is always about the items it was opened for.
- **Delete** asks once, with the names and how many files are in the folders. The tabs of deleted files close. Where there is no recycle bin, Lexi offers the Archive.
- **Open files:** their text is saved before the operation, and Lexi asks if that is not possible. Cancelling stops the operation. Autosave waits meanwhile. A text that is saved as another file in that question no longer belongs to the operation.
- **A link** is renamed, archived or deleted itself. The tabs of the file it points to stay.
- **A new title in an open file:** Lexi reads the file before and after the operation. If only the title is different, the engine takes it over and the undo history stays. Undo does not bring the old title back. If anything else is different, another program changed the file, and the next save asks as always.
- **If one of several items fails,** the message names it and says how many were done. Those that are left stay selected.

**As built in step 6** (choices are Claude's):

- **Where:** the rules for where something goes are pure functions in `project.ts` (`stepTo`, `dropAt`, `destinations`). `drag.ts` turns a press of the mouse into a drag and knows nothing of the Explorer, so that M4's cards can use it. The window is `MoveDialog.svelte`. Undoing is `operations/undo.rs` in `lexi-project`.
- **Alt+Up and Alt+Down** stay in the folder. Several selected items move together; those that are apart come together first. They must be in the same folder.
- **"Move to…"** lists the folders of the project, with a field to find one. The items go behind what is there, or where their names put them. The Archive is not listed, as it has its own command.
- **"Sort by name"** needs one selected folder and sorts what is in it. In the Compendium and Research it also ends an order of one's own.
- **Dropping:** on the middle of a folder puts items into it; between two items a line shows the place. Under the last item of an open folder, the mouse further left puts them behind the folder. Dropping between items in the Compendium or Research makes the order there the user's own (3.1); dropping on the folder itself does not. In the Archive nothing gets a place of its own. A closed folder opens after 0.7 seconds, and the tree scrolls near its edges.
- **Afterwards** the items are selected where they are now, and the folders they went into are open.
- **A name that is taken** in the new folder gets a number, and the status bar says so if it was one item: "Moved Storm to Part Two as Storm 2".
- **Undo** also covers restoring and sorting. Before each operation Lexi notes the names, titles, orders and Archive records it can change, and undoing brings back exactly those. It replaces nothing, and it is all or nothing: if one item cannot be put back, because something has its old name again or another program holds it, Lexi says so, everything stays as it was and Undo can be clicked again. Creating or deleting something ends the offer, as does leaving the project. An undo cannot be undone.
- **A click on Undo** leaves the focus where it is, so it does not interrupt writing. With the keyboard it goes to the tree.

### 3.6 File watcher (step 7)

- **Library:** `notify` with `notify-debouncer-full`, both with permissive licenses.
- **It is a hint, not the truth.** An event makes Lexi read the folder again. Lexi also does this whenever its window gets the focus, because watching does not work everywhere: network drives, and Windows folders seen from WSL.
- **An open file changed by another program:** without unsaved text it is reloaded, the place on the screen stays and a short notice says so (owner's decision). Its undo history starts afresh. With unsaved text the question from M2 applies. Lexi recognises its own writes by content, as in M2.
- **An open file renamed or moved by another program** is followed if exactly one new file has the same content; otherwise it counts as missing, as in M2.

**As built in step 7** (choices are Claude's):

- **Library:** only `notify` (CC0-1.0), without `notify-debouncer-full`. Lexi needs to know that something has changed, not what, so `watch.rs` waits by itself until nothing has happened for 0.2 seconds, or 1 second at most. Hidden names, such as `.lexi` and Lexi's temporary files, do not count.
- **Where:** in the app shell (`app/src-tauri`), not in `lexi-project`. Only the app watches, and Smart App Control blocks the build script of `notify`, so the crates and `lexi pack` could no longer be built natively on the owner's Windows computer.
- **What happens then:** the tree is read again and replaced only if it is different; then every open file is compared with the one on disk. Both wait while an operation, a question or a file dialog is open. Files outside the project are not watched; they are compared when the window gets the focus.
- **Reading a file again** keeps the caret and the place on the screen in the same paragraph, also if others were added or removed before it. The focus stays where it is.
- **The notice** is in the status bar, until the text is changed: above the page it would move the text, and it would be out of sight further down. A conflict still shows above the page, as in M2.
- **Following a renamed or moved file:** a file counts as new for 10 seconds, as some programs make the new one well before the old one goes. Unsaved text goes along. Empty files are not followed, as they are all the same, nor are files that leave the project. The selection in the Explorer stays, with the new name in place of the old one.
- **A conflict ends by itself** if the file on disk is again what Lexi knew, for example when a drive comes back. Autosave then goes on.
- **If the system cannot watch the folder,** or it was away for a while, Lexi says nothing, relies on the focus and tries to watch again each time it reads the tree.
- **When the window gets the focus,** the watcher also starts afresh. It stays with the folder it began with, so it would miss everything if a sync program had put another folder in its place.
- **While an input method is writing,** a changed file is not read again; Lexi looks every second until it is done.

### 3.7 Crash recovery (step 8)

- **What it covers:** text typed since the last autosave, untitled documents, and text that could not be saved (a conflict, a full disk). Autosave itself stays as it is: 3 seconds after the last change, 30 at the latest.
- **How:** while a document has unsaved text, a copy goes to Lexi's data folder on this computer at most 5 seconds after a change, and is removed once the text is saved. It is not kept in the project, so sync programs do not see it.
- **After a crash** Lexi lists what it found at the next start and offers to restore or discard each. Restored text opens as unsaved, so nothing on disk is replaced without the user. If the file has changed since, the question from M2 applies.
- **One project, one window:** an open project is locked with a file lock, which the system releases even after a crash. Starting Lexi again gives a second window for another project. A lock on another computer, through a synced folder, is not noticed.

**As built in step 8** (choices are Claude's):

- **Where the copies are:** `recovery/` in Lexi's data folder, with one folder for each running Lexi and one file per document. Each Lexi holds a file lock on its folder; one without a lock was left by a crash. On Linux only the user can read them.
- **When:** 4 seconds after the first change that is not in the copy yet, so that it is written within 5. Autosave mostly comes first, and then there is no copy. A file in a conflict has one too, even if nothing was typed, as its text may be nowhere else.
- **The window after a crash** shows for each text its name, time, path and beginning. Closing it decides nothing: what is left is offered again at the next start. Discarding asks once more. A text that is on disk already, because the crash came right after saving, is not offered.
- **Restored text** opens in its project if nothing else is open, in the tab of its file if there is one. Autosave leaves the file alone until the user writes something or saves; the status bar says that the text is not saved yet. Closing the tab, the project or the window saves it, as always. A copy is only removed once the restored text has a copy of its own, so a second crash loses nothing.
- **"Don't save"** removes the copy, so that text does not come back.
- **The lock of a project** is in Lexi's data folder too, not in the project. A project that is open in another window is not opened, and neither is a file in it that was named at start. Single files outside a project have no lock; for them the check before each save must do, as in M2.

### 3.8 Layout, focus mode, word count and project style (step 9)

- **Panes** are resized by dragging their edge or with the arrow keys, and can be hidden. Widths are remembered. F6 goes from pane to pane.
- **Focus mode**, with F11: the window fills the screen and shows only the page, without extras (owner's decision). Formatting keys and find still work. Escape or F11 leaves it.
- **Word count** of the current file, and of the selection if there is one ("123 of 4,567 words"). Counted in `lexi-core`, per block and kept, so that a keystroke counts only the block it changed.
- **What is a word:** text between spaces that has a letter or a digit. "Well-known" and "don't" are one word, as in Word. Words joined by a dash (—) are two, unlike in Word (owner's decision). Chinese and Japanese characters count one each. Blocks kept as they are (lists, tables, code) do not count.
- **Project style:** the default font, size, indent and spacing for all files of the project, kept in `lexi.yaml`. A file's own style comes first. M2_PLAN 3.5 and ADR-0012 promised it for M3, and the first draft of this plan left it out. It is set in the style panel, which gets a choice between "This file" and "Whole project".

**As built in step 9** (choices are Claude's):

- **Panes:** F8 shows and hides the Explorer, F9 the information pane, and so do two buttons in the header. Each is 160 to 600 pixels wide and takes at most 35% of the window. Their edges can be reached with Tab; Home and End give the smallest and largest width, and Escape cancels a drag. F6 goes on to the next pane and Shift+F6 back; from the toolbar and the header both go to the page. Asking for a new file or folder shows a hidden Explorer, because its name is typed there.
- **Focus mode** also hides the tabs and the status bar. The find bar opens above the page as always, and Escape closes that first. Messages that a file is not being saved still show. A new file in a project and closing the last tab end focus mode, and it needs an open file to start. The panes come back as they were.
- **The reader's place** stays when a pane or the window changes its size.
- **Word count:** in the status bar. Without an open file it shows nothing.
- **Project style:** kept under `style` in `lexi.yaml`, in the form of [ADR-0012](../adr/0012-style-per-file.md). A change is saved at once and shows in all open files. It is not a change to a text, so Ctrl+Z does not undo it. A new text without a file follows the project too; files outside the project do not.
- **A value in a file that is the same as the project's** is taken out of the file, so the file goes on following the project. Lexi's own default is written to the file where the project has something else.

### 3.9 Split view (step 10)

- **Two pages next to each other** (owner's decision), each with its own tabs, with an edge that can be dragged. The toolbar, the find bar, the style panel and the status bar follow the half with the focus. Files from the Explorer open there too, and "Open in the other half" is in the menu. A tab can be dragged to the other half.
- **The same file in both halves is left out** until after 1.0 (owner's decision): choosing a file that is already shown goes to it. Two pages on one document would need every edit drawn twice and two selections in the engine.
- **To solve:** the marks of the find bar belong to the whole window in both webviews (`CSS.highlights`), so the two halves must share them; and only the half with the focus shows a caret.

**As built in step 10** (choices are Claude's):

- **Opening and closing it:** the right half shows only while it has tabs. A tab goes there with F4 ("Move to the other half"), from the new right-click menu of a tab, or by dragging it over the other half; while there is one page, over the right half of it. "Open in the other half" is in the menu of the Explorer. When a half loses its last tab there is one page again, and tabs left in the right half move to the left one. The only open file cannot be moved.
- **The half that is used** is the one that was clicked or had the focus last. Its shown tab has a line in the accent color, that of the other half a grey one. A right click on a tab of the other half, or a drag that is cancelled, does not change it. All commands are about it, also Ctrl+Tab, which stays in its tabs. F6 goes from the Explorer to the left half, the right half and the information pane.
- **Tabs:** each half can have a temporary tab. One that is moved to the other half stays. On a touchscreen a finger drags tabs too.
- **Focus mode** shows only the half that is used, and leaves the other as it is.
- **The edge** gives the left half 20 to 80% of the room. That is kept for all projects; the tabs of each half are kept with the project.
- **The find bar** looks in the half that is used, and starts there again when the user goes to the other one.

**As built in step 11** (hardening; choices are Claude's):

- **Two more fuzz targets.** `entries`: whatever is in a YAML file, an entry is written exactly or refused, and nothing else in it changes. `project`: whatever `lexi.yaml` and the `folder.yaml` files hold, no operation and no undo loses or hides a file, leaves the project or writes to a file that Lexi does not understand. Deleting is left out, as it would fill the recycle bin; the property tests cover it. They found no fault. Faults put in on purpose were found, after the `project` target had been made to compare whole files and to start with long inputs. The weekly run of 2026-12-28 did find one: archiving, "Sort by name" and the full name of a folder still wrote to a `folder.yaml` whose order could not be understood. One check now stands before every change of that file.
- **A suite for the budgets,** `budgets.e2e.js`, measures in the large sample project from the click or key until the result shows. It runs where `LEXI_SAMPLE` names that project; in CI that is Windows only, where Lexi cannot be measured on the owner's machine. It logs the numbers and does not fail on them. The results are in 5.3.
- **On Linux the webview draws without the graphics card.** WSL, like many virtual machines, only imitates one, and the way through it took 30 to 90 ms more for each frame. The time from a key to the text on the page in 50,000 words fell from 37 to 17 ms as well, and scrolling stayed as smooth. On a computer with a real graphics card this has not been measured. `LEXI_GPU=1` leaves the choice to the webview (owner's decision, 2026-12-25), so that the two can be compared there before 1.0. If the graphics card is clearly faster, Lexi should choose by itself or get a setting. Only Linux is concerned: WebView2 chooses by itself. As first built it stopped the mouse wheel; mended in step 12 (5.2), with the budgets still met.
- **The tree is read in up to four threads.** It is read again after each operation. For the 2,000 files that takes 7 ms instead of 24, with the way to the interface and back.
- **The Explorer leaves alone what has not changed** when the tree is read again, and has only the rows near what shows in the page, with empty room for the others. With 2,000 rows there, opening a file took twice as long. The current row and the field for a name are always there. All rows have the same height, 1.3 rem, whatever script a name is in, because the empty room is worked out from it. The suite `many.e2e.js` checks that every row can still be reached.
- **A fault in undoing,** found by the property tests in CI: after a crash in the middle of an undo, restoring a folder together with a file that belongs in it, and undoing that, left the file's name in the folder's order. No text was lost, as names that are not there are skipped.
- **The page's fallback font is loaded at the start.** Left to the first file, its text was laid out twice: 30 ms more for a chapter of 5,000 words.

### 3.10 Version 0.1 (step 12)

- The version becomes 0.1.0, is tagged, and is published on GitHub as a pre-release **for Linux only** (owner's decision). The Windows app is not published until it has been checked by hand.
- **The download** is a compressed folder with the app as CI builds it, the license and a short text on what it needs (WebKitGTK 4.1, as in Ubuntu 24.04) and what is not finished. There is no installer.
- **License notices:** an app that is given to others must carry those of the libraries and the font in it. A script collects them; they are in the download and in an About window.
- **A real Linux desktop first** (owner's decision): so far only WSL has been tried. The owner runs a short checklist in an Ubuntu desktop in a virtual machine, with Hyper-V, which is part of Windows 11 Pro. `M3_GATE.md` says how to set it up. The rows are those that depend on the desktop: typing, the clipboard, dialogs, dragging, full screen, the recycle bin and the watcher.

**As built** (choices are Claude's):

- **The version** is in `Cargo.toml` (all crates, the engine and the app shell) and `app/package.json`. The status bar shows it, and a click there opens the About window.
- **License notices:** `scripts/licenses.mjs` runs at the end of each `pnpm build`, so they always fit what was built. It takes in the Rust libraries of the app and the engine for the system it runs on, the Rust standard library, the JavaScript in the bundle, as Vite lists it, and the font. The same text is there only once, with the names of all it belongs to. The texts for code inside a library that comes from elsewhere are taken in too. The build stops at a license that is not on the script's list, or when a library has no real license text, only a pointer to one. Libraries that come without a text, or only with a pointer to it, get that of their sister library, or the standard text with their authors' names.
- **The download:** `scripts/package.sh` (at first `package-linux.sh`) packs the release build, `LICENSE`, `NOTICE`, `THIRD-PARTY-NOTICES.txt` and `README.txt` (from `scripts/readme/`). A build that is not a release has its commit in the name.
- **The workflow** `downloads.yml` (at first `linux-app.yml`) builds, packs, unpacks and starts it on Ubuntu 24.04. It runs for pull requests that change what goes into the download, by hand, and for a version tag. For a tag it also makes a **draft** of the pre-release, which nobody else sees; the owner publishes it. A tag that is not the version in `Cargo.toml` stops it.
- **Order:** the owner runs `M3_GATE.md` on the download that the pull request makes; what fails is fixed there; then merge, tag, and publish.
- **Added to the checklist:** how long the start takes, because an app on Linux waits for the desktop's settings service when that is broken (found in step 11 on GitHub's machines); the middle mouse button, which pasted nothing in an earlier test; light and dark from the system.

**Version 0.1.1,** [published](https://github.com/brandalorian-dev/lexi/releases/tag/v0.1.1) on 2026-12-28 after M3 (what it holds is the owner's decision): all since 0.1.0, for Linux and for the first time for Windows. The choices are Claude's:

- **One workflow and one script for both:** `downloads.yml` and `scripts/package.sh` took the place of the two for Linux. On Windows the download is a zip file with the same contents, and the workflow starts the app from it too.
- **It is not signed,** and `README.txt` and the release say so: Windows warns about it, and Smart App Control blocks it. They do not suggest switching that off.
- **By hand:** part F of `M3_GATE.md`, a few rows in Windows Sandbox. The rows of step 14 were done with a debug build, and this is a release build.

### 3.11 Windows by hand (step 14)

The Windows app has only been run by the tests in CI, because Smart App Control blocks it on the owner's computer. **Windows Sandbox** is a clean, throwaway Windows in a window, where it can run without changing the security of the computer (owner's decision, 2026-12-27). What follows is Claude's:

- **After step 13,** so that the rows for writing are done once, with the paragraph settings in it.
- **The app is the one CI builds** for `main`, `lexi-app-windows-debug`. The setup is in [M2_GATE](../gates/M2_GATE.md) part C. Lexi starts there as it is: the Sandbox has WebView2, and Lexi finds it (2026-12-28).
- **The rows:** those of M1 and M2 that were put off, and in part D of `M3_GATE.md` what M3 added and what differs on Windows. Other languages still wait until M5.
- **What the Sandbox cannot show:** it forgets everything when it is closed, so Lexi's list of projects is only kept while it is open; and Smart App Control and the warning for unsigned programs on a normal computer are not tried there.
- **Later milestones** end with a short round in the Sandbox too. The plain, unsigned Windows app is published from version 0.1.1 on (owner's decision, 2026-12-28, after this step had passed).

### 3.12 Style per paragraph (step 13)

[ADR-0016](../adr/0016-style-per-paragraph.md) fixes the settings, the comment in the file and what the editor does with them.

**As built** (choices are Claude's):

- **Where:** a block's alignment and settings are one value, `Format`, in `format.rs` of `lexi-core`. All changes of it are one kind of step, so undo, Enter, joining and pasting treat both alike.
- **A value that changes nothing is not kept,** as with the style of a file: an indent from the left or right of zero, and a line spacing or space after that is the file's. The first-line indent always stays as it was set, because without it the place of the paragraph would count again.
- **The panel shows how the paragraph looks,** so the first-line indent is 0 after a heading or a scene break. Where the selected paragraphs differ, the field is empty with "Mixed" in grey. On a heading the fields are off, and a line says why.
- **"Selected paragraphs" can be chosen without a project too,** so the choice now always shows.
- **A comment with settings before a heading** stays a raw block of its own, and the heading can be edited as before.
- **A first line that starts further out than the paper** stops at its edge on the screen, as it could not be read beyond that. The file keeps the value.
- **Pasting into text** takes on the settings that are there. Pasting a whole paragraph into an empty one brings its own along, as with the alignment.

### 3.13 Font and size per paragraph (step 15)

[ADR-0017](../adr/0017-font-per-paragraph.md) adds the two to the settings of 3.12, and most of it is built by what is there.

**As built** (choices are Claude's):

- **The font list** says "Mixed" where the selected paragraphs differ, as the fields for numbers do. A font of a selected paragraph that is not installed is in the list too, and the panel names it.
- **Upper and lower case in a name** do not count when it is compared with the font of the file.
- **A quote keeps its own indents** of two ems of the file's size, whatever size it has itself.

The budgets of 5.3 were measured again on 2026-12-28, in WSL with a release build, and are met: a chapter opens in 65 ms at most, moving a folder takes 87 ms at most, and a keystroke in 50,000 words 3 ms (95th percentile, without the wait for the next frame).

## 4. Testing

| Layer | Tests |
|---|---|
| Project (`lexi-project`) | Unit tests on real folders. Property tests that run random operations against a simple model of the tree and stop at every point in between. Fuzzing of `lexi.yaml` and `folder.yaml` |
| Engine (`lexi-core`) | Unit and property tests for the word count (counting per block equals counting the whole) and for changing the title |
| Interface | Vitest for the rules of the tree, open documents and recovery, without Tauri |
| Whole app | New suites for projects, the Explorer, the watcher, recovery and split view, on both systems in CI. The M2 suites keep running |
| By hand | A checklist, `docs/gates/M3_GATE.md`, in WSL, with a short part for an Ubuntu desktop in a virtual machine, and after 0.1 one for Windows Sandbox |

Not covered by automatic tests: the system's folder dialog, and the recycle bin beyond "the file is gone from the project and in the bin".

CI takes longer with each suite. In step 1 the app job on Linux went beyond its 15 minutes, so two jobs share its suites since then, and four since step 10, which runs the suites for writing in the right half too.

## 5. Acceptance (step 12)

### 5.1 Writing

The owner writes the chapter carried over from M2 in a real project, from step 6 on (owner's decision): over several sessions, with new scenes, reordering, moving, archiving, closing and reopening. Problems are reported as they come up.

### 5.2 Checklist by hand

On the Ubuntu desktop: the short part of `M3_GATE.md` (3.10). In WSL: its other rows, and rows 1 to 4 of [M1_GATE.md](../gates/M1_GATE.md), because step 3 changes how the page and the engine are connected. Rows in other languages wait until M5, those on Windows until step 14 (owner's decisions, 2026-12-24 and 2026-12-27).

**Results** (owner):

| Rows | Where | Build | Date | Result |
|---|---|---|---|---|
| M1_GATE 1 to 4 | WSL | `62d81c5` | 2026-12-26 | Pass |
| M3_GATE P1 to P8 | WSL | `62d81c5` | 2026-12-27 | Pass, with four suggestions (below) |
| M3_GATE part C, the chapter | WSL | | 2026-12-27 | Pass. Paragraphs need their own indent and line spacing (5.4) |
| M3_GATE U1 to U13 | Ubuntu desktop | `d7f4535` | 2026-12-27 | Pass. Lexi starts in 0.79 and 0.85 s (U1). The middle mouse button pastes the selected words (U5). After a crash Lexi asks whether to restore or discard the text that was not saved (U11) |
| M3_GATE L1 to L5 | WSL | `afc69bf` | 2026-12-27 | Pass. LibreOffice showed the letter without its indents and spacing (L4), which is fixed since: WebKitGTK put styles of its own before them, at which LibreOffice stops reading |
| M3_GATE L6 to L8 | WSL | `0f73792` | 2026-12-28 | Pass |
| M3_GATE W1 to W10, with P1 to P6 and P8 | Windows Sandbox | `6b9438d` | 2026-12-28 | Pass, except for one point in P2: after a click on a file, Alt+Up and Alt+Down did nothing, because the click put the keys in the text. Mended since (3.5). W6 was done with Restore. W9 passed at 300% too |
| M1_GATE 1 to 4 and 7 to 9 | Windows Sandbox | `2522c57` | 2026-12-28 | Pass |
| M2_GATE F1 to F6, T1 to T5, S1 to S4, R1 to R4, C3 to C5, A1 to A5 | Windows Sandbox | `2522c57` | 2026-12-28 | Pass. F5: without unsaved text the file is read again and nothing is asked, which is right since step 7 (3.6) |
| M2_GATE C1 and C2 | Windows Sandbox (`2522c57`) and Edge (`0f73792`), with Word on the owner's own Windows | | 2026-12-28 | Pass. C1: in Edge. Into the Sandbox the text came without its formatting, probably because of the clipboard it shares with Windows. C2: the heading arrives as one with **Keep Source Formatting**. By default Word merges the formatting of other programs, and then it is only bold |
| M3_GATE P2 again, and the caret of a file that is clicked in the Explorer | Windows Sandbox | `2522c57` | 2026-12-28 | Pass |
| M3_GATE V1 to V4, the Windows download of 0.1.1 | Windows Sandbox | `lexi-windows-016ffc8` | 2026-12-28 | Pass. Windows said nothing before Lexi started. The zip file came from the PC and not from a browser, so this does not show what Windows says after a download |
| The budgets of M2 | Windows Sandbox | `2522c57` | 2026-12-28 | Pass. A keystroke in 50,000 words: median 1.4 ms, 95th percentile 2.3 ms, longest 3.8 ms (limit 16 ms). In 100,000 words: find 7.5 ms (100 ms), replace all 74.8 ms (1 s), save 57.4 ms (200 ms), open a file 131.4 ms (1 s) |

What became of the suggestions from P1 to P8 (choices are Claude's):

1. **Dismiss** stands next to Undo in the status bar. It takes the notice away, and with it the way to undo that operation.
2. **Better support for other display scales**, such as 200% in Windows: nothing to change in Lexi (owner's decision, 2026-12-27). In WSL at 200% the mouse pointer is too big and clicks near its top, but LibreOffice has the same there. Lexi itself draws at the right size and sharply at scale 2. Not tried yet: a smaller pointer with `gsettings set org.gnome.desktop.interface cursor-size 12`, and 200% on the Ubuntu desktop.
3. **The mouse wheel** did nothing in the page and the panes. This was a fault from step 11: Lexi told the webview not to use the graphics card when the page was already there, and the webview then lost the wheel. Now it is told before it starts. A test in `layout.e2e.js` uses the wheel.
4. **The path in the status bar** starts at the project's folder for a file in the project. The whole path is in the tooltip, and shows for files elsewhere.

### 5.3 Budgets

Measured on the owner's machine in WSL with a release build and the large sample project. M2's budgets still hold. The owner accepted the new ones on 2026-12-24.

| Budget | Limit |
|---|---|
| Opening the project, from choosing it to the tree shown and usable | 1 s |
| Opening a chapter of 5,000 words from the Explorer | 100 ms |
| A rename, move or reorder, until the Explorer shows it | 100 ms |
| A change by another program, until the Explorer shows it | 2 s |
| Text lost in a crash | At most the last 5 seconds of typing |

**Measured in step 11** on the owner's machine in WSL, with a release build (2026-12-25), in the window as it opens at first (1280 × 800). All budgets are met. Each number is the slowest of 3 to 5 tries in each of two runs, one of them on the WSLg display. "Usual" is with a few folders open (about 300 items in the Explorer), "all open" with all 2,044 items in it. The page cannot see when the webview puts a frame on the screen, so the times are until the webview begins the frame after the one with the result, which it does once that one is painted. What the display itself adds is not in them.

| | Limit | Usual | All open |
|---|---|---|---|
| Open the project | 1 s | 54 ms | 40 ms |
| Open a chapter of 5,000 words | 100 ms | 81 ms | 36 ms |
| Rename an open file | 100 ms | 54 ms | 51 ms |
| The same with text that is not saved yet, which is saved first | 100 ms | 72 ms | 85 ms |
| Reorder a file | 100 ms | 42 ms | 47 ms |
| Move a folder of 40 or 200 files with "Move to…", or undo that | 100 ms | 83 ms | 72 ms |
| A file made by another program | 2 s | 306 ms | 300 ms |
| Text lost in a crash | 5 s | 2.8 s | |

The 81 ms are for the first chapter after the start; the next ones take about 35.

M2's budgets still hold: a keystroke in 50,000 words 4 ms (95th percentile, without the wait for the next frame; 18 ms with it), find 16 ms and replace all 76 ms in 100,000 words. Opening 100,000 words takes 85 ms from the debug panel, without reading a file; saving was not measured again.

**In a window of 3840 × 2160 pixels** not all of them are met in WSL. "Imitated graphics card" is with `LEXI_GPU=1`. Each number is the slowest, but for typing the median. With the imitated card the suite for the budgets stopped after 5 seconds of waiting, at both scales; why was not looked into.

| | Limit | Scale 100% | Scale 200% | Imitated graphics card, 100% / 200% |
|---|---|---|---|---|
| Open a chapter of 5,000 words | 100 ms | **126 ms** | **126 ms** | |
| Rename an open file | 100 ms | 80 ms | 95 ms | |
| The same with text that is not saved yet | 100 ms | **148 ms** | **179 ms** | |
| Reorder a file | 100 ms | 46 ms | 58 ms | |
| Move a folder, or undo that | 100 ms | **131 ms** | **134 ms** | |
| From a key to the text on the page, in 50,000 words | | 51 ms | 62 ms | 86 / 111 ms |

Lexi's own work for a keystroke stays at 4 ms; the rest is the webview drawing.

### 5.4 Decisions due at the end of M3

1. ~~Indent and line spacing per paragraph, or per file as now.~~ Decided by the owner on 2026-12-27: per paragraph too, for letters, poems and the like. [ADR-0016](../adr/0016-style-per-paragraph.md) says how; step 13 builds it.
2. ~~Whether M8's first step, the format of the word libraries and `lexi pack`, comes next.~~ Decided by the owner on 2026-12-24: it is done during M3, after step 4 ([M8_PLAN](M8_PLAN.md)).
3. ~~A font and size per paragraph.~~ Asked for and decided by the owner on 2026-12-28, after the rows of step 14: [ADR-0017](../adr/0017-font-per-paragraph.md) says how; step 15 builds it.

## 6. Risks in this milestone

| Risk | Response |
|---|---|
| An operation loses or overwrites a file, also when several are moved at once | Nothing is overwritten; deleting goes to the recycle bin; property tests stop operations halfway; the Archive as the gentle way |
| Separating document and page breaks typing, undo or input methods | Done before the tabs are built; the M2 suites as the check (3.3); M1 rows by hand at the end |
| Autosave writes a file back to its old place during a rename or move | The document is saved and held during the operation; tests that rename while typing |
| The watcher misses events or floods | Events only cause a new look at the folder; another look when the window gets the focus |
| Dragging behaves differently in the two webviews | Pointer events, and a test with a real mouse on both |
| Sync programs (Dropbox, OneDrive) change or copy files while Lexi is open | The content checks from M2; copies they make show up as ordinary files |
| A fault that only shows on Windows stays unseen | Every new suite runs in the real Windows app in CI. File names and the recycle bin get tests of their own there |
| The published Linux app fails on desktops other than Ubuntu | It says what it needs and where it was tried; 0.1 is marked as a pre-release |
| The scope is large, and larger with tabs and selecting several files | Steps 10 (split view) and 9 (layout) are independent and can move behind 0.1, if the owner agrees |

## 7. Owner answers (2026-12-24)

| Question | Answer |
|---|---|
| One name per file, a separate title, or the file name only? | One name; the full one is kept in the header only where it cannot be a file name (3.1) |
| Tabs, or only the Explorer to switch files? | Tabs (3.3) |
| Where does a click in the Explorer open a file? | In a temporary tab that the next click reuses, until the file is changed or double-clicked (3.3) |
| What can split view show? | Two different files. The same file twice after 1.0 (3.9) |
| Extras in focus mode? | None, only the page (3.8) |
| Several files at once in the Explorer? | Yes, in M3 (3.2, 3.5) |
| When is the chapter from M2 written? | In a project during M3, from step 6 on (5.1) |
| What happens with 0.1? | Published for Linux only (3.10) |
| A real Linux desktop? | An Ubuntu desktop in a virtual machine before 0.1 is published (3.10) |
| The new budgets? | Accepted (5.3) |
| Delete? | One question, then the recycle bin (3.2) |
| Undo in the Explorer? | The last operation only (3.5) |
| Order in the Compendium and Research? | By name until something is dragged (3.1) |
| What does Lexi show at start? | A start screen, not the last project (3.4) |
| An open file changed by another program, without unsaved text? | Reloaded, with a notice (3.6) |
| Does a dash separate words in the count? | Yes, unlike in Word (3.8) |

ADR-0014 was accepted on 2026-12-24. Still to come from the owner during M3: the decisions due at the end (5.4).
