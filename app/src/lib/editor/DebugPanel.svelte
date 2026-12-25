<script lang="ts">
  // The debug panel: sample documents, the Markdown output, the input event log and
  // the timing harness. The input tests and docs/plans/M1_GATE.md use it. It is
  // hidden until Ctrl+Shift+D, or shown from the start with LEXI_DEBUG=1.
  import { onDestroy, untrack } from "svelte";
  import type { FileState } from "../files";
  import type { Tabs } from "../tabs";
  import { startEventLog } from "./eventLog";
  import { generateText, SAMPLE_MARKDOWN } from "./samples";
  import { formatReport, timeFind, timeTyping } from "./timing";
  import type { OpenDocument } from "./document";
  import type { EditorView, ViewStats } from "./view";

  interface Props {
    view: EditorView | undefined;
    stats: ViewStats;
    file: Tabs<OpenDocument> | undefined;
    fileState: FileState;
    /** The panel keeps its state while hidden, so a running measurement stays safe. */
    shown: boolean;
  }

  let { view, stats, file, fileState, shown }: Props = $props();

  let showText = $state(false);
  let output = $state("");
  /** The revision the output was made from, so a reader can tell it is current. */
  let outputRevision = $state(-1);
  let outputTimer: ReturnType<typeof setTimeout> | undefined;
  let timing = $state("");
  let timingRunning = $state(false);
  let logging = $state(false);
  let showPasted = $state(false);
  /** What was pasted last, to be kept as a sample for the tests of html.ts. */
  const pasted = $derived.by(() => {
    void stats.revision;
    return showPasted ? view?.lastPasted : undefined;
  });
  let eventLog: string[] = $state([]);

  onDestroy(() => clearTimeout(outputTimer));

  // Refreshes the text output a little after the last change, so a long
  // document does not slow typing down. Renaming the file can change the title in its
  // header, which is no change of the document, so also after changes of the file.
  $effect(() => {
    void stats.revision;
    void fileState;
    if (!shown || !showText || !view) return;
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
    if (!shown || !logging || !view) return;
    const v = view;
    // Untracked: the log adds lines, which must not restart this effect.
    return untrack(() =>
      startEventLog(v, (line) => {
        eventLog = [...eventLog.slice(-399), line];
      }),
    );
  });

  /** Opens the text as an untitled document, so that it never lands in the open file. */
  function open(text: string): void {
    void file?.openText(text);
  }

  /** The timing harness (M1_PLAN section 3.6). */
  async function timeTypingNow(): Promise<void> {
    if (!view || !file || timingRunning) return;
    const v = view;
    timingRunning = true;
    timing = "Timing 500 keystrokes at the start, middle and end…";
    try {
      // Autosave must not write the harness's typing into the open file.
      await file.undisturbed(async () => {
        const report = await timeTyping(v);
        timing = formatReport(report);
        console.info("lexi timing", JSON.stringify(report));
      });
    } catch (e) {
      timing = `Timing failed: ${String(e)}`;
    } finally {
      timingRunning = false;
    }
  }

  /** Times find and replace all. */
  async function timeFindNow(): Promise<void> {
    if (!view || !file || timingRunning) return;
    const v = view;
    timingRunning = true;
    try {
      await file.undisturbed(async () => {
        timing = timeFind(v);
      });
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

{#if shown}
  <section class="debug" aria-label="Debug panel" data-revision={stats.revision}>
    <span class="label">Debug</span>
    <button type="button" disabled={!file || timingRunning} onclick={() => open("")}>Empty</button>
    <button type="button" disabled={!file || timingRunning} onclick={() => open(SAMPLE_MARKDOWN)}>Sample</button>
    <button type="button" disabled={!file || timingRunning} onclick={() => open(generateText(50_000))}>50,000 words</button>
    <button type="button" disabled={!file || timingRunning} onclick={() => open(generateText(100_000))}>100,000 words</button>
    <label><input type="checkbox" bind:checked={showText} /> Show Markdown</label>
    <label><input type="checkbox" bind:checked={logging} /> Log input events</label>
    <label><input type="checkbox" bind:checked={showPasted} /> Show last paste</label>
    <button type="button" onclick={timeTypingNow} disabled={!view || timingRunning}>Time typing</button>
    <button type="button" onclick={timeFindNow} disabled={!view || timingRunning}>Time find</button>
    <span class="stat">Blocks {stats.blocks}</span>
    <span class="stat">Keystroke {ms(stats.lastInputMs)}</span>
    <span class="stat">Open {ms(stats.openMs)}</span>
    <span class="stat">File read {ms(fileState.openMs)} · saved {ms(fileState.saveMs)}</span>
    <span class="stat">Undo {stats.selection?.canUndo ? "yes" : "no"} · Redo {stats.selection?.canRedo ? "yes" : "no"}</span>
  </section>

  {#if timing}
    <pre class="timing" aria-label="Typing times">{timing}</pre>
  {/if}

  <!-- Shown under the page (see .output). -->
  {#if logging || eventLog.length > 0}
    <div class="log-bar">
      <span class="label">Input event log: select the text and copy it</span>
      <button type="button" onclick={() => (eventLog = [])}>Clear</button>
    </div>
    <pre class="output" aria-label="Input event log">{eventLog.join("\n")}</pre>
  {/if}

  {#if showPasted}
    <pre class="output" aria-label="Last pasted HTML">{pasted?.html || "No HTML"}</pre>
    <pre class="output" aria-label="Last pasted text">{pasted?.text || "No text"}</pre>
  {/if}

  {#if showText}
    <pre class="output" aria-label="Document Markdown" data-revision={outputRevision}>{output}</pre>
  {/if}
{/if}

<style>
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

  .debug button {
    font: inherit;
    padding: 0.1rem 0.5rem;
    border: 1px solid var(--border);
    border-radius: 4px;
    background: var(--paper);
    color: var(--text);
    cursor: pointer;
  }

  .debug button:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .debug .stat {
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }

  .timing {
    max-width: 8.5in;
    margin: 0 auto;
    font-size: 0.8rem;
    font-variant-numeric: tabular-nums;
    white-space: pre-wrap;
  }

  .log-bar {
    order: 1;
    display: flex;
    gap: 0.6rem;
    align-items: center;
    max-width: 8.5in;
    margin: 0 auto;
    font-size: 0.8rem;
  }

  .output {
    order: 1;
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
