# M4 gate: how to run it

How to run the acceptance checks of M4 ([M4_PLAN.md](../plans/M4_PLAN.md) section 5, step 12). When they pass, version 0.2 is published for Linux and Windows.

The list is short on purpose (owner's request, 2026-12-31). It has only what no test can judge: whether something is clear, whether it feels right, and whether it disturbs writing. What the tests cover instead is in part C.

| Part | Where | What |
|---|---|---|
| A | WSL | Rows A1 to A8, decisions D1 and D2 |
| B | Windows Sandbox | Rows B1 and B2, decision D3 |

"Pass" means: you would leave it as it is. Anything else is a finding, also if it works as planned. Rows in other languages wait until M5 (owner's decision, 2026-12-24).

## A. WSL

### Setup in WSL

1. Build the app:

   ```sh
   cd ~/code/lexi && git fetch && git switch m4-step12-acceptance && git pull && git log --oneline -1
   cd app && pnpm install --frozen-lockfile && pnpm tauri build --no-bundle
   ```

2. **Make a copy of a real project** and open only the copy: some rows rename and move things. It should have a chapter or two of text.
3. Start Lexi with the block "Each time" in [M2_GATE.md](M2_GATE.md) section A1.

### Rows in WSL

The rows build on each other, so go from top to bottom. Try each without looking anything up. If you have to search, that is a finding.

| # | Steps | Passes when |
|---|---|---|
| A1 | **A profile.** In the Compendium, make a character from your project and fill in what you really know about them. Give them a second name, and a relationship to another character. Then open that other one. Read the page that shows in the middle, and write something into its **Notes**. Look at a place or an organization too (third round: this changed after your findings of 2026-12-31 and 2027-01-01). Give someone a nickname and choose it as the **Primary name**. Put someone who is only spoken of into **Referenced**. In a scene, right-click a name under **Mentioned in the text** a few times | You find the fields you want, the rest is not in the way, and the relationship reads right from both sides. The page reads like a profile, and you know where to change what it says. It is clear what the file is called and why. Note labels that are unclear and fields you missed |
| A2 | **Moments.** In the tab **Moments** of the Information pane, make two moments. Let something about the character change between them, such as their age or a name. Look at the profile with **As of** at each moment and at **Now** | You can tell beforehand what will show, and you always know whether you are changing the present or the past |
| A3 | **Links while writing.** Write half a page in a scene. Type `[[` for a few links, one of them to an entry that does not exist yet | The list helps, and does not get in the way of writing |
| A4 | **Underlines.** Read a chapter of your own with the names underlined, for a few minutes. Rest the mouse on some names, and Ctrl+click one | The lines do not disturb you, and few wrong words have one (note which). The card comes neither too early nor too late, and the abstract on it tells you enough. After Ctrl+click you know which half you are in |
| A5 | **Another name.** Rename that character in the Explorer. Read the four choices before you take **Correct it everywhere**, then the list of names | You know what each choice will do before you take it. The scene says what you expected afterwards |
| A6 | **Archiving.** Move an entry that has links to it to the Archive, and read the question | It is clear what happens to the links with each answer |
| A7 | **Moving cards.** Show a manuscript as cards and switch to **Everything in it**. Drag cards within a section, into another one, to its start and its end. Drag a whole folder | You see where a card will land before you let go, and it lands there |
| A8 | **Planning on cards.** Write the abstracts of a few scenes on their cards, give some a tag, and show only those with it. Go to a text and back to the cards | You would plan a book this way. Note what stops you |

### Decisions

| # | Question | Today |
|---|---|---|
| D1 | How often should a name be underlined when someone starts with Lexi? Try the three choices in Settings while you do row A4 | Every time |
| D2 | On cards in sections: click a card, then Shift+click one in the next section. Is it right that this takes the whole folder in between, as in the Explorer? | The whole folder is selected |

## B. Windows Sandbox

This is the app as others will get it. What is worth looking at is the speed, because Windows opens files more slowly than Linux (M4_PLAN 5.2), and the feel of the mouse.

### Setup in the Sandbox

1. Get `lexi-windows-…` from the [latest run](https://github.com/brandalorian-dev/lexi/actions/workflows/downloads.yml) of the branch, and unpack the zip file in it on your PC. Do not start `lexi-app.exe` there: Smart App Control would block it.
2. For row B1, make the large sample project, in PowerShell from the folder of the repository:

   ```powershell
   cargo run --release -p lexi-project --example sample_project -- C:\LexiGate
   ```

3. Start **Windows Sandbox**. Copy the unpacked folder and `Large sample` into its **Documents**, and start `lexi-app.exe`. **Everything in the Sandbox is deleted when you close it.**

### Rows in the Sandbox

| # | Steps | Passes when |
|---|---|---|
| B1 | Open `Large sample` (2,000 files). Rename a few scenes, move a folder and undo it, and rename a character in Characters, Major, with **Correct it everywhere** | Nothing makes you wait long enough to wonder whether it worked |
| B2 | Show a novel as cards with **Everything in it** and drag some between the sections. Then open a scene, read a page with the underlines, and rest the mouse on a name | Dragging feels right, and the lines and the card are easy to see and to read |

| # | Question | Today |
|---|---|---|
| D3 | Is a rename in the large project fast enough on Windows? If not, Claude makes Lexi open each file once instead of twice, which may save a third (M4_PLAN 5.2) | 0.16 to 0.19 seconds for the files alone on your PC, 0.7 to 0.9 with 200 links; showing it comes on top |

## C. What you need not check

| Covered by tests, on both systems at each change | Where |
|---|---|
| No link breaks, also if Lexi is stopped halfway; undo is exact | Property tests, fuzzing |
| Each command, key, menu and button of the new parts; dragging puts files where the line was | Window suites with a real mouse and real keys |
| Typing, also with input methods, with the list after `[[` and with underlines | Window suites, in both halves |
| Files that other programs change; tabs and cards that come back at the next start | Window suites |
| The limits for speed in WSL | `budgets.e2e.js`, results in M4_PLAN 5.2 |
| Nothing in the new parts is cut off or hard to see, in light and dark | Claude looked at pictures of them, made in WSL (2026-12-31) |
| The packed downloads start on both systems and hold the licenses | `downloads.yml` |

Not repeated by hand, because M4 did not change it (Claude's choice): the Ubuntu desktop (M3_GATE part A), unpacking and first start on Windows (M3_GATE part F), and the lists of M1 to M3. Rows A3 and A4 are the check by hand that writing still feels as before.

## Reporting

Reply in the chat, for example "A1 pass, A2 fail (…), D1 first in a paragraph". Claude writes the results into M4_PLAN section 5 and fixes or lists what failed. A fix needs only its own rows again.
