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
sudo apt-get install -y fcitx5 fcitx5-mozc fcitx5-hangul fcitx5-frontend-gtk3 fonts-noto-cjk fonts-noto-color-emoji
```

**Set up the input methods** (once): plain US keyboard, Japanese (Mozc), US International with dead keys, and Korean (Hangul, the standard two-set layout). If you set up Fcitx before Korean was added, run `sudo apt-get install -y fcitx5-hangul` and then this block again; it replaces the old profile:

Fcitx saves its settings when it exits, so the block stops it first; otherwise it could write its old settings over these.

```sh
pkill -x fcitx5; sleep 1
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

[Groups/0/Items/3]
Name=hangul
Layout=

[GroupOrder]
0=Default
EOF
cat > ~/.config/fcitx5/config <<'EOF'
[Behavior]
# One input method state for all windows, so switching from a terminal applies to Lexi
ShareInputState=All
EOF
```

**Each time**, paste this whole block into one WSL terminal. The variables must be set in the same terminal that starts the app:

```sh
export GTK_IM_MODULE=fcitx QT_IM_MODULE=fcitx XMODIFIERS=@im=fcitx
fcitx5 -d --replace --disable=wayland,waylandim
sleep 2
~/code/lexi/target/release/lexi-app
```

Until step 8 is merged, start `~/.cache/lexi-step8-target/release/lexi-app` instead, built by Claude with the row 5 fix (M1_PLAN 5.6).

`--disable=wayland,waylandim` is needed in WSL: WSLg does not let Fcitx act as a Wayland input method, and without it Fcitx quits silently right after starting. Lexi still reaches Fcitx through D-Bus. The `libEGL` and `MESA` warnings are harmless: they come from WSLg's graphics.

To change the input method, either click into Lexi's page and press **Ctrl+Space**, which switches between plain US and Japanese, or run one of these from a second WSL terminal:

| Input method | Command |
|---|---|
| Plain US | `fcitx5-remote -s keyboard-us` |
| Japanese | `fcitx5-remote -s mozc` |
| US International (dead keys) | `fcitx5-remote -s keyboard-us-intl` |
| Korean | `fcitx5-remote -s hangul` |

Switch only while Lexi is open, after starting it with the "Each time" block: the setup block stops Fcitx, and `fcitx5-remote` then starts a Fcitx of its own without `--disable=wayland,waylandim`, which does not work in WSL. After switching from the terminal, click back into Lexi's page. Run `fcitx5-remote` to check: `2` means an input method is on.

If Japanese or Korean typing shows plain letters:

1. Run `fcitx5-remote` in the second terminal. `2` means an input method is active, `1` means the plain keyboard, and an error means Fcitx is not running.
2. Close Lexi and start it with the X11 backend. `GDK_BACKEND=x11` must be on the same line as the app, or it has no effect:

   ```sh
   GDK_BACKEND=x11 ~/code/lexi/target/release/lexi-app
   ```

3. If it still fails, run `fcitx5-diagnose > ~/fcitx5-diagnose.txt` and send the file.

## 2. Windows setup

**Keyboards** (once), in Settings > Time & language > Language & region:
- Add the language **Japanese**, which brings the Microsoft IME.
- Add the language **Korean**, which brings the Microsoft Korean IME.
- Under English, add the keyboard **United States-International**.

Win+Space switches between them. The Japanese and Korean IMEs can start in Latin mode: press Alt+` (Japanese) or Right Alt (Korean, the 한/영 key) to switch to Japanese or Korean input. The language button in the taskbar shows あ or 가 when it is on.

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

The debug panel is hidden since M2 step 1: press **Ctrl+Shift+D** to show it, or start the app with `LEXI_DEBUG=1`.

Unless a row says otherwise, start from **Empty** in the debug panel above the page, then click into the page. Tick **Show Markdown** for row 9; it shows what saving would write.

| # | Steps | Passes when |
|---|---|---|
| 1 | Type `Hello world`. Backspace once, Delete at the start, then Enter at the start, in the middle and at the end of the paragraph. Backspace at the start of a paragraph joins it to the one before; Delete at the end joins the next one | Each key does exactly one thing, where the caret is |
| 2 | Open **Sample**. Use the arrow keys, Home, End, Ctrl+Left and Ctrl+Right, and Ctrl+Up and Ctrl+Down, including over lines that wrap | The caret is always visible and where you expect; there is never a second caret |
| 3 | Open **Sample**. Drag to select, double-click a word, triple-click a paragraph, Shift+click, and Shift with the arrow keys. Then type over a selection | The selection matches what was done; typing replaces it |
| 4 | Copy, cut and paste inside Lexi, and to and from another program: Notepad on Windows, which WSL shares the clipboard with. Include text of several paragraphs | The text arrives as it was, with its paragraphs |
| 5 | Switch to Japanese. Type `nihongo`, then Space, then Enter. Do it at the end of a paragraph and in the middle of one. Then Backspace | While composing, にほんご is shown in place, underlined. Space offers 日本語 and Enter commits it once (the Markdown shows it once). Backspace deletes one character at a time |
| 5b | Switch to Korean. Type `gksrmf`, then Space, then `dkssudgktpdy` (the keys for 한글 and 안녕하세요 in the two-set layout). Do it at the end of a paragraph and in the middle of one. Then press Backspace while a syllable is still being composed, and again after it is finished. Then Left and Right over the text | Each syllable is built up as you type and finished when the next one starts: 한글 안녕하세요 appears once, with no letters doubled, lost or out of order. Backspace while composing removes the last letter of the syllable; after it, the whole syllable. The caret steps one syllable per arrow press |
| 6 | Switch to US International. Type `'` then `e`, `"` then `a`, and `'` then Space. Then select a word and type `'` then `e` | é, ä and `'` appear. With the word selected, é replaces it |
| 7 | Insert 😀, a family (👨‍👩‍👧) and a flag (🇯🇵). Windows: Win+. opens the emoji picker. It has no flags, so copy 🇯🇵 from this page and paste it. WSL: Ctrl+Alt+Shift+U opens Fcitx's Unicode search for 😀; copy the family and the flag from this page and paste them | Left and Right step over each emoji in one press; Backspace deletes each whole |
| 8 | After each of rows 1–7: Ctrl+Z several times, then Ctrl+Y (or Ctrl+Shift+Z) | Undo restores the text and the selection as they were; redo returns the result |
| 9 | With Show Markdown ticked, after all of the above | The Markdown matches what is on screen |

**If a row fails:** tick **Log input events** in the debug panel, click **Clear**, repeat the row, then select the log under the page, copy it and send it with the result. It shows what the webview and the input method sent, and where Lexi's engine put the caret after each event.

Known, not failures:
- Typing over a selection undoes in two steps: the typed text, then the replacement. That is the engine's grouping from step 3.
- Empty paragraphs are not written to the Markdown.
- Double-clicking a word selects the space after it on Windows but not on Linux: each system keeps its own convention (row 3, owner's choice).
- In WSL, the Japanese being composed shows in Fcitx's own small box near the caret, not in the page (row 5, accepted).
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
