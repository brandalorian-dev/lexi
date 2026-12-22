# ADR-0011: Text input through an editable host, with the engine as the source of truth

Status: Accepted, 2026-12-21 (drafted by Claude from the M1 gate results, accepted by the owner)

## Context

ADR-0004 makes the webview draw the document while `lexi-core`, in WebAssembly, owns it. PROJECT_PLAN 4.3 proposed how text input reaches the engine, and M1 tested that proposal with a gate (M1_PLAN section 5) on both supported systems: WebView2 on Windows and WebKitGTK on Linux. The alternative, if the gate failed, was a hidden input element receiving all typing and composition, with Lexi drawing the selection as well as the caret (M1_PLAN 5.4).

The gate was run by the owner on 2026-12-21, with the results in M1_PLAN 5.5:

- **Linux** (WSL, WSLg, the release app): every row passes. Japanese (Mozc) and Korean (Hangul) through Fcitx, US International dead keys, emoji, the clipboard and undo all work. While composing, the text shows in Fcitx's own box near the caret rather than in the page, because under WSLg Fcitx keeps it and sends WebKit only the result; the owner accepted this.
- **Windows** (the CI-built app, the real WebView2): every row passes, including Japanese and Korean with the Microsoft IMEs. Double-clicking a word also selects the space after it, as in Word; the owner chose to keep each system's convention.
- **Budgets** (release engine; Windows in Edge): the work of a keystroke at the 95th percentile is 2.0 ms on Linux and 1.4 ms on Windows, against 16 ms; 100,000 words open in 52 ms and 42 ms, against 1 second. The keystroke budget counts the work without the wait for the next frame (owner's decision, M1_PLAN 5.2).
- **Automated:** 14 input tests with real key presses through `tauri-driver` pass in CI on both systems (M1_PLAN 3.6).

The gate found one bug, fixed in step 8 (M1_PLAN 5.6): WebKitGTK with Fcitx sends no `compositionstart`, so the view now starts tracking a composition at the first composition event.

## Decision

Keep the approach the gate tested (M1_PLAN 3.4) as the editor's input design for M2 and later:

- One editable host element holds the blocks as ordinary page elements. The webview does line breaking, caret movement with the keys, mouse selection, input methods and screen-reader support.
- Every `beforeinput` that can be cancelled is cancelled and turned into an engine command, using its target ranges. The view redraws the changed blocks and sets the selection from the engine. The engine is the only source of truth.
- Composition is left to the webview inside one block and applied to the engine as one change when it ends, by comparing the block's text with the engine's. Tracking starts at `compositionstart` or at the first composition input, whichever comes first.
- Lexi draws its own caret; the native caret shows only while composing.
- Undo, redo and the clipboard go through the engine.
- Selection behaviour that differs between the systems, such as double-click selecting a trailing space on Windows, follows each system's convention unless the owner decides otherwise.
- The hidden-input alternative (M1_PLAN 5.4) is not built.

## Consequences

- M2 builds the full editor on the view in `app/src/lib/editor/`.
- Input method behaviour depends on the webview and on the input method framework, which can differ from what was tested: the order of composition events, and whether the composing text reaches the page. The view must not rely on any one order of composition events; the input tests replay the sequences seen so far, and the debug panel's input event log is kept for diagnosing new ones.
- On Linux the composing text is shown in the page only where the input method framework sends it (it does not under WSLg). A Linux desktop other than WSLg has not been tried; PROJECT_PLAN's release testing should include one.
- The Windows input tests in CI run on `windows-2022`, whose WebView2 is version 131. WebView2 150 and later refuse the driver's connection in an elevated app (M1_PLAN 3.6). When that runner's WebView2 moves past 149, the tests need another route: the self-test mode in M1_PLAN 3.6, or a fixed-version WebView2 runtime in CI.
- The checks by hand used WSLg for Linux. Its slow frames make the time including the frame wait long (about 40–48 ms); the budget measures the work, which is not affected.
