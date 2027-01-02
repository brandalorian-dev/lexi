# M4 plan: Compendium and linking (0.2)

Status: reviewed by the owner on 2026-12-29, with the questions answered (section 7). Steps 1 to 11 done (ADR-0018 and ADR-0019 accepted on 2026-12-29). Links follow their files since step 3, the Information pane shows them since step 4, and they are written and followed in the text since step 6. The names and keywords of entries are underlined since step 7, the details of a file can have a tab of their own since step 8, and a folder shows as cards since step 9. Parent: [PROJECT_PLAN.md](PROJECT_PLAN.md), sections 4.4 and 5.

## 1. Goal

Make the parts of a project know about each other. Characters, places and other entries of the Compendium get forms, relationships and words that point to them. Scenes get an abstract and the characters and places in them, and a manuscript can be seen and reordered as cards.

**Done when:** reordering cards updates the Explorer, renaming a file breaks no link, the budgets in 5.2 are met, the owner has used it in a real project, and version 0.2 is published for Windows and Linux.

**Not in M4:**

- Searching the whole project (M5). After a character is renamed, names in the text that are not links are changed in M5 too (owner's decision, 3.4).
- Viewers for images, PDFs and web pages, and importing an Obsidian vault (M7). A file can link to a picture or a web address, but Lexi does not open it yet.
- The vocabulary and the dictionary in the Information pane (M8). The graph of the relationships (M9).
- Own templates and own types of entries (after 1.0). Own fields in an entry are in M4.
- Word counts on the cards, and targets (after 1.0).

## 2. Steps

| Step | Delivers | Checked by |
|---|---|---|
| 0 | This plan, and the owner's answers in section 7 | Owner review |
| 1 | **What a file says about itself:** decision record ADR-0018 on the abstract, keywords, links and fields in the YAML header, the kinds of relationships in `lexi.yaml`, and how a link names its file; reading and changing them in `lexi-core` | Owner accepts the record; property tests and fuzzing |
| 2 | **Index:** Lexi knows all entries, keywords and links of the project, and where each link leads | Tests against a slow, simple version; measured with the large sample project |
| 3 | **Links follow:** renaming, moving, archiving and restoring change the links to a file, with undo | Property tests that stop halfway; tests with open files |
| 4 | **Information pane:** abstract, keywords, the links of a file and the links to it | Input tests on both systems |
| 5a | **Compendium:** decision record ADR-0019 on what the header and `lexi.yaml` get for it; the forms for each type of entry, own fields, names of several kinds, relationships; the Settings window with the name of the Compendium | Owner accepts the record; property tests and fuzzing; input tests |
| 5b | **Moments:** the history in the profiles, and the view in the Information pane to manage the moments | Property tests; input tests |
| 5c | **An entry gets another name:** the questions when an entry is renamed, archived or deleted, or a rank of an organization changes | Input tests; property tests for renaming |
| 6 | **Links in the text:** `[[` with a list to choose from, following a link, the hover card, links that lead nowhere, web addresses | Input tests in both halves, also with an input method |
| 7 | **Keywords in the text:** underlines for the words of the Compendium, and where an entry is mentioned | Input tests; the budget for a keystroke |
| 8 | **Tabs that show something other than a text,** and with them the Information viewer in the main pane | All existing tab tests; input tests |
| 9 | **Outline viewer:** a folder as cards, reordered by dragging | Input tests with a real mouse drag |
| 10 | **The whole manuscript as cards,** with its folders as sections, and the switch between the two | Input tests with a real mouse drag |
| 11 | **Hardening:** budgets, fuzzing, fixes | Budgets logged; fuzz job clean |
| 12 | **Acceptance and 0.2:** the checklist by hand in WSL and in Windows Sandbox, the published apps | Owner decision |

Each step is one pull request; step 5 has three (owner's decision, 2026-12-29). Claude asks before committing, pushing or opening one.

Lexi is worth using for the Compendium from step 5 on. The cards need only steps 1 to 4, but the Compendium comes first (owner's decision).

## 3. Details

Choices in this section are Claude's unless marked otherwise; the owner may overrule them. (Q1) and so on are the owner's decisions of 2026-12-29, listed in section 7.

### 3.1 What a file says about itself (step 1)

[ADR-0018](../adr/0018-metadata-and-links.md) fixes the exact form. A sketch of an entry in `Compendium/Characters/Major`:

```yaml
---
names:
  - name: Mara
    kind: given name
  - name: Sparrow
    kind: nickname
    underline: false
abstract: |-
  Keeps the lighthouse, and a secret about the night of the storm.
keywords:
  - the keeper
links:
  - to: "[[The Harbour Guild]]"
    kind: member of
  - to: "[[The lighthouse]]"
fields:
  Role: Protagonist
  Age: 43
---
```

- **Every file can have** an abstract, tags and links. Only entries of the Compendium have names, keywords and fields. The names in the sketch are examples; their kinds come from the owner (3.6).
- **The folder decides the type** of an entry (Q8): what is in `Characters/Minor` is a minor character. Moving it to `Major` makes it a major one, and nothing in the file changes. PROJECT_PLAN 4.4 lists a `type` in the header; it is not needed then.
- **Folders** get an abstract and tags too, in their `folder.yaml` (Q14), because a chapter or a part is a card in the Outline.
- **Only what is filled in is written.** An entry without anything has no header.
- **The rules of ADR-0012 hold:** a change touches only its own entry, and everything else in the header keeps its bytes. If Lexi cannot read a header safely, the fields are off, with a message, and the header stays as it is.
- **Undo:** in an open file a change is one undo step, like a change of the style. The header belongs to the document in the engine.
- **`format` stays 1.** Lexi 0.1 keeps the new entries as they are. It does not update links when it renames a file, but it damages nothing.
- **Obsidian** shows the abstract, tags and keywords as properties. It keeps names, links and fields, but cannot edit them in its property view.

**As built** (choices are Claude's):

- **Where:** `metadata.rs` in `lexi-core` has what a file says about itself, `markdown/metadata.rs` reads and changes it in a header, `folder.yaml` or `lexi.yaml`, and `markdown/links.rs` finds the links in a text and lets them lead elsewhere. The code for YAML entries stays in `yaml.rs`.
- **What Lexi does not know stays with its item:** each name, link and field remembers where in the file it was read. If one is changed or moved, the other lines of the item go along byte for byte, whatever they hold. Comments at the end of such a line stay too. An item in which everything Lexi knows is cleared stays if it holds something else, and goes only when it is removed as a whole.
- **An open file** keeps this in its document, and a change is a step that undo takes back. A file that is not open is changed as a text, without reading its paragraphs.
- **An entry of another form** (such as a list where a text belongs) can only not be changed itself; the others can.
- **Changing links** is checked by reading both texts and comparing everything but the targets. If one link in a file cannot be changed, for example because the new name would start a code span with the words after it, the others still are, and Lexi knows how many were left. To find such links it settles each paragraph, list or table by itself and then checks the whole text.
- **Left for later steps:** finding the file a link means (step 2), and links to web addresses (step 6). The ready-made kinds of relationships come with step 5.
- **Found on the way:** when a text of several lines was removed from a header, a last line in it that began with `#` stayed behind. And a YAML text that begins with a key written as `? key` could not be changed at all. Both are fixed, with tests.
- **Tests:** property tests write random names, links, fields and texts over each other, and two new fuzz targets, `metadata` and `links`, start from random headers and texts. They found one fault, a text that ends in a line of spaces, which is fixed. A third property test, added after the review, changes lists as other programs could write them: other indents, blank lines that belong to a value, empty items.

### 3.2 How a link names its file (steps 1 and 2)

- **In the text** a link is `[[Mara Voss]]`, or `[[Mara Voss|the keeper]]` with other words (ADR-0010). `links` in the header names a file in the same way.
- **By name, or with the path if needed** (Q2): the name alone while only one file in the project has it, else the path: `[[Compendium/Settings/Harbour|Harbour]]`. Obsidian reads both. When a name comes to be shared by something done in Lexi, the links that meant the first file get its path.
- **A name shared because of another program** leaves a link unclear. Lexi shows that, and asks which file is meant when the link is followed.
- **Upper and lower case** do not count, as in file names (ADR-0014). `[[File#Heading]]` leads to the file, and the part after `#` is kept.
- **Nothing outside the project** is ever followed.

### 3.3 Index (step 2)

- **What it holds:** for each Markdown file its name, title, abstract, keywords and links, those in the header and those in the text; and from that where each link leads and what links to a file.
- **Where:** in `lexi-project`. It is made in the background when a project opens. The Explorer does not wait for it.
- **In memory only,** if step 2 shows that it is fast enough. ADR-0014 leaves room for a copy in `.lexi/`, but a copy can be out of date. Reading all titles of 2,000 files takes 7 ms today; this reads the whole files.
- **Kept up to date** by the operations, by saving, and by the watcher. As with the tree, an event only says that something changed (M3_PLAN 3.6).
- **Links in blocks Lexi cannot edit,** such as lists and tables, count too. What stands in a code block is not a link.
- **The sample project** gets entries with keywords, links and relationships. Before this step its entries were only text.

**As built** (choices are Claude's):

- **Where:** `index.rs` in `lexi-project`. For each file of the tree it has the metadata of the header, the links in the text, where each link leads, and what links to the file. Nothing in the window uses it yet; step 3 is the first to do so.
- **It stays in memory only.** In the large sample project (2,000 files, 8,900 links) it is made in 10 ms in WSL once the files are in the system's cache, and brought up to date in 2 to 7 ms. The limit is 1 s (5.2). There is no copy in `.lexi/`.
- **It follows the tree.** Each time Lexi reads the tree, which it does on opening, after operations and after changes by other programs, the index reads the files again whose time or size has changed, in the background. It does so too when Lexi writes a file. A file changed less than three seconds before is always read again, because its time cannot tell that from a later change. The file's own number and the time of any change to it count too, so that two files that change places are noticed.
- **Operations go first.** Windows does not rename a folder while a file in it is open, so the index opens no file while an operation runs. If it is reading when one comes, it stops after the file it is at and begins again afterwards.
- **All links are worked out afresh** after each change, as one new or renamed file can change where any of them leads.
- **If several files fit** (ADR-0018), these go first, in this order: those whose path from the project's folder the link has; those whose full name with the ending it has, so that `[[map.png]]` is the picture and not a note called `map.png.md`; and those with the same capitals.
- **A link over two lines** of a paragraph is found; the line break is a space. `with_targets` could not change such a link if it shows its own target; step 3 solved that.
- **A link without a file,** such as `[[#Youth]]`, is a place in the file it is in, and does not count as a link to it.
- **Tests:** a second, slow and simple version of the rules must find the same for random names, and what Lexi writes for a file must lead there. After random changes the index equals one made afresh.
- **The sample project** now has 600 entries with a keyword and two relationships each, and links to them in all scenes. One character is linked in 212 files, for the budget of renaming.

### 3.4 Links follow (step 3)

- **Rename, move, archive and restore** change every link to the file, or to the files in a folder, in all other files. Only the target within the brackets changes; the rest of each file keeps its bytes, also in blocks Lexi cannot edit.
- **The words in the text stay as they are** when a scene, a note or a folder is renamed: `[[The storm]]` becomes `[[The gale|The storm]]`.
- **Renaming an entry of the Compendium** asks what is meant (owner's decision, Q1, for characters; that it holds for all entries is Claude's choice). Built in step 5c:
  1. **Make a new entry** with the new name. The old one stays, with all its links.
  2. **Rename it, and all references.** Each reference gets the new name of the same kind: when the given name goes from Mara to Nora, "Mara" becomes "Nora" and "Mara Voss" becomes "Nora Voss", while "Sparrow" stays. The window lists the names of the entry, old and new, to be corrected before anything changes. Linked words that are none of its names, such as "the keeper", stay.
  3. **Rename it, and remove the links** to it. The words stay as plain text. Relationships and assignments to scenes are links too; the question says how many of each there are.
- **What M4 changes in the text** are only words that are links (Q1). Names in plain text follow in M5, after a preview of each, on top of its find and replace. Until then Lexi says how many it left.
- **Changing a name in the form** asks the same, without the first choice.
- **Open files** take the change over with their undo history, as they do with a new title now. To solve: the undo history holds links too, so an undo could bring back the old name. They have to follow there as well.
- **Stopped halfway,** for example by a crash: what is to be done is written down in `.lexi/` first, and finished when the project opens again.
- **A file that cannot be changed,** because another program holds it or its header cannot be read, is named in a notice. The operation itself is still done.
- **Undo** in the status bar takes the links back too.
- **Archiving an entry** asks whether to keep the links to it or remove them (Q15). The words stay in both cases. Without links there is no question.
- **Deleting an entry** asks the same within its own question. Links that are kept lead nowhere until the file is restored from the recycle bin.
- **Renamed by another program:** Lexi cannot be sure what became of the file, and Obsidian updates links itself. If exactly one new file has the same content, Lexi offers in the status bar to update the links, and does nothing by itself.

**As built** (choices are Claude's):

- **Where:** `Project::following` in `operations/links.rs` runs an operation and lets the links follow. It notes which file each link leads to, and afterwards gives a new target to those that no longer lead there. So links that a new file would take over are covered too: when a second `Mara.md` appears, `[[Mara]]` gets the path of the first.
- **In open files** (`relink.rs` in `lexi-core`) the page, the undo history and the copied formatting change together, so no undo brings an old name back. The page is not read again: the caret, the selection and what can be undone stay. What is typed while the operation runs is kept and saved after it, and an input method is ended before the page changes. Text from before a crash that the user has not decided about yet follows too, but stays unsaved.
- **Stopped halfway:** `.lexi/links.json` says what moves and where links led. It is there only while links change, and not at all if none have to. When the project is opened again, Lexi finishes the links for what had been moved by then. The operation itself is not continued. If another program holds a file just then, the notice names it, and Lexi tries again each time the project opens. A file marked as read-only is only named. "Update Links" is finished in the same way.
- **Undo** gives every file its bytes back. Where two links that differed say the same afterwards, Lexi keeps the text of that file for it, and an open document takes its links from there one by one. The steps before that in its undo history name one of the two.
- **A name that no link can say** (ADR-0018), for example in a folder that another program called `n#1`, leaves the links as they are, and the notice names the files. It also names a file with such a link in a header that Lexi cannot read.
- **In the header** only the target within the entry changes; its quotes and a comment beside it stay.
- **Renamed by another program:** a new file counts if it came at most ten seconds before the old one went, has the same content, and is the only such file. The status bar then has "Update Links" and "Dismiss". This cannot be undone with the button in the status bar. The notice stands beside the one about the last operation, which can still be undone. Files that Lexi has moved itself never count.
- **A link of the system** (symbolic link) to a file in the project needs nothing: the file itself changes. Lexi does not change one outside the project, on disk or in a tab.
- **Not covered:** links in a text that Lexi offers again after a crash, links over two lines in a block quote, and pictures and other files that are no Markdown when another program moves them. If a file is saved under a new name in the project, and another one has that name, links to the other are not given its path.
- **Tests:** a property test runs random operations on files with random links, stops them before any change to the disk, also while Lexi finishes them, and checks that each link still leads to its file and that undo is exact. Another compares a document whose links follow with one that had the new links from the start, through undo and redo. The fuzz targets `project` and `links` do the same with odd names and texts; they found that an old kind of line break within a link was not read as one, which is fixed.
- **Speed:** in the large sample project, with a release build in WSL, renaming the entry that 212 files link to shows after at most 680 ms, and undoing it as well (limit 2 s). All files are written by then. Renaming a file that nothing links to takes 57 to 64 ms, and 84 to 99 ms with text that was not saved yet (limit 100 ms). `budgets.e2e.js` measures both.

**As built in step 5c** (choices are Claude's unless the plan above or the profiles say otherwise):

- **In the Explorer,** a new name for an entry asks as soon as something links to it, with four choices: Correct it everywhere, Keep the old name too, Remove the links, Make a new entry. Without links it is renamed as before, and its names stay as they are. "Make a new entry" makes an empty one next to it and opens it.
- **In the form** the same question comes when a name gets another text, also through a button such as "Use “Voss Mara”". Adding a name, removing one and changing its kind ask nothing. After "Correct it everywhere", a file that is called by the changed name is renamed in the same step. After "Remove the links" the form offers to rename it.
- **"Correct it everywhere"** lists each name before and after, with how many linked words show it, and each can be corrected first. A line that is corrected does not change the others, and none can be empty. For a file whose name says it all, such as "Mara Voss" without names in its header, Lexi takes the name apart for the linked words and writes nothing about it into the header.
- **What a linked word shows** is taken as a name with titles before it and suffixes after it, also with "’s" at the end: "Captain Mara Voss’s" becomes "Captain Nora Voss’s". Capitals have to match. Anything else stays, and the window says how many do.
- **Names without a link** are counted while the window is open, and it says how many Lexi does not change (M5).
- **"Keep the old name too"** needs a moment, which can be made right there. What the change replaces goes to the history until then, and the new names hold after it. In the form that is a step of undo in the document, as nothing else changes.
- **"Remove the links"** takes out those in the texts and headers of other files, and in the entry's own text. What the entry's own header says about others stays, and so do pictures and embedded files.
- **Archiving and deleting** ask only if a link from outside leads to an entry in the selection. Links among what goes together stay. A deleted file can come back from the recycle bin, but removed links do not, and the question says so.
- **A rank of an organization** (its name, abbreviation and how it is addressed) asks when the field is left, not while the user types. If a character has a formal rank, that has to be the one that changes, as several ranks can be addressed as "Captain". "Correct it everywhere" also corrects the rank where a character had it once; "Keep the old rank too" is only for those who have it now. If the rank does not say how it is addressed, that follows its name.
- **One operation:** the file, its names, the words and the links change together, and one undo in the status bar takes all of it back. Where the user has written in a file since, only what the operation changed goes back there. If Lexi is stopped halfway, it finishes the rest when the project opens again. A file whose words cannot be changed is named in the notice. If the file of the entry cannot get its old name back, nothing else is undone either, and it can be tried again. If only some of several entries can be archived or deleted, the links from those left behind to the others go too.
- **What was the same before stays:** a link that named or showed the new name before the change is not touched by undoing it, on disk and in open files.
- **Before asking,** Lexi saves the open files that it can save without a question, and waits until the index has them, so that links and names that were just written count.
- **Open files** take it over with their undo history, so that no earlier step brings an old name back.
- **Where:** the names and words are worked out in `app/src/lib/renaming.ts`, and nowhere else. `Project::change_entries` (`operations/rework.rs`) gets a list of words for each entry, changes the files and notes it in the journal that following links has already. `Editor::rework` does the same for a document (`rework.rs` in `lexi-core`).
- **A comment** on the line of a name that changes in the header is lost, as with any change there.
- **Found on the way,** and fixed: in files with the line ends of very old Macs, a link after an HTML tag was read in another way when links follow than when the file is opened.
- **Tests:** the property tests of `lexi-core` compare a document that takes the change over with a file read afresh, through undo and redo. In `lexi-project` an operation is stopped before every change to the disk, also while it is undone, and must be finished at the next start. The fuzz targets `links` and `project` do the same with odd texts, names and headers. The window suite `names` goes through each question.
- **Speed:** in the large sample project, with a release build in WSL, the question about the entry that 212 files link to shows within 35 ms (limit 100 ms). Renaming it with all linked words, or undoing that, takes at most 816 ms (limit 2 s).

### 3.5 Information pane (step 4)

- **Two parts,** chosen at the top: **Details** and **Style** (today's panel). M8 adds the vocabulary there.
- **Details follows the file** shown in the half that is used. When cards are shown, it follows the selected card (step 9).
- **What it shows:** the abstract, the keywords, what the file links to, and what links to it. Links to entries are grouped by their type: Characters, Settings and so on.
- **Assigning characters and places to a scene** (Q10) means linking to them, with a field that finds entries by name or keyword. From step 7 on it suggests the entries that the text mentions; nothing is assigned by itself.
- **Tags** are what keywords are on scenes, notes and folders (Q11, Q14). They have an entry of their own, `tags`, so that they do not turn into keywords when a file is moved. They show on the cards, where they can filter, and do not underline anything. M5 can search by them.
- **A file that is not open,** such as that of a card, is changed on disk through a new operation; an open one through its document. Both save as always.
- **Files outside a project** have an abstract and tags, but no links.

**As built** (choices are Claude's):

- **The pane** opens with Details, and remembers which part showed last. F6 goes to the choice at the top, and the arrow keys change it. Untitled texts and files outside a project have an abstract and tags, as planned.
- **The abstract** counts after a pause of 0.8 seconds in typing and when the field is left, so each pause is an undo step, and little is lost in a crash. Saving counts what is typed so far, and the cursor stays in the field. Undo in the field is the field's own; anywhere else it is the document's.
- **Tags and keywords:** Enter or a comma adds one, and so does leaving the field. The same word in other capitals is not added twice. The keywords show only for entries of the Compendium. If a file has left it, they stay in the file, as ADR-0018 says.
- **Links to:** each file once, from the header and the text together, in groups by where it is: the five types of the Compendium, then Publications, Research, Archive and other files. A link that is only in the text says so and cannot be removed here. Links that lead nowhere, or that fit several files, stand at the end.
- **Adding a link** finds entries of the Compendium only, by their file's name, their other names and their keywords. Those that begin with what is typed come first, and eight are offered at most. Other files can be linked in the text from step 6 on. Lexi says so if no link can lead to an entry because of its name.
- **Linked from:** the same for the links that lead here. Relationships show their kind as the other file has it; the names for the other side come in step 5. A link of the same kind that both files have in their header shows once, and removing it removes both (ADR-0018).
- **Removing a link from the other side** changes the other file. If that is open, its document changes, where it is one undo step, and is saved at once. If not, the file changes on disk (`Project::remove_links` and `change_metadata` in `operations/metadata.rs`, which the cards will use too), and the status bar can undo it as long as nothing else has changed the file.
- **A click opens a linked file** in a tab that stays, and Ctrl+click opens it in the other half, as links in the text will (Q6).
- **Long lists:** a group shows 20 files at first, with a button for the rest.
- **It follows the index,** which now tells the window when something in it has changed. So a link that another file gets shows once that file is saved.
- **The abstract and tags of a folder** show in this pane since step 9, beside its cards (3.10).
- **Speed:** in the large sample project, with a release build in WSL, the details of the entry that 212 files link to show 28 to 40 ms after the click on it, together with its text (limit 100 ms).

### 3.6 Compendium (step 5)

The form stands in Details, above the links. The page keeps the free text. A field shows as one line or grows with its text.

**The fields, names and relationships** are planned in `docs/profiles`, from the owner's guide and answers of 2026-12-29 (Q7): [character.md](../profiles/character.md), with what holds for all types, [setting.md](../profiles/setting.md), [organization.md](../profiles/organization.md), [system.md](../profiles/system.md), [theme.md](../profiles/theme.md) and [relationships.md](../profiles/relationships.md). They go before what is said here. They add a history by moments, and a view in the Information pane to manage the moments, which is planned at the start of step 5b.

- **Names** (owner's decision, Q1): an entry starts with one basic name, which is the name of its file. More can be added, each with a kind: chosen from a ready-made list, which the owner provides when this step is built (for example given name, surname, full legal name, nickname, callsign, codename), or typed in. There can be several of one kind.
- **Own fields** can be added to each entry, renamed and removed (owner's decision of 2026-12-19). Names used in other entries of the same type are offered.
- **Fields from a form that is no longer there,** for example after moving a major character to the minor ones, still show as long as they have text.
- **Relationships** are links between entries that have a kind (Q9). They are kept once, in the entry where they were made, and show in both: "member of" in one is "has member" in the other. Changing or removing one works from both sides.
- **Own kinds** are typed in once, with the name for the other side, and are kept in `lexi.yaml`.

**The name of the Compendium** (owner's request, 2026-12-29) can be chosen for each project: Compendium, which it starts with, World-Building, Lore, Codex, Index, or a name of one's own. The folder on disk is renamed too, so that Lexi, Obsidian and the file manager show the same (owner's decisions, Q17). [ADR-0019](../adr/0019-profiles-and-moments.md) has the rules. The rest is Claude's proposal:

- **A Settings window** is needed for it, as there is none so far. It opens with a menu item and a key, through the command table. "This project" has the name of the Compendium; "Lexi" has light or dark, the unit for lengths and smart punctuation, which hold for all projects. What can be switched in the toolbar and the menus now stays there too. The setting for underlined names (3.8) joins in step 7.
- **Changing the name** shows what will happen first: the new name of the folder, and how many links change with it. It can be undone in the status bar.
- **Everywhere in Lexi** the chosen name shows, also in menus and messages.
- **Built in step 5a.**

**As built in step 5a** (choices are Claude's):

- **The forms** have the sections and fields of `docs/profiles`, each empty field with an example in gray. A section folds and then says how much is filled in; Lexi remembers that for each type of entry on this computer. The metadata stand below the relationships.
- **A field** shows in the file once it has text. One of the user's own that is emptied stays in the pane until it is removed or another file is shown. What other entries have in a field is offered while typing, and with the down arrow in an empty field. A field that is no plain text, such as a list from another program, can be neither changed nor renamed.
- **Groups** such as outfits show by their names. Each opens to its fields. A new one is in the file once it has text, and goes from it with its last text. In the pane an emptied one stays in its place until it is removed or another file is shown.
- **Names of a character:** given name, family name and full name have fixed places, the others are rows with a kind. The full name is written once there is a given and a family name. A built name follows its parts; one that was typed stays. Where a name can be built in another way, a button beneath it offers that.
- **A file called by one word** counts as the given name, so "Mara" needs nothing filled in.
- **The file's name** changes only when the button is clicked that offers it. Since step 5c that is one step, which the status bar takes back.
- **A formal rank** is chosen or typed as "Captain (Capt)", and fills in the abbreviation and the addressed rank. A later rank takes the place of those, unless they were typed by hand.
- **The page's headings** came with a new file. Since step 12 they are fields, and the page shows the profile (5.1).
- **A relationship** shows once, named from this side, also if both files have it. It is changed and removed in whichever file has it. The kinds are offered by what the two entries are, and after choosing a kind only entries that it can be with are found. One of a kind Lexi does not know, from another file, shows with "as it says there". A note is written in the file that has the relationship, and in both if both have it. If two relationships become one, because the second gets the kind of the first, their notes are joined.
- **The Settings window** opens from the status bar, the menu of the Explorer and with Ctrl+comma. If Lexi is stopped while the Compendium gets another name, and `lexi.yaml` cannot be written at the next start either, Lexi tries again each time the project opens.
- **Not yet here:** the switch for each name that decides whether it is underlined comes with the underlines (step 7). Moments and history came with step 5b, and the questions about names and ranks with step 5c (3.4).
- **Speed:** in the large sample project, with a release build in WSL, the details of the entry that 212 files link to, now with its form, show within 54 ms (limit 100 ms).
- **Tests:** the property tests and the fuzz targets `metadata` and `project` now cover groups, notes, kinds of names and another name for the Compendium.

**Moments** (step 5b). [ADR-0019](../adr/0019-profiles-and-moments.md) has the format and [character.md](../profiles/character.md) 2.4 what a profile does with them. The owner's answers of 2026-12-30:

- **The list is a third tab of the Information pane,** Moments, next to Details and Style. It is about the project, so it works without an open file.
- **When a folder or scene takes place is set in that list only:** a moment is opened there, and folders and scenes are added to it or taken out. The Explorer's menu stays as it is. A tag with the name of a moment, typed in Details, does the same.
- **"As of" holds for one profile only,** and each starts with "Now" when it is opened.

The rest is Claude's proposal:

- **The tab** shows the moments in the order of the story. Each says how much is in it, or "not used yet"; opened, it shows its folders and scenes, and the profiles with history there. Moments are added, renamed, moved up and down, and removed. Each change of the list can be undone like an operation of the Explorer.
- **A scene takes place at one moment.** Adding it to a moment takes the tag of its old one away.
- **Renaming** writes the new name into the list next to the old one, then changes profiles, tags and folders, and takes the old one out at the end. So if Lexi is stopped in between, or a file cannot be changed, both are in the list, nothing has lost its moment, and removing the old one with the new one in its place does the rest.
- **Removing** a moment that is in use asks which other one takes its place, "Earlier" included. Where both have a value for the same field, that of the other one stays, and the notes are joined.
- **A moment that is only in a profile** shows below the list, with "Add to the list".
- **In a profile,** changing a value as of a moment writes it into the history until that moment. A value that is the same as what shows without it is taken out again. Groups such as outfits have no history and cannot be changed there; names and relationships show as they were, and are changed under "Now", where each says when it holds.
- **"Keep the old value"** shows below a field after it was changed, until the user goes on to something else. For names it keeps all that the change has replaced, such as the family name and the full name with it.

**As built in step 5b** (choices are Claude's):

- **"As of"** stands at the top of the details of each entry: Now, Earlier and the moments of the project. For a moment the fields can be changed; names, relationships and groups only show. The abstract, tags and keywords have no history and stay as they are now.
- **The history** stands below the relationships as soon as there is any: "Until Book 1" with the fields, names and relationships that ended then, and what happened. A click on the heading shows the entry as of that moment. What is taken out there with the × is gone from the history, and one step of undo brings it back.
- **When a name or relationship holds** is set with the clock next to it, after one moment and until another. Once it has an end, it moves to the history. The three main names of a character have no clock: they go there with "Keep … in the history". What took their place holds from then on, so the profile shows the right one at each moment.
- **A built name** is made only from names that hold now.
- **"Keep … in the history"** shows with the text it is about. A moment for which the history already has a value of that field cannot be chosen.
- **What Lexi cannot read** keeps its moment: a file or folder whose header names one where Lexi cannot read it is named in the status bar, both moments stay in the list, and the moment counts as in use. If another moment takes the place of one, what another program has written in the history there stays in an item of its own.
- **Undoing** "put in its place" changes only the files that had the moment that went. A file that had both and was changed since keeps the new one, and is named.
- **"Earlier"** shows in the tab, below the list, once something takes place then or has history until then.
- **A new moment** can be made wherever one is chosen. It comes at the end of the list.
- **Folders and scenes** are found by name in the tab, with the folder that they are in. Entries of the Compendium and what is in the Archive are not offered. A file that is open is changed in its document, so that this is a step of undo there; anything else is undone in the status bar.
- **Another name for a moment** goes into open documents with their undo history, so that an earlier step does not bring the old name back.
- **Characters as of the moment of a scene** (D18) came with step 6 (3.7).
- **Speed:** the details of the entry that 212 files link to show within 59 ms (limit 100 ms), and the other budgets still hold. How long the tab and another name for a moment take in the large sample project has not been measured.
- **Tests:** property tests and the fuzz targets `metadata` and `project` cover the history, the times and all changes of moments; the window suite `moments` goes through the tab and a profile.

### 3.7 Links in the text (step 6)

- **Typing `[[`** opens a list of the files, entries of the Compendium first. Typing goes on filtering it by name, title and keyword. Enter puts in the link, Escape closes the list and leaves the two brackets as text.
- **With text selected,** the command "Link to…" opens the same list and keeps the words.
- **Something new:** the last line of the list makes a new entry with the typed name, in a folder of the Compendium that is asked for.
- **Following a link** (Q6): Ctrl+click, as in Word, or a key with the caret in it. It opens in the temporary tab of the other half, so that the text stays in view; with one page the window is split for it. A file that is open already is shown where it is. A plain click only puts the caret there. The same holds for underlined keywords.
- **The hover card** shows after a moment, for links and keywords: name, type and abstract. A key shows it at the caret too.
- **A link that leads nowhere** looks different, and following it offers to make the file.
- **Editing:** text typed at either end of a link does not belong to it, as now. "Remove link" keeps the words.
- **Web addresses** `[text](https://…)`: until now a paragraph with one is a block that cannot be edited. It becomes a link in the text that keeps its address, which ADR-0010 planned for M4. Lexi does not open it; that comes with Research (M7).
- **The risk is in typing:** the list opens while the user writes, so input methods and both webviews get tests of their own (ADR-0011).

**As built in step 6** (choices are Claude's unless the plan above or the profiles say otherwise):

- **The list** has up to eight files, and if some fit that are no entries, up to three places are theirs. Among entries, and among the others, one with exactly the name that was typed comes first. Without a name typed it shows the first ones. The file itself and those in the Archive are not offered. If another name or a keyword of an entry fits, the link shows that: "Red Sparrow" for the file Mara Voss.
- **`[[Mara Voss#Youth|her]]`** can be typed whole. The part after `#` and the words behind `|` are kept when a file is chosen, and typing `]]` makes the link without the list, also one that leads nowhere yet.
- **The keys** are the list's while it is open: the arrows, Enter or Tab, and Escape. An input method keeps its own keys. If Enter comes before the search is done, it takes the first file that is found, and the user can go on writing meanwhile. Smart punctuation leaves what is typed there alone.
- **What is typed is ordinary text** until something is chosen, so nothing depends on the order of the events (ADR-0011). The link takes its place in one step of undo.
- **"Link to…"** is Ctrl+K, with a button in the toolbar and in the right-click menu. With the caret in a link it changes where that leads. It takes a web address too, and so does the list after `[[`, where a `|` ends the address and begins the words. In a text that is in no project it takes only web addresses.
- **A new entry** from the list is made without opening it, so that the user can go on writing. It is not offered if an entry has exactly that name.
- **Following** is Ctrl+click or Alt+Enter. The user stays in the text with the link, and the file shows beside it. With `#Youth` it shows that heading. In focus mode, that mode ends. A file that Lexi cannot show, such as a picture, gets its card instead.
- **A link that leads nowhere** is gray with a dashed line. Following it asks for a folder, those of the Compendium first, and opens the new file beside the text. One for which several files fit has a dashed line; following it asks which is meant, and the link then names that file.
- **The card** comes after half a second, or with Ctrl+Shift+K. It has the name, the type and the abstract, and no fields since step 12 (owner's decision, 5.1). It goes with the next key, when the mouse leaves the link and when the page scrolls.
- **As of the moment of the scene** (D18): the card shows the full name of then, and says so if it differs. Details of a scene has a short line for each character it links to: age and occupation, or else the role.
- **Web addresses** have a dotted line. The card shows the address and says that Lexi does not open it. Links in what is pasted from other programs stay plain words, because a web page is full of links that the writer never chose.
- **Text typed inside a link** now belongs to it. At both ends it still does not.
- **Where:** `app/src/lib/editor/linking.ts` tells what happens in the page, `TextLinks.svelte` does the rest for both halves, with `links.ts` for the list and `card.ts` for the card.
- **Tests:** the window suite `textlinks` runs in both halves, also with an input method that sends no start. The fuzz targets `read`, `settle`, `paste` and `links` have web addresses. By fuzzing, one fault was found: an address with a character that Markdown cannot say took the other formatting of its paragraph along. The app could not get there.
- **Speed:** the list shows within 26 ms and each letter typed in it within 20 ms (limit 50 ms), in the large sample project with a release build in WSL. Two others are at their limit of 100 ms, and not because of this step, since `main` before it measures about the same. Of four moves of a folder of 40 or 200 files, the first takes 91 to 112 ms (before: 87 to 123) and the others 60 to 84. Renaming a file with text that is not saved yet took 83 to 100 ms, and once 120 (before: 85 to 107).

### 3.8 Keywords in the text (step 7)

- **What is underlined:** all names of an entry, and its keywords (Q3). The names of themes are not, because "Hope" or "Loss" would light up everywhere; keywords given to them are. Each name has a switch, to leave out a nickname like "Red" or to take in the name of a theme.
- **How words match:** whole words only, and the longest wins, so "Harbour Guild" goes before "Harbour". "Mara's" counts as "Mara". Other forms, such as a plural, are added as keywords.
- **Capitals** (Q5): a keyword in lower case is found in any form. One with a capital is found only so, or all in capitals: the character Hope, but not the word "hope".
- **Where:** in all texts of the project except the entry's own.
- **How many** is a setting (Q4): every occurrence, the first of each entry in a paragraph, or the first of each entry in a file. It starts with every occurrence and holds for all projects.
- **Its look:** a thin dotted underline that does not disturb reading, on the marking layer that find uses. The file is not changed.
- **Switching it off:** a command shows and hides the underlines. In focus mode they do not show.
- **Two entries with the same keyword:** the hover card lists both.
- **The Archive** (Q15): archived entries underline nothing. Links that were kept (3.4) still work, and the card says that the entry is archived.
- **Mentions:** Details of a file lists the entries its text mentions, and Details of an entry the files that mention it, apart from those that link to it.
- **How:** matching is in `lexi-core`, with the `aho-corasick` crate (its license is checked before it is added). A keystroke looks again only at the block it changed.

**As built in step 7** (choices are Claude's unless the plan above or the profiles say otherwise):

- **A title** such as "Captain" is found only in front of a name, a suffix only behind one, and they are one mention with it: "Captain Mara Voss, PhD". A middle name, its first letter and a second family name are found only next to another name. Names that no longer hold are found too, because earlier books have them.
- **The switch** is a small U next to each name in the form. Off, a name is still found within a longer one: with "Red" switched off, "Red Voss" is still underlined, but "Red" is not. A title that is switched off is left out. The switch is for the text of the name: if several names in the form are the same, or one is that of the file, it goes for all of them. A name that is replaced keeps it. The header says `underline` only where that differs from the kind of name.
- **At the start of a sentence** the first letter can be a capital: "The Queen" for the keyword "the Queen". Lexi does not check that it is the start of one.
- **Of mentions that overlap** the first one counts, and of those that begin together the longest. A link takes no part in this: in "Mara [[Voss]]" the word "Mara" is still found.
- **Its look** is the dotted line on the marking layer, in gray. It works in WebKitGTK. A word in a link is not underlined, because the link leads somewhere already.
- **The setting** has a switch for the underlines and a list for how many. Alt+U switches them too. They show in every file of the project, and in none outside it.
- **What an underlined word does:** the card, Ctrl+click, Alt+Enter and Ctrl+Shift+K work as for a link. Only words that are underlined do so. If several entries fit, the card lists them with their folders, because they can have the same name, and following it asks which is meant. The text stays as it is.
- **Details** has "Mentioned in the text", each entry with a button that adds it to the links of the file, so a scene gets its characters without searching for them (Q10). Nothing is assigned by itself. "Mentioned in" lists the files that mention an entry. Both go by the files on disk, so they follow a moment after typing.
- **Not looked into** are blocks that Lexi shows but does not edit, such as lists and tables.
- **Where:** `keywords.rs` in `lexi-core` finds the words, `mentions.rs` in `lexi-project` collects them from the entries and keeps which file mentions what. `editor/mentions.ts` looks at a block when it is about to show, so opening a long file costs nothing more. `TextLinks.svelte` does what follows, for both halves.
- **Tests:** the window suite `keywords`, also with an input method that sends no start, and property tests for the matching.
- **Speed**, in the large sample project with a release build in WSL: all mentions in the 2,000 files are found in 22 ms (limit 500 ms), and only changed files are read again. A keystroke in 50,000 words with underlines takes 3 ms of work, and 2 ms without them. With the wait for the next frame both have a median of 17 ms, which is the rhythm of the display (limit 16 ms). The words are read again 200 ms after a change in the project, also after another kind of name in `lexi.yaml`, so that what the user has done shows first; without that wait, moving a folder took up to 132 ms. With it the first of four moves still took 107 to 111 ms (limit 100 ms; before this step 91 to 112).
- **Moving a folder** was made faster after that. The open files in it are read at the same time instead of one after the other, the Information pane looks its links up again only 100 ms after the change, and the index works out where the links lead once instead of twice, which halves its update to 6 ms. In five runs of the budgets, 39 of the 40 moves and undos took 57 to 97 ms, and one took 104. So the usual time is within the limit, with little to spare.

### 3.9 Tabs that show something else (step 8)

Today a tab always holds a text with its file. From this step on it can also hold a view: the cards of a folder, or the information about a file in full size.

- **Views** open, close, move to the other half and come back with the project like other tabs. They have nothing to save, so none of the questions about unsaved text concern them.
- **The Information viewer** is Details in a tab, with more room (owner's decision of 2026-12-19). A button in the pane opens it. For an entry with a long form, the text can stand in one half and the form in the other.
- **The risk:** as in step 3 of M3, this changes how tabs are built. The existing suites must pass unchanged.

As built in step 8 (all of it Claude's decisions, unless noted):

- **One document for each file.** A view shows the document of its file, the same one as the tab with the text. So both always say the same, and share their undo history. The tab with the text can be closed while a view of it is open: the document then stays behind the view, where it is saved, followed, restored after a crash and asked about like any other. Only the last tab that shows it lets it go.
- **To open it:** the button "Details in a tab" at the top of Details, or Shift+F9. With Ctrl the button opens it in the other half. From the view, the button "Show the text" or the same key goes back to the text. The tab is called "Mara Voss · Details", and a file has only one.
- **The pane next to it:** while the view is the tab in use, Details in the pane only says that they show there, instead of the same form twice. While the text is in use in the other half, both show, and a change in one shows in the other.
- **The focus** goes to the view itself and not into a field, so that no key changes something by chance. The commands for the text (formatting, find, links) are off in a view. Save, the commands for tabs, and undo work. They leave the focus in the view, also when the text shows in the other half. If undo changes the text or its style, which do not show there, Lexi goes to the text, in the half of the view.
- **It comes back** with the project, also where the text had no tab, and at its place when the user goes to another tab and returns. A version of Lexi that does not know views opens the text instead.
- **For step 9:** `Tabs` has the kinds of views in `ViewKind`. All of them show a file so far; the cards of a folder will be the first without one.
- **Tests:** `views.e2e.js`, and the last parts of `tabs.test.ts` and `session.test.ts`. The existing window suites passed unchanged.

### 3.10 Outline viewer (steps 9 and 10)

- **Cards** show the title, the abstract and the tags of what is in a folder, in its order. The abstract and the title can be changed on the card.
- **One folder,** or everything below it, with a switch (Q12). Step 9 builds the first: folders in it are cards too, and opening one shows its cards. The path above them leads back. Dropping a card on a folder's card moves it there.
- **Everything below it** (step 10): each folder is a section with its cards, and a card can be dragged from one straight to a place in another. Sections can be closed. Lexi remembers the choice for each project.
- **Opening it** (Q13): a command on a folder, in the right-click menu, with a key and as a button on its row while the mouse is over it. A click on a folder goes on opening and closing it in the tree.
- **It is the same list** as in the Explorer: both show the order from `folder.yaml` and change it with the same operations, with undo in the status bar. Dragging uses `drag.ts`, which was built for both.
- **Commands** are those of the Explorer: new, rename, move, archive, delete, Alt+Up and Alt+Down.
- **For all folders,** not only Publications. In the Compendium the cards are an overview of the characters. Where names decide the order, dragging makes it the user's own, as in the Explorer.
- **Opening a card's text:** Enter or a double click, in the same half. With "Open in the other half" the cards stay beside the text.

**As built in step 9** (choices are Claude's unless the plan above says otherwise):

- **To open them:** the button in the row of a folder while the mouse is over it, "Show as cards" in the right-click menu, or Shift+F8. The key works in the whole window: for the selected folder, or the folder of the selected file. On the cards it shows the text of the selected one, so it goes back and forth. F7 stays free for the spelling of M5.
- **The tab** is called "Part One · Cards" and comes back with the project. Another folder takes the place of the cards that are in use, instead of a tab for each. Cards follow their folder when it is renamed or moved, and close when it is deleted.
- **One selection.** The cards and the tree have the same one, and the same commands and menu. The commands are about where the user was last: from the cards never about something that is on no card. Showing the cards of a folder opens it in the tree too. A name is typed on the card, and a new file made from the cards does not open but stays a card.
- **Keys:** the arrow keys, Home and End, with Shift and Ctrl as in the tree. Enter opens a card, and Backspace goes to the folder around these. That folder's card is selected then.
- **The abstract** is written on the card with Shift+F2, the pencil on the card, or the menu. Leaving the field or Ctrl+Enter takes it, and Escape gives it up. If it cannot be saved, the field stays with what was written. Before a project or Lexi closes, what is still being typed is taken, and an abstract that failed before is tried again; if that fails, Lexi asks whether to go on without it. It is one step to undo: of a file whose document is open in its history, of anything else in the status bar.
- **The selected card has its document open** behind the cards, 0.12 s after it is selected. So Details beside the cards works as for a text, and Ctrl+Z takes back what was changed there. When another card is selected it is saved and closed. If it cannot be saved, because another program changed the file, it gets a tab of its own.
- **A name** that is being typed on a card counts also when the cards go, for example with a click in the other half. The user stays with what they went on with.
- **Both halves** can show cards, also of the same folder. The fields and the focus belong to the half that is used.
- **Folders** have their abstract and tags beside the cards. Without a selected card these are those of the folder that shows.
- **Tags** above the cards say on how many they are, and choosing one leaves only the cards that have it; with several, those that have all. A click on a tag of a card does the same. What does not show is no longer selected, and Shift selects only among what shows. A new card, or one that loses the tag while it is selected, shows until something else is selected. The choice is not kept.
- **Dropping:** a line shows the place between two cards, and the middle of a folder's card is the folder itself. The folders in the path above take cards too. The Archive has no order, as in the tree.
- **On disk** nothing is new: the abstract and tags of folders are those of ADR-0018. `Project::change_about` (`operations/metadata.rs`) changes them, and those of files that are not open.
- **Speed:** in the large sample project, with a release build in WSL, a folder of 40 files shows as cards, with their abstracts and tags, within 33 ms (limit 100 ms), and one of 200 within 73 ms (limit 300 ms).
- **Limits:** cards cannot be dragged to the tree or to the other half, and the place in the project itself, around Publications and the others, has no cards.
- **Tests:** `cards.e2e.js` with a real mouse, `cards.test.ts`, the last parts of `tabs.test.ts` and `projects.test.ts`, and `metadata_tests.rs`.

**As built in step 10** (choices are Claude's unless the plan above says otherwise):

- **The switch** "This folder / Everything in it" is above the cards of each folder that has folders in it. The choice is one for the whole project, for both halves and all cards, and is kept with the open tabs, outside the project's files.
- **A section** is the card of its folder as a heading, with the cards below it set in a little. So a folder's abstract, tags and name are changed there as on any card, and the commands about folders work. Sections stand where the folder stands in the order, also between two files, and can be in one another.
- **Closing a section:** the arrow in its heading, or Space on it. What was selected in it gives its place to the heading. Closed sections are kept with the project, follow their folder when it is renamed or moved, and open by themselves when a new file is made in them.
- **Dropping:** beside a card as before, in any section. On the upper edge of a heading in front of that folder, and on the rest of it at the start of the section, or into it if it is closed or empty. A narrow strip behind the last section takes what goes to the end of the folder around it. A folder goes with all that is in it, and never into itself. Nothing is dropped into a folder in the Archive.
- **Keys:** the arrow keys go through all sections, and each heading is a line of its own. Alt+Up and Alt+Down stay within the section, as in the tree. Enter or a double click on a heading shows the cards of that folder alone, with the sections in it, and Backspace leads back.
- **New files** go behind the selected card, or into the section whose heading is selected.
- **Shift+F8 from a text** goes back to the cards around it that are open in a tab, not only to those of its own folder.
- **Tags** count in all sections, closed ones too. The headings around a card that has the tag show with it, and a range of selected cards leaves them out.
- **Back to one folder:** if the selected card was in a section, that section's folder is selected.
- **Speed:** in the large sample project, with a release build in WSL, a manuscript of 200 scenes in five sections and the switch to it stay within the limit of 300 ms (5.2 has the times). `budgets.e2e.js` now has four parts, as it took longer than one test may.
- **Tests:** `sections.e2e.js` with a real mouse, and more in `cards.test.ts` and `projects.test.ts`.

## 4. Testing

| Layer | Tests |
|---|---|
| Engine (`lexi-core`) | Property tests: changing one entry of a header leaves all others alone; changing the target or the words of a link changes nothing else; keywords found block by block are those found in the whole. Fuzzing of the header's new entries and of changing links |
| Project (`lexi-project`) | The index after a series of random operations equals one made afresh. After any operation, also when stopped halfway and opened again, every link that led to a file still leads to it, unless it was to be removed. The `project` fuzz target gets links |
| Interface | Vitest for the rules of the list, the cards and the pane, without Tauri |
| Whole app | New suites for Details, links, keywords, views and cards, on both systems in CI. The suites for writing run with links and keywords in the text too |
| By hand | `docs/gates/M4_GATE.md`, in WSL, with a short part in Windows Sandbox |

**As built in step 11:**

- **Fuzzing:** a new target `keywords` checks that the names found in any text are whole characters, in order, not in links and never the entry's own. `project` now also changes the abstract and tags of files and folders. All ten targets ran for 15 minutes, twice side by side, without a fault.
- **Fixes:** a test of the Explorer read a new file in the moment in which it is still empty; it waits for the contents now. Nothing had to be fixed in the app.

## 5. Acceptance (step 12)

### 5.1 By hand

The owner fills the Compendium of a real project from step 5 on, and links and reorders in it as the steps arrive. Problems are reported as they come up. Then the checklist, [M4_GATE.md](../gates/M4_GATE.md): only what no test can judge, such as whether something is clear or disturbs writing (owner's request, 2026-12-31). Rows in other languages wait until M5 (owner's decision, 2026-12-24).

**Found while the list was made,** in pictures of all new parts in light and dark (Claude, 2026-12-31), and fixed:

- **A character's file gets another name,** and the header repeats the old one as the full or given name. Lexi does not write that (ADR-0018), but a user or another program can. The window then suggested no change to the other names, so "Correct it everywhere" left the linked words as they were. Now the repeated name counts as that of the file (`withOwnName` in `renaming.ts`).
- **In a narrow pane** the kinds of the names were cut off, such as "Formal ra". There each kind now has a line of its own, with the name below it.
- The list of moments in the window for renaming had another font.

**Row A1, the first round** (owner, 2026-12-31): five findings, all changed in step 12. What follows from the owner's words is the owner's decision, the rest Claude's.

| Finding | Now |
|---|---|
| The names of a new character should be filled in without a question, the given name first | They are written with the file, however it is made. "Use “Voss Mara”" and "Swap given and family name" change the order |
| The text of an entry should be a page to read, made from the details; what the page was for should be fields | Every entry of the Compendium opens as a profile, and the headings of all types are fields. The text of the file stays as "Notes" at its end, with "Edit the notes" (owner's answers to two questions). [character.md](../profiles/character.md) 2.1a says what is on it |
| Other examples in the empty fields; a list for Gender; a line for each habit, goal, conflict and secret | As the owner listed them, for major and minor characters |
| Relationships should begin with "+ Relationship" | The fields for a new one show after a click on it |
| The card of a name should have the abstract and no fields | Name, type and the whole abstract, or "No abstract yet." |

**Row A1, the second round** (owner, 2027-01-01): fourteen points, all changed in step 12. [character.md](../profiles/character.md) sections 2 and 3 have the details, with what is Claude's in them.

| Point | Now |
|---|---|
| Other examples for habits, abstract, Race, Personality and Cognition | As the owner wrote them |
| Ethnicity, Nationality, Morality, Desires and Fears; Knowledge, Skills and Abilities apart; a line for each trait | New fields |
| The examples can be hidden | "Hide prompts" beside "As of", for all entries |
| "Use “Voss Mara”" says the same as the swap | Gone. "Swap given and family name" stays |
| A primary name, which the file has | A list at the top of the names: the full name at first, or a nickname and others. Choosing one renames the file |
| Prefixes and suffixes | A section and a menu each |
| No names to fill in that only join others | Legal name, formal name, full nickname and middle initial are gone, and are found in texts without being filled in |
| A folder for those who are only referenced | `Characters/Referenced`, with the form of a minor character. In projects that exist already it shows too, and is made on disk with the first file in it. A name that it shares with an entry of the story is that entry's |
| A right click on a name under "Mentioned in the text" goes through the places | Each click selects the next place, and after the last one the first again. "2 of 5" shows beside the name. It works for every entry there, not only for characters (Claude) |

**A review of these changes** (2027-01-01) found five problems, which are fixed:

- Renaming a character in the Explorer to a name that it has already, or to one such as "The Stranger", replaced one of its other names. What happens now is in [character.md](../profiles/character.md), D24.
- Several lines that were pasted into a field with lines were written twice if a key left the field at once.
- A character with a header that cannot be read could not get a name of several words. Its file is renamed now, and the header stays as it is.
- The four kinds of names that are gone lost their meaning in files that have them: a middle initial was underlined in "Plan A.", and the others did not follow a new family name.
- Choosing another primary name lost a name that only the file had said (found while fixing the others).

**How the profile is built** (Claude): the tab of an entry has its text as before, and `Tabs` shows a view in place of it (`"profile"`) until the user goes to the notes, which holds while the tab is open. An undo that changes the text shows the notes. When a file moves into the Compendium or out of it, its tab follows. `profile.ts` lays the page out from the same lists as the form, and `ProfilePage.svelte` shows it.

**A character that nothing links to** is renamed without a question, as before. Its given and family name now follow the file, because a new character has them in its header (Claude). The order of the new name is that of the old one, whatever most characters of the project have.

**Speed with the profile** (Claude, 2026-12-31): the notes are drawn just after the rest, because a text that is open while its folder moves into the Compendium becomes notes. Without that, such a move took 8 ms more. With it, the first move of a folder takes 88 to 104 ms, against 90 to 99 ms before the profile, measured in turns. So it stays close to its limit of 100 ms. One rename with text that is not saved yet took 152 ms, and 17 others 77 to 111 ms (before the profile: 80 to 104). The details of the entry that 212 files link to show within 70 ms.

### 5.2 Budgets

Accepted by the owner on 2026-12-29 (Q16), for the large sample project: 2,000 files, a million words, 600 entries. Those of M2 and M3 still hold, above all 16 ms for a keystroke in 50,000 words, now with keywords underlined, and 100 ms for a rename when nothing links to the file.

| Budget | Limit |
|---|---|
| The index is ready, after the Explorer shows | 1 s |
| Renaming an entry that 200 files link to, until all are written | 2 s |
| The list after `[[`, and each letter typed in it | 50 ms |
| Details of a file, with what links to it | 100 ms |
| Where an entry is mentioned in the whole project | 500 ms |
| A folder with 40 cards; with 200 | 100 ms; 300 ms |
| A manuscript with 200 scenes, in sections | 300 ms |

**Measured in step 11** on the owner's machine in WSL, with a release build (2026-12-31). Each time is the slowest try, until the page has the result. The index and the mentions were measured in the engine alone, without the window.

| | Limit | Slowest |
|---|---|---|
| The index made from nothing (the files are already in memory) | 1 s | 13 ms |
| Rename an entry that 213 files link to, with its linked words, or undo that | 2 s | 725 ms |
| The list after `[[` / each letter typed in it | 50 ms | 25 ms / 20 ms |
| Details of an entry that 212 files link to | 100 ms | 61 ms |
| All mentions in the project, found for the first time | 500 ms | 27 ms |
| A folder with 40 cards / with 200 | 100 ms / 300 ms | 35 ms / 84 ms |
| A manuscript with 200 scenes in sections / the switch to it | 300 ms | 68 ms / 59 ms |
| A keystroke in 50,000 words with names underlined, without the wait for the next frame | 16 ms | median and 95th percentile 3 ms |
| Open the project | 1 s | 33 ms |
| Open a chapter of 5,000 words | 100 ms | 92 ms |
| Rename an open file | 100 ms | 67 ms |
| The same with text that is not saved yet | 100 ms | **107 ms** |
| Reorder a file | 100 ms | 61 ms |
| Move a folder of 40 or 200 files, or undo that | 100 ms | 92 ms |
| A file made by another program | 2 s | 302 ms |

The 107 ms came once, in the first such rename after a start; in four other starts the same day it was 89 to 99 ms, and later ones take 82 to 92 ms. Claude left it so: what is left are the safe writes to the disk and reading the project again. The version from before step 8, measured in turns with the one after step 10, takes the same times, so the views and cards made nothing slower.

**On Windows** no limits are agreed. GitHub's machine, with a debug build, takes about 460 ms for a rename and 3 s for that of an entry with 213 links. In the engine alone, with a release build on the owner's Windows, a rename and reading the project again take 160 to 190 ms, and the entry with its links 0.7 to 0.9 s. Nearly all of the first is opening all files of the project twice, once for their titles and once to see whether they have changed, before the operation and again after it; Windows takes far longer than Linux to open a file. More than four threads do not help, and the waits for the disk matter only for the entry with links. Opening each file once for both would save perhaps a third. That is left until the Windows Sandbox shows in step 12 how it feels (Claude's choice).

## 6. Risks in this milestone

| Risk | Response |
|---|---|
| Changing links in many files at once damages one, or stops halfway | Only the target's bytes change, and the result is read again before it is written; safe replacement as for every file; the list in `.lexi/` that finishes the work; property tests that stop anywhere |
| Links in open files and their undo history are forgotten | Tests that rename while the file is open, then undo and redo past it |
| The list after `[[` breaks typing in one of the webviews or with an input method | The engine stays the only source of truth; input tests before the list gets its looks |
| WebKitGTK draws dotted underlines on the marking layer badly or not at all | Tried first in step 7; a plain thin line or a faint background instead |
| Underlines everywhere disturb writing | A quiet look, a switch, the rule for capitals, none in focus mode |
| Tabs for views upset opening, closing and restoring | A step of its own, with the existing suites unchanged |
| The header grows, and other programs change it too | One entry at a time, as with the style; the check for changes on disk |
| A rename changes words it should not | Only linked words that are exactly one of the entry's names; the list to correct before it starts; undo |
| The scope is large, and larger with the names and the sections | Steps 9 and 10 do not depend on steps 5 to 7. The sections, web addresses, mentions and the Information viewer can move behind 0.2, if the owner agrees |

## 7. Owner answers (2026-12-29)

| # | Question | Answer |
|---|---|---|
| Q1 | When an entry is renamed, do linked words in the text change too? | Lexi asks: make a new entry instead, rename all references in the matching form of the name, or remove the links (3.4). For this an entry has a list of names of different kinds, ready-made and own; it starts with one (3.6). In M4 this covers linked words, in M5 also names in plain text |
| Q2 | Links by name only, or always with the whole path? | By name while it is the only file with it, else with the path (3.2) |
| Q3 | Which names are underlined without doing anything? | All but those of themes, with a switch for each name (3.8) |
| Q4 | Every occurrence, the first in a paragraph, or the first in a file? | All three, as a setting (3.8). The start with every occurrence is Claude's choice |
| Q5 | Do capitals matter? | Yes, if the name or keyword has one (3.8) |
| Q6 | How does an entry open from the text? | Ctrl+click, in the other half (3.7) |
| Q7 | Which fields do the forms have? | The owner gives the lists when step 5 is built, and the kinds of names too (3.6) |
| Q8 | What decides the type of an entry? | Its folder (3.1) |
| Q9 | Which kinds of relationships? | A ready-made list, and own ones for each project (3.6) |
| Q10 | How do characters and places get to a scene? | The owner assigns them; Lexi suggests those the text mentions (3.5) |
| Q11 | What are keywords on scenes and notes for? | Tags (3.5) |
| Q12 | Do the cards show one folder, or a whole manuscript? | Both, with a switch (3.10) |
| Q13 | How do the cards of a folder open? | With a button, the menu and a key. A click stays as it is (3.10) |
| Q14 | Do folders get an abstract? | Yes, and tags (3.1) |
| Q15 | What happens when an entry is archived? | Its names are no longer underlined, and Lexi asks whether to keep the links or remove them (3.4) |
| Q16 | The new budgets? | Accepted (5.2) |
| | Compendium or cards first? | The Compendium (section 2) |
| Q17 | Does the name chosen for the Compendium change only what Lexi shows, or the folder on disk too? (asked on 2026-12-29) | The folder too, so that it is the same everywhere. It is a setting of each project, not of the program (3.6) |

During M4 the owner accepted ADR-0018 (step 1) and decided the fields, the kinds of names and the relationships (`docs/profiles`, 2026-12-29). The owner accepted ADR-0019 the same day (step 5a).
