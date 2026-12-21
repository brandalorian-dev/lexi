# M1 gate: how to run it

How to run the gate in [M1_PLAN.md](M1_PLAN.md) section 5 on both systems. Do the setup once per system, then go through the checklist and the budgets. Report each row as pass or fail, with a note for any failure. Claude records the results in M1_PLAN and drafts ADR-0011.

The WSL setup commands in section 1 have not been run yet: they need `sudo`, which Claude does not have. If one fails, send the error.

## 1. Linux (WSL) setup

**Build the app with the release engine** (about 2 minutes):

```sh
cd ~/code/lexi && git pull && cd app
pnpm install --frozen-lockfile
pnpm tauri build --no-bundle
```

The app is `~/code/lexi/target/release/lexi-app`.

**Install the input method and fonts** (once). Without the fonts, Japanese and emoji show as boxes:

```sh
sudo apt-get update
sudo apt-get install -y fcitx5 fcitx5-mozc fcitx5-frontend-gtk3 fonts-noto-cjk fonts-noto-color-emoji
```

**Set up the input methods** (once): plain US keyboard, Japanese (Mozc), and US International with dead keys:

```sh
mkdir -p ~/.config/fcitx5
cat > ~/.config/fcitx5/profile <<'EOF'
[Groups/0]
Name=Default
Default Layout=us
DefaultIM=mozc

[Groups/0/Items/0]
Name=keyboard-us
Layout=

[Groups/0/Items/1]
Name=mozc
Layout=

[Groups/0/Items/2]
Name=keyboard-us-intl
Layout=

[GroupOrder]
0=Default
EOF
```

**Each time**, in a WSL terminal:

```sh
export GTK_IM_MODULE=fcitx QT_IM_MODULE=fcitx XMODIFIERS=@im=fcitx
fcitx5 -d --replace
~/code/lexi/target/release/lexi-app
```

To change the input method, run one of these from a second WSL terminal:

| Input method | Command |
|---|---|
| Plain US | `fcitx5-remote -s keyboard-us` |
| Japanese | `fcitx5-remote -s mozc` |
| US International (dead keys) | `fcitx5-remote -s keyboard-us-intl` |

If Japanese typing shows plain letters, the composed text appears outside the window, or nothing happens, close the app and start it again with `GDK_BACKEND=x11` in front of the last command.

## 2. Windows setup

**Keyboards** (once), in Settings > Time & language > Language & region:
- Add the language **Japanese**, which brings the Microsoft IME.
- Under English, add the keyboard **United States-International**.

Win+Space switches between them.

**The app.** Try A first. Use B if Smart App Control blocks A, and always use B for the budgets.

- **A. The app built by CI** (real WebView2, debug engine):
  1. Open the CI runs for `main`: https://github.com/brandalorian-dev/lexi/actions/workflows/ci.yml?query=branch%3Amain
  2. Open the latest run and download `lexi-app-windows-debug` under Artifacts.
  3. Unzip it and run `lexi-app.exe`.
- **B. Microsoft Edge** (the same engine as WebView2, release engine). In a WSL terminal:

  ```sh
  cd ~/code/lexi/app && pnpm build && pnpm exec vite preview --port 1420 --strictPort
  ```

  Then open http://localhost:1420 in Edge. Stop the server with Ctrl+C when done.

## 3. Checklist

Unless a row says otherwise, start from **Empty** in the debug panel above the page, then click into the page. Tick **Show Markdown** for row 9; it shows what saving would write.

| # | Steps | Passes when |
|---|---|---|
| 1 | Type `Hello world`. Backspace once, Delete at the start, then Enter at the start, in the middle and at the end of the paragraph. Backspace at the start of a paragraph joins it to the one before; Delete at the end joins the next one | Each key does exactly one thing, where the caret is |
| 2 | Open **Sample**. Use the arrow keys, Home, End, Ctrl+Left and Ctrl+Right, and Ctrl+Up and Ctrl+Down, including over lines that wrap | The caret is always visible and where you expect; there is never a second caret |
| 3 | Open **Sample**. Drag to select, double-click a word, triple-click a paragraph, Shift+click, and Shift with the arrow keys. Then type over a selection | The selection matches what was done; typing replaces it |
| 4 | Copy, cut and paste inside Lexi, and to and from another program: Notepad on Windows, which WSL shares the clipboard with. Include text of several paragraphs | The text arrives as it was, with its paragraphs |
| 5 | Switch to Japanese. Type `nihongo`, then Space, then Enter. Do it at the end of a paragraph and in the middle of one. Then Backspace | While composing, にほんご is shown in place, underlined. Space offers 日本語 and Enter commits it once (the Markdown shows it once). Backspace deletes one character at a time |
| 5b | Optional: Korean (Windows: add Korean; WSL: `sudo apt-get install fcitx5-hangul`, then add `hangul` to the profile). Type `gksrmf` | 한글 appears once, with no doubled or lost letters |
| 6 | Switch to US International. Type `'` then `e`, `"` then `a`, and `'` then Space. Then select a word and type `'` then `e` | é, ä and `'` appear. With the word selected, é replaces it |
| 7 | Insert 😀, a family (👨‍👩‍👧) and a flag (🇯🇵). Windows: Win+. opens the emoji picker. It has no flags, so copy 🇯🇵 from this page and paste it. WSL: Ctrl+Alt+Shift+U opens Fcitx's Unicode search for 😀; copy the family and the flag from this page and paste them | Left and Right step over each emoji in one press; Backspace deletes each whole |
| 8 | After each of rows 1–7: Ctrl+Z several times, then Ctrl+Y (or Ctrl+Shift+Z) | Undo restores the text and the selection as they were; redo returns the result |
| 9 | With Show Markdown ticked, after all of the above | The Markdown matches what is on screen |

Known, not failures:
- Typing over a selection undoes in two steps: the typed text, then the replacement. That is the engine's grouping from step 3.
- Empty paragraphs are not written to the Markdown.
- Lists and other blocks Lexi cannot edit yet are shown as grey raw blocks.

## 4. Budgets

Measure on each system with the release engine: Linux with the app built in section 1, Windows in Edge (section 2, B).

- **Keystroke:** open **50,000 words**, click **Time typing** and wait about a minute. Report two lines from the result:
  - `without the frame wait`: the work alone. Its 95th percentile is the budget (16 ms, M1_PLAN 5.2).
  - `all`: the same keystrokes including the wait for the next frame, for information.
- **Open:** click **100,000 words** and report the **Open** figure in the debug panel.

In WSLg the frame wait is long, about 45 ms, because WSLg draws frames slowly. Claude's WSLg run with the release engine gave `all` 58 ms and `without the frame wait` 2 ms at the 95th percentile, and Open 64 ms for 100,000 words.

## 5. Results

Reply in the chat, for example "Linux: 1 pass, 2 fail (…), …", with the budget lines for each system. Claude writes them into M1_PLAN section 5.
