<script lang="ts">
  // The M1 input spike: the editor view on a page, with a debug panel
  // (M1_PLAN section 3.4).
  import { onMount, untrack } from "svelte";
  import { loadEngine } from "../engine";
  import { generateText, SAMPLE_MARKDOWN } from "./samples";
  import { startEventLog } from "./eventLog";
  import { formatReport, timeTyping } from "./timing";
  import { EditorView, type ViewStats } from "./view";

  let host: HTMLDivElement;
  let caret: HTMLDivElement;
  let view: EditorView | undefined = $state();
  let error = $state("");
  let openError = $state("");
  let stats: ViewStats = $state({
    blocks: 0,
    lastInputMs: null,
    openMs: null,
    canUndo: false,
    canRedo: false,
    revision: 0,
  });
  let showText = $state(false);
  let output = $state("");
  /** The revision the output was made from, so a reader can tell it is current. */
  let outputRevision = $state(-1);
  let outputTimer: ReturnType<typeof setTimeout> | undefined;
  let timing = $state("");
  let timingRunning = $state(false);
  let logging = $state(false);
  let eventLog: string[] = $state([]);

  onMount(() => {
    let created: EditorView | undefined;
    loadEngine()
      .then(() => {
        created = new EditorView(host, caret, (s) => (stats = s));
        created.load(SAMPLE_MARKDOWN);
        view = created;
      })
      .catch((e: unknown) => (error = String(e)));
    return () => {
      clearTimeout(outputTimer);
      created?.destroy();
    };
  });

  // Refreshes the text output a little after the last change, so a long
  // document does not slow typing down.
  $effect(() => {
    void stats.revision;
    if (!showText || !view) return;
    clearTimeout(outputTimer);
    const v = view;
    const revision = stats.revision;
    outputTimer = setTimeout(() => {
      output = v.markdown();
      outputRevision = revision;
    }, 250);
  });

  // The input event log (M1_GATE.md): on while the box is ticked.
  $effect(() => {
    if (!logging || !view) return;
    const v = view;
    // Untracked: the log adds lines, which must not restart this effect.
    return untrack(() =>
      startEventLog(v, (line) => {
        eventLog = [...eventLog.slice(-399), line];
      }),
    );
  });

  function open(text: string): void {
    try {
      view?.load(text);
      openError = "";
    } catch (e) {
      // The document that was open stays open.
      openError = String(e);
    }
  }

  async function openFile(event: Event): Promise<void> {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    try {
      open(await file.text());
    } catch (e) {
      openError = String(e);
    }
  }

  /** The timing harness (M1_PLAN section 3.6). */
  async function timeTypingNow(): Promise<void> {
    if (!view || timingRunning) return;
    timingRunning = true;
    timing = "Timing 500 keystrokes at the start, middle and end…";
    try {
      const report = await timeTyping(view);
      timing = formatReport(report);
      console.info("lexi timing", JSON.stringify(report));
    } catch (e) {
      timing = `Timing failed: ${String(e)}`;
    } finally {
      timingRunning = false;
    }
  }

  function ms(value: number | null): string {
    return value === null ? "–" : `${value.toFixed(1)} ms`;
  }
</script>

