# M3 gate: how to run it

How to run the acceptance checks of M3 ([M3_PLAN.md](../plans/M3_PLAN.md) section 5, step 12). When they pass, version 0.1 is published for Linux.

| Part | Where | What |
|---|---|---|
| A | An Ubuntu desktop in a virtual machine | Setup, and the rows that depend on a real desktop |
| B | WSL | The rest of the checklist, and rows 1 to 4 of [M1_GATE.md](M1_GATE.md) |
| C | WSL | The chapter, and one decision |
| D (after 0.1) | Windows Sandbox | Step 14: the real Windows app |
| E (after 0.1) | WSL | Steps 13 and 15: a letter and a poem |
| F (0.1.1) | Windows Sandbox | The Windows app as it is published |

Parts A to C can be done in any order. Part D waits until step 13 is merged, and checks in other languages until M5 (owner's decisions, 2026-12-24 and 2026-12-27).

Parts A to C passed for version 0.1 on 2026-12-27; the results are in [M3_PLAN.md](../plans/M3_PLAN.md) section 5.2. If a step of the setup fails, stop there and send the message.

## A. The Ubuntu desktop

So far Lexi has only run in WSL, which has no desktop of its own. This part uses the same download that others will get.

### A1. The virtual machine (once)

You need about 40 GB of free disk space and 4 GB of free memory. WSL keeps working next to it.

1. Open PowerShell **as administrator** and switch Hyper-V on. Restart if it asks. If it is on already, nothing changes:

   ```powershell
   Enable-WindowsOptionalFeature -Online -FeatureName Microsoft-Hyper-V -All
   ```

2. Download the **desktop** image of Ubuntu 24.04 LTS (`ubuntu-24.04…-desktop-amd64.iso`, about 6 GB) from https://releases.ubuntu.com/24.04/.
3. In PowerShell as administrator, make the machine. Change the first line if the image is somewhere else:

   ```powershell
   $iso = (Get-Item "$HOME\Downloads\ubuntu-24.04*-desktop-amd64.iso" | Select-Object -Last 1).FullName
   $vm = 'LexiUbuntu'
   New-Item -ItemType Directory -Force C:\LexiVM | Out-Null
   New-VM -Name $vm -Generation 2 -MemoryStartupBytes 4GB -NewVHDPath C:\LexiVM\ubuntu.vhdx -NewVHDSizeBytes 40GB -SwitchName 'Default Switch'
   Set-VMMemory $vm -DynamicMemoryEnabled $false
   Set-VMProcessor $vm -Count 4
   Set-VMVideo $vm -ResolutionType Single -HorizontalResolution 1920 -VerticalResolution 1080
   $dvd = Add-VMDvdDrive $vm -Path $iso -Passthru
   Set-VMFirmware $vm -SecureBootTemplate MicrosoftUEFICertificateAuthority -FirstBootDevice $dvd
   Start-VM $vm
   vmconnect.exe localhost $vm
   ```

4. In the window that opens, choose **Try or Install Ubuntu** and go through the installer with its suggestions. "Erase disk" means the disk of the virtual machine only. Restart when it asks, and press Enter if it says to remove the installation medium.

The clipboard is not shared with Windows. That is intended: the usual way to share it replaces the desktop session with a remote one, and then this would not test the real desktop.

### A2. Lexi (again for each new build)

1. Close Lexi and remove what an earlier build left in Downloads:

   ```sh
   cd ~/Downloads && rm -rf lexi-linux-*.zip lexi-*-linux-x86_64 lexi-*-linux-x86_64.tar.gz
   ```

2. In the virtual machine, open this page in Firefox and sign in to GitHub (its downloads need that until the version is published): https://github.com/brandalorian-dev/lexi/actions/workflows/downloads.yml
3. Open the latest run and download `lexi-linux-…` under Artifacts. The end of its name is the commit it was built from.
4. In a terminal (Ctrl+Alt+T):

   ```sh
   sudo apt update && sudo apt install -y unzip libwebkit2gtk-4.1-0 libreoffice-writer libreoffice-gtk3
   cd ~/Downloads && unzip lexi-linux-*.zip && tar xzf lexi-*-linux-x86_64.tar.gz && cd lexi-*-linux-x86_64/
   ./lexi-app
   ```

Report the name of the folder with your results: it has the version and the commit in it.

### A3. Rows

| # | Steps | Passes when |
|---|---|---|
| U1 | Close Lexi and start it again twice. Count the seconds until the start screen shows | At most about 3 seconds. **Much longer** (5, 10, 30) is a finding: note how long |
| U2 | New Project from the start screen, in Documents. Cancel the folder dialog once first. Close the project and open it again with Open Project | The dialogs start and end normally, and the project opens |
| U3 | Make a scene and type a page in it, also fast, with Enter, Backspace, the arrow keys and a key held down | Each key does exactly one thing, where the caret is, and the text keeps up with you |
| U4 | Copy text with bold and italics from LibreOffice Writer into Lexi and back. Paste text from Firefox | Text, bold and italics arrive both ways |
| U5 | Select some words, then click with the middle mouse button (or the wheel) somewhere else in the page | The selected words are pasted there, as is usual on Linux |
| U6 | Make six scenes and two folders. Drag scenes to another place, into a folder and out again, also two at once. Drag the edges of the panes | The line shows where they go, they end up there, and dragging feels right |
| U7 | F11, type a sentence, Escape. Then maximize the window and put it back | The page fills the whole screen without the bars of Ubuntu, and comes back as it was |
| U8 | Delete a scene in Lexi. Open the Trash in Files and restore it | It is in the Trash, and shows in the Explorer again, in its old place |
| U9 | With the project open in Lexi, rename a scene in Files and add a new `.md` file. Then open a scene in Lexi, change it in the Text Editor and save | The Explorer follows within a few seconds, and so does the open scene |
| U10 | In Ubuntu's Settings, Appearance, switch between light and dark, with Lexi's theme on **System** | Lexi follows |
| U11 | Type a sentence, and within a second run `pkill -9 lexi-app` in the terminal (prepare the command first). Start Lexi and open the project | Lexi offers the text that was not saved, or it is in the file already |
| U12 | Click **Lexi 0.1.0** in the status bar and open the licenses | The version and the texts show, and scroll |
| U13 | Open a scene longer than the window. Turn the mouse wheel over the page, the Explorer and the Information pane | What is under the mouse scrolls, if there is more of it than shows |

For information only: close Lexi, start it with `LEXI_GPU=1 ./lexi-app` and scroll and type in a long scene. Is it faster, slower or the same? The virtual machine has no real graphics card, so this does not decide anything.

### A4. Afterwards

`Stop-VM LexiUbuntu` in PowerShell as administrator turns the machine off. Keep it for the next versions.

## B. WSL

Update and build the app as in [M2_GATE.md](M2_GATE.md) part A1, but on the branch of this step until it is merged (`git switch m3-step12-release`). Start it with the block "Each time" there.

Do rows 1 to 4 of [M1_GATE.md](M1_GATE.md) section 3, because step 3 of M3 changed how the page and the engine are connected. Then:

| # | Steps | Passes when |
|---|---|---|
| P1 | Make a project. In Publications make a manuscript with two parts and a few scenes in each, by menu and by keys (F2, Ctrl+N) | You find your way without help. Note what you looked for in vain |
| P2 | Reorder and move scenes by dragging, with Alt+Up and Alt+Down, and with "Move to…". Undo one from the status bar | Everything goes where you wanted, and undo takes back the last change |
| P3 | Archive a scene and a whole part, then restore both | They come back to where they were |
| P4 | Open five scenes, change some, and go back and forth between the tabs. Ctrl+Z in each | Each has its own undo, caret and place on the page |
| P5 | Open a scene on each side of the split view. Write in one while reading the other | It is always clear which side the keys and the toolbar act on |
| P6 | Give the project a style (Information pane, **Whole project**), then one scene its own | All files follow the project, except that scene |
| P7 | Close Lexi in the middle of the work and start it again. Open the project from the list | The scenes are as you left them |
| P8 | Hide and show the panes, resize them, zoom, and use focus mode for a while | The text you were at stays in view |

The budgets are measured by the tests (M3_PLAN 5.3); there is nothing to measure by hand. Report anything that feels slow.

## C. The chapter

Write the chapter carried over from M2 in a real project, over several sessions: new scenes, revising, reordering, archiving, closing and reopening. Copy the project's folder somewhere else after each session. Report problems as they come up, with what you did just before.

One decision is due once it is written (M3_PLAN 5.4):

| Decision | Today | Note while writing |
|---|---|---|
| **Indent and line spacing per paragraph** | One setting for the whole file or project; only alignment is set per paragraph | Was there a passage, such as a letter or a poem, that needed its own? |

## D. Windows Sandbox

Step 14, after version 0.1 and step 13. It shows the real Windows app on your computer, without changing Smart App Control or any other security setting.

**Everything in the Sandbox is deleted when you close it,** Lexi's list of projects included. The parts below need nothing from each other, so each can have a day of its own. Copy the project's folder to your PC first if you want to go on with it another time.

1. Switch the Sandbox on, prepare the folder and start Lexi: [M2_GATE.md](M2_GATE.md) part C, sections C1 to C3. Done on 2026-12-28.
2. Do the rows W1 to W10 here. Keep the project in the Sandbox's **Documents**. They passed on 2026-12-28, except for one point in P2, which is mended since ([M3_PLAN.md](../plans/M3_PLAN.md) 5.2).
3. Do the checks of M1 and M2, and the budgets: [M2_GATE.md](M2_GATE.md) section C4.

| # | Steps | Passes when |
|---|---|---|
| W1 | New Project in Documents. Cancel the folder dialog once first. Close the project and open it again with Open Project, then from the list | The dialogs start and end normally, and the project opens |
| W2 | Rows P1 to P6 and P8 of part B | As there |
| W3 | Name one scene `What? A "storm": part 1`, another `CON`, and rename `Storm` to `storm` | Each file is made or renamed, or Lexi says why not. The names show as Lexi says they are |
| W4 | Delete a scene in Lexi. Open the Recycle Bin and restore it | It is in the bin, and shows in the Explorer again, in its old place |
| W5 | With the project open in Lexi, rename a scene in File Explorer and add a new `.md` file. Open a scene in Lexi, change it in Notepad and save | Lexi follows within a few seconds |
| W6 | Type a sentence, and within a second end Lexi in Task Manager. Start it and open the project | Lexi offers the text that was not saved, or it is in the file already |
| W7 | Turn the mouse wheel over the page, the Explorer and the Information pane | What is under the mouse scrolls |
| W8 | F11, type a sentence, Escape. Maximize the window and put it back. Press Windows+Left | The page fills the screen, and the window comes back as it was |
| W9 | Look at Lexi with your screen at 200% and at 100%, if the Sandbox follows it | Text is sharp, and the mouse clicks where it points |
| W10 | Give a letter its own indents and line spacing (step 13), save, close the file and open it again | It looks the same |

## E. A letter and a poem

For step 13, in WSL and before part D. Build the branch of that step as in part B.

| # | Steps | Passes when |
|---|---|---|
| L1 | In a scene, select the paragraphs of a letter. In the Information pane choose **Selected paragraphs** and set them in from both sides, with closer lines and space after the last one | You find it without help, and it looks like a letter |
| L2 | Write a poem: first-line indent 0, some lines centred, others set in. Go on with Enter, and break lines with Shift+Enter | New lines carry on as the one before |
| L3 | Select the letter and the text around it | Fields in which they differ say "Mixed". A new value goes to all of them, and one Ctrl+Z takes it back |
| L4 | Copy the letter into another scene, and into LibreOffice | In Lexi it looks the same. In LibreOffice, note what arrives |
| L5 | Close the scene and open it again. Then press **Use the file's style** with the letter selected | It is as you left it, and then like the rest of the scene |

For step 15, on its branch:

| # | Steps | Passes when |
|---|---|---|
| L6 | Give a letter a typewriter font and another size: **Selected paragraphs**, then Font and Size. Write on with Enter | Only the letter changes, and new lines carry on as the one before |
| L7 | Select the letter and the text around it, then choose a font for all | Font and Size say "Mixed" first. One Ctrl+Z takes the choice back |
| L8 | Copy the letter into LibreOffice | It arrives in its font and size, if LibreOffice has the font |

## F. The Windows download

For version 0.1.1. The rows of part D were done with a debug build; this is the app as others get it. Get `lexi-windows-…` from the [latest run](https://github.com/brandalorian-dev/lexi/actions/workflows/downloads.yml) of the branch and copy the zip file in it into the Sandbox's **Documents**.

| # | Steps | Passes when |
|---|---|---|
| V1 | Unpack the zip file (**Extract All…**) and read `README.txt` | It is clear what to do, and what Windows may say |
| V2 | Start `lexi-app.exe` | Lexi opens, without a black console window beside it. Note what Windows says before that, if anything |
| V3 | Make a project, write a few lines and make a second file. Close Lexi, start it again and open the project | All is as you left it |
| V4 | Click **Lexi 0.1.1** in the status bar and open the licenses | The version and the texts show, and scroll |

## Reporting

Reply in the chat, for example "U1 pass, U2 fail (…)". Claude writes the results into M3_PLAN section 5 and fixes or lists what failed. A fix needs only its own rows again.
