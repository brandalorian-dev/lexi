<script lang="ts">
  // Find and replace in the open file (M2_PLAN section 3.9): a bar between the toolbar and
  // the page, so that it covers no text. It stays open while the user writes.
  import { tick, untrack } from "svelte";
  import { FIND_NEXT, FIND_PREVIOUS } from "./commands";
  import type { FindState, Direction } from "./editor/find";
  import type { EditorView } from "./editor/view";

  interface Props {
    view: EditorView | undefined;
    found: FindState | null;
    /** Increases with every change to the document. */
    revision: number;
  }

  let { view, found, revision }: Props = $props();

  let shown = $state(false);
  let replacing = $state(false);
  let text = $state("");
  let replacement = $state("");
  let matchCase = $state(false);
  let wholeWords = $state(false);
  /** What replacing all has done, until something else changes. */
  let done: { text: string; revision: number } | null = $state.raw(null);
  let bar: HTMLElement | undefined = $state();
  let field: HTMLInputElement | undefined = $state();

  const query = $derived({ text, matchCase, wholeWords });
  const message = $derived.by(() => {
    if (done && done.revision === revision) return done.text;
    if (!found) return "";
    const count = found.count.toLocaleString("en");
    if (found.current !== null) return `${found.current.toLocaleString("en")} of ${count}`;
    return found.count === 0 ? "No matches" : found.count === 1 ? "1 match" : `${count} matches`;
  });

  // The user goes on in the other half of the window: the bar looks there from now on.
  $effect(() => {
    const v = view;
    untrack(() => {
      done = null;
      if (shown) v?.find(query, false);
    });
    return () => {
      if (untrack(() => shown)) v?.find(null);
    };
  });

  /** Opens the bar with the selected text, or what was looked for last, to type over. */
  export async function open(replace: boolean): Promise<void> {
    if (!view) return;
    if (view.composing) await view.finishComposition();
    const selected = view.findable;
    if (selected && !bar?.contains(document.activeElement)) text = selected;
    replacing = replace || (shown && replacing);
    show();
    await tick();
    field?.focus();
    field?.select();
  }

  export function isShown(): boolean {
    return shown;
  }

  export async function next(direction: Direction): Promise<void> {
    if (text === "") return open(false);
    await act((v) => {
      if (!shown) show();
      v.findNext(direction);
    });
  }

  /** Runs a command on the page, which first ends what an input method writes there. */
  async function act(command: (view: EditorView) => void): Promise<void> {
    if (!view) return;
    done = null;
    // Ending it takes the focus from the page.
    const { composing } = view;
    if (composing) await view.finishComposition();
    command(view);
    if (composing) view.focus();
  }

  function show(): void {
    shown = true;
    done = null;
    view?.find(query, false);
  }

  function close(): void {
    shown = false;
    view?.find(null);
    view?.focus();
  }

  /** Something else to look for: goes to the first match from here on. */
  function search(): Promise<void> {
    return act((v) => v.find(query));
  }

  function replaceOne(): Promise<void> {
    return act((v) => v.replace(replacement));
  }

  function replaceAll(): Promise<void> {
    return act((v) => {
      const count = v.replaceAll(query, replacement);
      done = { text: `Replaced ${count.toLocaleString("en")}`, revision: v.revision };
      // So that Ctrl+Z undoes this, not the typing in the field.
      v.focus();
    });
  }

  function onFieldKey(e: KeyboardEvent, enter: (back: boolean) => void): void {
    // Enter that ends an input method's text is not for the bar.
    if (e.key !== "Enter" || e.isComposing || e.keyCode === 229 || e.ctrlKey || e.altKey || e.metaKey) return;
    e.preventDefault();
    enter(e.shiftKey);
  }

  /** Escape closes the bar from the page too. Elsewhere it is for what has the focus. */
  function onWindowKey(e: KeyboardEvent): void {
    if (!shown || e.key !== "Escape" || e.defaultPrevented) return;
    if (e.isComposing || e.keyCode === 229 || view?.composing) return;
    if (!(e.target instanceof Node) || !(bar?.contains(e.target) || view?.element.contains(e.target))) return;
    e.preventDefault();
    close();
  }

  /** A press on a button must not take the focus from the field or the page. */
  function onMouseDown(e: MouseEvent): void {
    if (!(e.target instanceof HTMLInputElement)) e.preventDefault();
  }
</script>

<svelte:window onkeydown={onWindowKey} />

{#if shown}
  <!-- Only keeps the focus where it is; every control inside works by itself. -->
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div class="bar" role="search" aria-label="Find" data-keeps-focus bind:this={bar} onmousedown={onMouseDown}>
    <div class="row">
      <input
        type="text"
        aria-label="Find"
        placeholder="Find"
        autocomplete="off"
        spellcheck="false"
        bind:this={field}
        bind:value={text}
        oninput={search}
        onkeydown={(e) => onFieldKey(e, (back) => void next(back ? "previous" : "next"))}
      />
      <button
        type="button"
        aria-label={FIND_PREVIOUS.label}
        title={`${FIND_PREVIOUS.label} (${FIND_PREVIOUS.keys[0]})`}
        disabled={!found?.count}
        onclick={() => next("previous")}>↑</button
      >
      <button
        type="button"
        aria-label={FIND_NEXT.label}
        title={`${FIND_NEXT.label} (${FIND_NEXT.keys[0]})`}
        disabled={!found?.count}
        onclick={() => next("next")}>↓</button
      >
      <button
        type="button"
        aria-pressed={matchCase}
        onclick={() => {
          matchCase = !matchCase;
          search();
        }}>Match case</button
      >
      <button
        type="button"
        aria-pressed={wholeWords}
        onclick={() => {
          wholeWords = !wholeWords;
          search();
        }}>Whole words</button
      >
      <span class="message" role="status">{message}</span>
      <button type="button" aria-expanded={replacing} onclick={() => (replacing = !replacing)}>Replace…</button>
      <button type="button" aria-label="Close" title="Close (Escape)" onclick={close}>✕</button>
    </div>
    {#if replacing}
      <div class="row">
        <input
          type="text"
          aria-label="Replace with"
          placeholder="Replace with"
          autocomplete="off"
          spellcheck="false"
          bind:value={replacement}
          onkeydown={(e) => onFieldKey(e, () => void replaceOne())}
        />
        <button type="button" disabled={!found?.count} onclick={replaceOne}>Replace</button>
        <button type="button" disabled={!found?.count} onclick={replaceAll}>Replace all</button>
      </div>
    {/if}
  </div>
{/if}

<style>
  .bar {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    padding: 0.3rem 0.75rem;
    background: var(--chrome);
    border-bottom: 1px solid var(--border);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.3rem;
    width: 100%;
    max-width: 8.5in;
    margin: 0 auto;
  }

  input,
  button {
    font: inherit;
    font-size: 0.85rem;
    box-sizing: border-box;
    padding: 0.2rem 0.5rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--paper);
    color: var(--text);
  }

  input {
    flex: 0 1 16rem;
    min-width: 8rem;
  }

  button {
    cursor: pointer;
  }

  button[aria-pressed="true"] {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--accent-text);
  }

  button:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .message {
    flex: 1;
    min-width: 6.5rem;
    font-size: 0.85rem;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
</style>