<div class="spike">
  <section class="debug" aria-label="Debug panel" data-revision={stats.revision}>
    <span class="label">Input spike</span>
    <button type="button" disabled={timingRunning} onclick={() => open("")}>Empty</button>
    <button type="button" disabled={timingRunning} onclick={() => open(SAMPLE_MARKDOWN)}>Sample</button>
    <button type="button" disabled={timingRunning} onclick={() => open(generateText(50_000))}>50,000 words</button>
    <button type="button" disabled={timingRunning} onclick={() => open(generateText(100_000))}>100,000 words</button>
    <!-- Opening is off while timing: the run reopens its own document at the end. -->
    <label class={["file", { disabled: timingRunning }]}>
      Open file…
      <input
        type="file"
        accept=".md,.txt,text/plain,text/markdown"
        disabled={timingRunning}
        onchange={openFile}
      />
    </label>
    <label><input type="checkbox" bind:checked={showText} /> Show Markdown</label>
    <label><input type="checkbox" bind:checked={logging} /> Log input events</label>
    <button type="button" onclick={timeTypingNow} disabled={!view || timingRunning}>Time typing</button>
    <span class="stat">Blocks {stats.blocks}</span>
    <span class="stat">Keystroke {ms(stats.lastInputMs)}</span>
    <span class="stat">Open {ms(stats.openMs)}</span>
    <span class="stat">Undo {stats.canUndo ? "yes" : "no"} · Redo {stats.canRedo ? "yes" : "no"}</span>
  </section>

  {#if timing}
    <pre class="timing" aria-label="Typing times">{timing}</pre>
  {/if}

  {#if error}
    <p class="error">The engine did not load: {error}</p>
  {/if}
  {#if openError}
    <p class="error">The text could not be opened: {openError}</p>
  {/if}

  <div class="frame">
    <div
      class="page editor"
      bind:this={host}
      contenteditable="true"
      spellcheck="false"
      role="textbox"
      aria-multiline="true"
      aria-label="Document"
      tabindex="0"
    ></div>
    <div class="caret" bind:this={caret} hidden aria-hidden="true"></div>
  </div>

  {#if logging || eventLog.length > 0}
    <div class="log-bar">
      <span class="label">Input event log: select the text and copy it</span>
      <button type="button" onclick={() => (eventLog = [])}>Clear</button>
    </div>
    <pre class="output" aria-label="Input event log">{eventLog.join("\n")}</pre>
  {/if}

  {#if showText}
    <pre class="output" aria-label="Document Markdown" data-revision={outputRevision}>{output}</pre>
  {/if}
</div>

<style>
  .spike {
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
  }

  .debug {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem 0.6rem;
    max-width: 8.5in;
    margin: 0 auto;
    padding: 0.4rem 0.6rem;
    font-size: 0.8rem;
    background: var(--chrome);
    border: 1px solid var(--border);
    border-radius: 6px;
  }

  .debug .label {
    font-weight: 600;
  }

  .debug button,
  .debug .file {
    font: inherit;
    padding: 0.1rem 0.5rem;
    border: 1px solid var(--border);
    border-radius: 4px;
    background: var(--paper);
    color: var(--text);
    cursor: pointer;
  }

  .debug button:disabled,
  .debug .file.disabled {
    opacity: 0.5;
    cursor: default;
  }

  .debug .file input {
    display: none;
  }

  .debug .stat {
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }

  .error {
    color: #b3261e;
    text-align: center;
  }

  .frame {
    position: relative;
    width: 100%;
  }

  .page {
    box-sizing: border-box;
    max-width: 8.5in;
    min-height: 60vh;
    margin: 0 auto;
    padding: 1in;
    background: var(--paper);
    color: var(--ink);
    box-shadow: 0 1px 4px var(--shadow);
    font-family: Georgia, Gelasio, serif;
    font-size: 12pt;
    line-height: 1.5;
    outline: none;
  }

  /* Lexi draws its own caret; the native one is hidden except while an input
     method composes, when the webview needs to show where it is writing. */
  .editor {
    caret-color: transparent;
  }

  .editor:global(.composing) {
    caret-color: auto;
  }

  .editor :global(.block) {
    white-space: pre-wrap;
    overflow-wrap: break-word;
    margin: 0 0 0.6em;
  }

  .editor :global(h1.block),
  .editor :global(h2.block),
  .editor :global(h3.block),
  .editor :global(h4.block),
  .editor :global(h5.block),
  .editor :global(h6.block) {
    font-weight: normal;
    margin: 0.4em 0 0.8em;
  }

  .editor :global(h1.block) {
    font-size: 18pt;
  }

  .editor :global(h2.block) {
    font-size: 15pt;
  }

  .editor :global(blockquote.block) {
    margin-left: 2em;
    margin-right: 2em;
  }

  .editor :global(.sceneBreak) {
    text-align: center;
    user-select: none;
  }

  .editor :global(.sceneBreak)::after {
    content: "*   *   *";
  }

  .editor :global(pre.raw) {
    font-family: ui-monospace, monospace;
    font-size: 0.85em;
    color: var(--muted);
    background: var(--chrome);
    padding: 0.3em 0.5em;
  }

  .editor :global(.caret-on) {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .editor :global(.b) {
    font-weight: bold;
  }

  .editor :global(.i) {
    font-style: italic;
  }

  .editor :global(.u) {
    text-decoration: underline;
  }

  .editor :global(.s) {
    text-decoration: line-through;
  }

  .editor :global(.u.s) {
    text-decoration: underline line-through;
  }

  .editor :global(.link) {
    color: var(--accent);
  }

  .caret {
    position: absolute;
    width: 2px;
    background: var(--ink);
    pointer-events: none;
  }

  /* After a pause the caret flashes slowly instead of blinking fast. */
  .caret:global(.idle) {
    animation: caret-flash 1.6s ease-in-out infinite;
  }

  @keyframes caret-flash {
    0%,
    45% {
      opacity: 1;
    }
    55%,
    95% {
      opacity: 0.15;
    }
    100% {
      opacity: 1;
    }
  }

  .timing {
    max-width: 8.5in;
    margin: 0 auto;
    font-size: 0.8rem;
    font-variant-numeric: tabular-nums;
    white-space: pre-wrap;
  }

  .log-bar {
    display: flex;
    gap: 0.6rem;
    align-items: center;
    max-width: 8.5in;
    margin: 0 auto;
    font-size: 0.8rem;
  }

  .output {
    max-width: 8.5in;
    max-height: 30vh;
    margin: 0 auto;
    overflow: auto;
    padding: 0.6rem;
    font-size: 0.8rem;
    white-space: pre-wrap;
    background: var(--chrome);
    border: 1px solid var(--border);
    box-sizing: border-box;
    width: 100%;
  }
</style>
