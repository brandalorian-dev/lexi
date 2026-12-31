<script lang="ts">
  // The field for an abstract, on a card or beside the cards. What is written counts as a whole
  // when the user leaves it, or with Ctrl+Enter; Escape gives it up. That is one step to undo.
  import { onDestroy, onMount } from "svelte";
  import { isInputMethodKey } from "./details";
  import { fitField } from "./fitField";

  interface Props {
    id?: string;
    label: string;
    text: string;
    rows?: number;
    /** It takes the focus when it appears. */
    focuses?: boolean;
    /** Takes the text over. Returns whether that was possible. */
    ontake: (text: string) => Promise<boolean>;
    /** What could not be taken over is given up. */
    ongiveup: () => void;
    /** The user is done. `away`: they went on with something else, which keeps the focus. */
    onend?: (away: boolean) => void;
  }

  let { id, label, text, rows = 3, focuses = false, ontake, ongiveup, onend }: Props = $props();

  let field: HTMLTextAreaElement;
  /** What was taken last, before `text` says so. */
  let taken: string | null = null;
  /** Whether that worked. */
  let taking: Promise<boolean> = Promise.resolve(true);
  let isGone = false;
  let hasFailed = false;
  let composing = $state(false);

  const fit = (): void => fitField(field);

  function giveUp(): void {
    if (hasFailed) ongiveup();
    hasFailed = false;
  }

  /** Returns whether what the field says is where it belongs. */
  function take(value = field.value): Promise<boolean> {
    const next = value.trimEnd();
    if (next === taken) return taking;
    if (taken === null && next === text) {
      giveUp();
      return Promise.resolve(true);
    }
    const before = taken;
    taken = next;
    taking = ontake(value).then((isDone) => {
      hasFailed = !isDone;
      if (!isDone && taken === next) taken = before;
      // It must not be taken again when the field goes: it may have been undone by then.
      if (isDone && !isGone && field.value.trimEnd() === next) isWritten = false;
      return isDone;
    });
    return taking;
  }

  /** Ends only if nothing is lost by that: otherwise the field stays with its text. */
  async function finish(): Promise<void> {
    // Another window may have the focus, and then this field gets it back.
    if ((await take()) && !isGone) onend?.(document.activeElement !== field);
  }

  function onKey(e: KeyboardEvent): void {
    if (isInputMethodKey(e)) return;
    if (e.key === "Escape") {
      field.value = taken ?? text;
      giveUp();
      isWritten = false;
      fit();
    } else if (e.key !== "Enter" || !e.ctrlKey) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Enter") void finish();
    else onend?.(false);
  }

  async function onBlur(): Promise<void> {
    const isDone = await take();
    // Back in it meanwhile, or only another window has the focus: this field goes on.
    if (isDone && !isGone && document.activeElement !== field) onend?.(true);
  }

  // What another program or an undo has changed.
  let shown: string | undefined;
  $effect(() => {
    if (text === shown) return;
    const isUntouched = shown === undefined || field.value.trimEnd() === shown || document.activeElement !== field;
    shown = text;
    taken = null;
    if (!isUntouched) return;
    isWritten = false;
    if (field.value.trimEnd() === text) return;
    field.value = text;
    fit();
  });

  onMount(() => {
    if (focuses) {
      field.focus();
      field.setSelectionRange(field.value.length, field.value.length);
      field.scrollIntoView({ block: "nearest" });
    }
    // The pane can get another width, or have had none.
    let width = 0;
    const observer = new ResizeObserver(() => {
      if (field.offsetWidth === width) return;
      width = field.offsetWidth;
      fit();
    });
    observer.observe(field);
    return () => observer.disconnect();
  });
  // Not every webview says that a field loses the focus when it goes.
  let value = "";
  const remember = (): void => {
    value = field.value;
    isWritten = true;
  };
  let isWritten = false;
  onDestroy(() => {
    isGone = true;
    if (isWritten) void take(value);
  });
</script>

<div data-types-on data-composing={composing ? "" : undefined}>
  <textarea
    {id}
    {rows}
    aria-label={label}
    bind:this={field}
    oninput={() => {
      remember();
      fit();
    }}
    onkeydown={(e) => {
      onKey(e);
      if (isWritten && field) remember();
    }}
    onchange={() => take()}
    onblur={onBlur}
    oncompositionstart={() => (composing = true)}
    oncompositionend={() => (composing = false)}
  ></textarea>
</div>

<style>
  textarea {
    display: block;
    box-sizing: border-box;
    width: 100%;
    padding: 0.25rem 0.4rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--paper);
    color: var(--text);
    font: inherit;
    font-size: 0.85rem;
    line-height: 1.4;
    resize: none;
    overflow: hidden;
  }
</style>
