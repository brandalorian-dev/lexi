# M2 gate: how to run it

How to run the acceptance checks of M2 ([M2_PLAN.md](M2_PLAN.md) section 5, step 11). M2 is checked by hand in WSL only. The Windows parts, C and D, wait for a later milestone (owner's decision, 2026-12-24); they stay here so that they are ready then.

| Part | Where | What |
|---|---|---|
| A | WSL | Setup, the M1 checklist, the M2 checklist, the budgets |
| B | WSL | The chapter |
| C (later) | Windows Sandbox | The M1 and M2 checklists and the budgets, in the real Windows app |
| D (later) | Edge on Windows | The rows that need an input method or another keyboard |

Parts A and B can overlap: start the chapter as soon as rows F1 to F5 pass, so that its text is safe.

Not run yet: part C has never been tried on this PC. Its first start is a check of its own (C3). If it fails, stop there and send the log.

## A. WSL

### A1. Setup

Update and build the app with the release engine:

```sh
cd ~/code/lexi && git switch main && git pull && git log --oneline -1
cd app && pnpm install --frozen-lockfile && pnpm tauri build --no-bundle
```

Report the commit that `git log` shows with your results.

Install LibreOffice for the clipboard rows (once):

```sh
sudo apt-get update && sudo apt-get install -y libreoffice-writer libreoffice-gtk3
```

Make the test files (once, or again to start afresh):

```sh
mkdir -p ~/lexi-gate && cd ~/lexi-gate
cat > raw.md <<'END'
- a list at the very start
- its second item

Some text between the blocks.

| Day | Tide |
|---|---|
| Monday | low |

![A lighthouse](lighthouse.png)

More text after them.

~~~
code that stays as it is
~~~
END
cp raw.md raw-before.md
```

The input methods and fonts are set up as in [M1_GATE.md](M1_GATE.md) section 1. If you did that for M1, nothing more is needed.

**Each time**, start Lexi from one WSL terminal with this block:

```sh
export GTK_IM_MODULE=fcitx QT_IM_MODULE=fcitx XMODIFIERS=@im=fcitx
fcitx5 -d --replace --disable=wayland,waylandim
sleep 2
~/code/lexi/target/release/lexi-app
```

Switch input methods from a second terminal, as in M1_GATE: `fcitx5-remote -s` followed by `keyboard-us`, `mozc`, `keyboard-us-intl` or `hangul`.

### A2. The M1 checklist

Go through rows 1 to 9 and 5b of [M1_GATE.md](M1_GATE.md) section 3. They show that nothing in input broke since M1. M2 changed what you should see in a few of them:

- **Row 4:** text copied inside Lexi, or to a program that knows formatting, now keeps its formatting.
- **Row 6:** click **Smart punctuation: on** in the status bar to turn it off first, or `'` then Space gives a curly quote. Turn it on again afterwards.
- **Row 8:** typing over a selection is now undone in one step, not two.
- **All rows:** the grey blocks now have a label, such as "List · kept as it is". In Show Markdown, an empty paragraph is a line with `&nbsp;`.

### A3. The M2 checklist

Go through section 1 below.

### A4. Budgets

Go through section 2 below.

## B. The chapter

Write a full chapter over several real sessions: new text, revising, formatting, pasting from elsewhere, find and replace, closing and reopening.

- Save it in a folder of its own, for example `~/writing`, not inside `~/code/lexi`.
- Crash recovery comes in M3. Give a new file its name (Ctrl+S) before writing much: autosave only works once the file has one. Copy the folder somewhere else after each session.
- Report problems as they come up, with what you did just before. The input event log helps when a key did something wrong (M1_GATE, "If a row fails").

One decision is due once the chapter is written. The other, whether blank paragraphs are saved, was made on 2026-12-23: they are (ADR-0013, row F6).

| Decision | Today | Note while writing |
|---|---|---|
| **Indent and line spacing per paragraph** | One setting for the whole file; only alignment is set per paragraph | Was there a passage, such as a letter or a poem, that needed its own? |

## C. Windows Sandbox

Not part of M2. Done in step 14 of M3, together with part D of [M3_GATE.md](M3_GATE.md).

Windows Sandbox is a clean, throwaway Windows in a window. The unsigned app runs there without changing any security setting on your PC. **Everything inside is deleted when you close it**, except what is in `C:\LexiGate`, which it shares with your PC.

### C1. Switch it on (once)

1. Press Start, type **Turn Windows features on or off** and open it.
2. Tick **Windows Sandbox**, click OK and restart when asked.

### C2. Prepare the folder (once)

Paste this into PowerShell on Windows. It makes `C:\LexiGate` with the test file, the start script and the Sandbox settings:

```powershell
$gate = 'C:\LexiGate'
New-Item -ItemType Directory -Force "$gate\app" | Out-Null

@'
- a list at the very start
- its second item

Some text between the blocks.

| Day | Tide |
|---|---|
| Monday | low |

![A lighthouse](lighthouse.png)

More text after them.

~~~
code that stays as it is
~~~
'@ | Set-Content "$gate\raw.md" -Encoding ascii

@'
# Runs inside Windows Sandbox: copies Lexi in, points it at WebView2 and starts it.
$gate = 'C:\LexiGate'
$log = "$gate\start-log.txt"
$app = 'C:\Lexi\lexi-app.exe'
$docs = [Environment]::GetFolderPath('MyDocuments')
"$(Get-Date -Format s) Windows $([Environment]::OSVersion.Version)" | Add-Content $log
try {
  if (-not (Test-Path $app)) {
    New-Item -ItemType Directory -Force 'C:\Lexi' | Out-Null
    Copy-Item "$gate\app\lexi-app.exe" $app -ErrorAction Stop
    Copy-Item "$gate\raw.md" "$docs\raw.md"
    Copy-Item "$gate\raw.md" "$docs\raw-before.md"
    $link = (New-Object -ComObject WScript.Shell).CreateShortcut("$([Environment]::GetFolderPath('Desktop'))\Lexi.lnk")
    $link.TargetPath = 'powershell.exe'
    $link.Arguments = "-ExecutionPolicy Bypass -File $gate\start.ps1"
    $link.Save()
  }
  # The Sandbox has WebView2 but does not register it, so apps do not find it by themselves.
  $webview = Get-ChildItem 'C:\Program Files (x86)\Microsoft\EdgeWebView\Application' -Directory -ErrorAction SilentlyContinue |
    Where-Object { $_.Name -match '^\d+(\.\d+){3}$' -and (Test-Path "$($_.FullName)\msedgewebview2.exe") } |
    Sort-Object { [version]$_.Name } | Select-Object -Last 1
  if ($webview) { $env:WEBVIEW2_BROWSER_EXECUTABLE_FOLDER = $webview.FullName }
  "WebView2: $(if ($webview) { $webview.Name } else { 'not found' })" | Add-Content $log
  $lexi = Start-Process $app -PassThru -ErrorAction Stop
  Start-Sleep -Seconds 5
  "Lexi: $(if ($lexi.HasExited) { "ended at once, code $($lexi.ExitCode)" } else { 'running' })" | Add-Content $log
} catch {
  "Failed: $_" | Add-Content $log
}
'@ | Set-Content "$gate\start.ps1" -Encoding ascii

@'
<Configuration>
  <MemoryInMB>8192</MemoryInMB>
  <MappedFolders>
    <MappedFolder>
      <HostFolder>C:\LexiGate</HostFolder>
      <SandboxFolder>C:\LexiGate</SandboxFolder>
      <ReadOnly>false</ReadOnly>
    </MappedFolder>
  </MappedFolders>
  <LogonCommand>
    <Command>powershell.exe -ExecutionPolicy Bypass -File C:\LexiGate\start.ps1</Command>
  </LogonCommand>
</Configuration>
'@ | Set-Content "$gate\Lexi.wsb" -Encoding ascii
```

### C3. Start Lexi

1. Open the CI runs for `main`: https://github.com/brandalorian-dev/lexi/actions/workflows/ci.yml?query=branch%3Amain
2. Open the latest run with a green tick and download `lexi-app-windows-debug` under Artifacts. You need to be signed in to GitHub. Downloads are kept for 14 days.
3. Unzip it and put `lexi-app.exe` into `C:\LexiGate\app`. Do not start it there: Smart App Control would block it.
4. Double-click `C:\LexiGate\Lexi.wsb`. Lexi opens by itself after the Sandbox has started. To start it again later, use the **Lexi** shortcut on the Sandbox's desktop.

**This start is the first check.** If Lexi does not open, send `C:\LexiGate\start-log.txt` and any message shown, and do part D meanwhile. Please do not switch Smart App Control off for this.

The app is the one CI tests, with the release engine inside, so it is right for the budgets too.

### C4. The checks

1. The M1 checklist, rows 1 to 4 and 7 to 9, with the changes listed in A2. For row 7 copy the emoji from M1_GATE: Win+. may open the picker of your own Windows instead.
2. The M2 checklist (section 1), except the rows marked D.
3. The budgets (section 2).

Save test files in the Sandbox's **Documents**, as `C:\LexiGate` is a shared folder and may save differently. Copy anything you want to keep to `C:\LexiGate` before closing the Sandbox.

**Clipboard rows:** Word and Excel stay on your own Windows. The Sandbox shares the clipboard with it, so copy in Word and paste into Lexi in the Sandbox. If formatting is lost, tick **Show last paste** in the debug panel (Ctrl+Shift+D). "No HTML" means the shared clipboard may have dropped the formatting before it reached Lexi: repeat the row in Edge (part D) with Ctrl+V and note both results.

## D. Edge on Windows

Deferred: not part of M2.

Input methods would have to be installed again at each start of the Sandbox, so these rows use Edge on your own Windows, as in M1. It has the same engine as WebView2. The keyboards are set up as in [M1_GATE.md](M1_GATE.md) section 2. In a WSL terminal, after A1:

```sh
cd ~/code/lexi/app && pnpm exec vite preview --port 1420 --strictPort
```

Open http://localhost:1420 in Edge, and stop the server with Ctrl+C when done. Edge cannot open or save files, and Paste in Lexi's right-click menu does nothing there.

Do rows 5, 5b and 6 of the M1 checklist, and the rows marked D in section 1.

## 1. The M2 checklist

For M2, do every row in WSL except S5 and I1 to I3: checks in other languages wait until M5 (owner's decision, 2026-12-24), and S5 is for Windows only. When the Windows checks are taken up, do every row in the Sandbox, but those marked **D** in Edge. **Sample** and **Empty** are buttons in the debug panel (Ctrl+Shift+D).

### Files

| # | Steps | Passes when |
|---|---|---|
| F1 | New document, type a line, Ctrl+S. Cancel the dialog. Ctrl+S again, and save as `first` without an ending | Cancel changes nothing. The file is then `first.md`, and the status bar shows its path |
| F2 | Type more and wait 5 seconds | The title has a dot (●) while there are unsaved changes, and it goes without your saving |
| F3 | Save As `Café – 2.md`, then New, then open that file with Ctrl+O | The dialogs start and end normally, and the text comes back as it was |
| F4 | New, type a word, then close the window with its close button. Answer Cancel; close again and answer **Save**, then cancel the dialog; close again and answer **Don't save** | Lexi closes only after the last answer |
| F5 | Open `first.md` in Lexi. Change it in another program (Notepad, or `echo more >> first.md`) and save. Then type in Lexi and wait. Click **Choose what to do…**. Do it three times, once for each answer | A bar says that another program changed the file, and nothing is overwritten until you answer. Each answer does what it says |
| F6 | Type two paragraphs with three blank ones between them, and press Enter twice after the last. Save, close Lexi and open the file again. Then open `raw.md`, press Up at the very top, add a word to "More text after them." and save | All blank paragraphs are still there, and a word can be typed in each. `raw.md` has the new word and no blank paragraph at the top |

### Toolbar and shortcuts

| # | Steps | Passes when |
|---|---|---|
| T1 | Select a word and click each of bold, italic, underline, strikethrough and the alignments, then click in the text and add a scene break | Each button changes the text and shows as on. The selection stays |
| T2 | The same with the keys: Ctrl+B, I, U; Ctrl+Shift+X; Ctrl+L, E, R, J; Ctrl+Enter; Ctrl+Alt+1 and Ctrl+Alt+0; Ctrl+Shift+Q | The same results. Ctrl+R aligns right and does not reload the page |
| T3 | Open the style list with the mouse and choose Heading 2. Then with the keyboard: F10, arrow keys to the list, open it with Space (on Windows also with Alt+Down), choose with the arrows and Enter | Only the style you chose is applied, and typing goes on in the page |
| T4 | Press Tab in the page. Press F10, the arrow keys, then Escape | Tab does nothing. The toolbar can be walked through, and Escape goes back to the same place in the text |
| T5 | With unsaved text, press F5, F7, Ctrl+P and Alt+Left | Nothing happens and the text is still there |

### Style and zoom

| # | Steps | Passes when |
|---|---|---|
| S1 | In a saved file, open the font list in the Information pane and choose another font with the mouse, then one with the keyboard | The list shows the system's fonts, the page changes, and typing goes on in the page |
| S2 | Change size, first-line indent, line spacing and the space after paragraphs. Undo one. Save, close Lexi and open the file again | Each change shows at once, undo takes one back, and the rest is there after reopening |
| S3 | Click **Use the defaults** | Windows: the text is in Georgia. WSL: the panel says that Georgia is not installed and what is shown instead. If the Sandbox lacks Georgia too, check this row in Edge |
| S4 | Zoom with Ctrl+Plus, Ctrl+Minus and Ctrl+0, on the main keys and on the number pad, and with the buttons in the status bar | The page grows and shrinks, and the text you were at stays in view |
| S5 (D) | Add the **German** keyboard under English in Windows settings, switch to it with Win+Space and repeat S4 on the main keys. Windows only | As S4 |

### Blocks Lexi keeps as they are

Open `raw.md`.

| # | Steps | Passes when |
|---|---|---|
| R1 | Go down through the file with the Down key and back with Up, then with Right and Left | Each block is labelled (List, Table, Image, Code) and the caret stops on it once, as a whole |
| R2 | Press Delete with the caret on the table, then Ctrl+Z. Drag from "Some text" onto the table and beyond, both downwards and upwards | The table goes and comes back whole. The dragged selection includes it whole |
| R3 | With the caret on the table press Enter, type a word, and undo. At the very start of the file press Up and type a word, then undo | The word goes into a paragraph of its own, between the table and the image, or above the list |
| R4 | Add one word to "More text after them.", save, then compare. WSL: `diff ~/lexi-gate/raw-before.md ~/lexi-gate/raw.md`. Sandbox, in PowerShell: `cd ([Environment]::GetFolderPath('MyDocuments')); fc.exe raw-before.md raw.md` | Only that line differs |

### Clipboard

In WSL use LibreOffice Writer, and Excel on Windows for the cells: copying in LibreOffice Calc crashes WSL's display server (WSLg 1.0.79), which closes every Linux window. For the Sandbox use Word and Excel. First make a test document with a heading, bold, italic and underlined words, a quote, a list, a table and a centred line. Use invented text, as samples may end up in the public repository.

| # | Steps | Passes when |
|---|---|---|
| C1 | Copy the whole test document and paste it into Lexi with Ctrl+V | Heading, bold, italic, underline and centring arrive. The list and the table arrive as paragraphs. Colours and fonts do not |
| C2 | Copy **Sample** from Lexi into the other program | Heading, bold, italic and the quote arrive |
| C3 | Copy a few spreadsheet cells. Paste with Ctrl+V, then with **Paste** in Lexi's right-click menu | Both give the same: one paragraph per row, tabs between the cells |
| C4 | Copy some formatted text from a web page. Paste it with Ctrl+V, then with Ctrl+Shift+V | The first keeps bold and italics, the second is plain |
| C5 | Select a word and right-click it: Cut, then Paste. Right-click elsewhere. Open the menu again and use the arrow keys, Enter and Escape | The menu is Lexi's own, the selection is kept when you click inside it, and each entry works |

After C1 and C3, tick **Show last paste**, copy what it shows into a text file and send it (`C:\LexiGate` is a good place). These become real samples for the tests, once Claude has checked them for names and paths.

### Typing aids and find

| # | Steps | Passes when |
|---|---|---|
| A1 | Type `"Wait--" he said. "It's late..."`, then press Ctrl+Z once | Curly quotes, a dash and an ellipsis appear as you type. Ctrl+Z takes back only the last change |
| A2 | Turn **Smart punctuation** off, type the same, and turn it on again | Quotes, `--` and `...` all stay as typed |
| A3 | Open **Sample**. Ctrl+F, type `the`, then Enter, Shift+Enter, F3 and Shift+F3. Try Match case and Whole words | All matches on screen are marked, the count follows, and you go from match to match |
| A4 | Ctrl+H, replace `the` with `a`: Replace once, then Replace all, then Ctrl+Z | One changes, then all. Ctrl+Z brings back everything Replace all changed |
| A5 | Edit the text with the find bar open, then press Escape | Marks and count follow the text. Escape closes the bar and removes the marks |

### Input methods

Deferred until M5: not part of M2.

| # | Steps | Passes when |
|---|---|---|
| I1 (D) | With Japanese on, select a word and press Ctrl+B, then put the caret in the text and press Ctrl+Enter. Then compose `nihongo` and press Ctrl+B before Enter | The shortcuts work while nothing is being composed. During a composition none runs and no text is lost or doubled |
| I2 (D) | With Japanese on, type `nihongo`, press Space twice so the list of candidates shows, then Tab | Tab moves in the candidates or does nothing. It never leaves the page |
| I3 (D) | Open **Sample** and press Ctrl+Enter twice at the end of a paragraph. Put the caret on the first of the two scene breaks and write 日本語, then 한글 in the same way | The text goes between the scene breaks, once |

## 2. Budgets

Start Lexi, press Ctrl+Shift+D for the debug panel and close other heavy programs. The limits are in M2_PLAN 5.3.

1. Click **50,000 words**, open the find bar (Ctrl+F) and type `the`. Click **Time typing** and wait about a minute. Report the line `without the frame wait` (95th percentile, limit 16 ms).
2. Click **100,000 words**, then **Time find**. Report both lines (Find, limit 100 ms; Replace all, limit 1 s).
3. Save that document as `big.md`, add a word and press Ctrl+S. Report **saved** (limit 200 ms).
4. New, then open `big.md`. Report **File read**, which includes drawing the document (limit 1 s).

The Sandbox is a virtual machine and may be slower than your PC. If it misses a limit, also do 1 and 2 in Edge, and click **100,000 words** there for the **Open** figure.

## 3. Reporting

Reply in the chat with the commit, then for example "WSL: F1 pass, F2 fail (…)", and the budget lines. Claude writes the results into M2_PLAN section 5 and fixes or lists what failed. A fix needs only its own rows again.

The owner closed M2 on 2026-12-24, with every WSL row and the budgets passed. The chapter and the decision in part B are carried over (M2_PLAN 5.6): part B still applies, and problems found while writing are reported in the same way.

Left out on purpose:

- **Windows checks by hand.** They wait for a later milestone (owner's decision, 2026-12-24). M2_PLAN section 4 lists what stays unchecked until then.
- **Checks by hand in other languages** (rows S5 and I1 to I3). They wait until M5 (owner's decision, 2026-12-24). Rows 5, 5b and 6 of the M1 checklist passed in WSL during M2.
- **Installers and signing.** They wait until close to M10 (owner's decision, 2026-12-22).
- **The chapter on Windows.** Without a signed app it could only be written in the Sandbox, which forgets everything when closed.
- **Input methods in the Windows app itself.** They passed there by hand in M1, CI replays their events in the real app on every pull request, and part D covers what M2 added.
