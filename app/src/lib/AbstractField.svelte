<script lang="ts">
  // The field for an abstract, on a card or beside the cards. What is written counts as a whole
  // when the user leaves it, or with Ctrl+Enter; Escape gives it up. That is one step to undo.
  import { onDestroy, onMount } from "svelte";
  import { isInputMethodKey } from "./details";

  interface Props {
    id?: string;
    label: string;
    text: string;
    rows?: number;
    /** It takes the focus when it appears. */
    focuses?: boolean;
    /** Takes the text over. Returns whether that was possible. */
    ontake: (text: string) => Promise<boolean>;
    /** The user is done. `away`: they went on with something else, which keeps the focus. */
    onend?: (away: boolean) => void;
  }

  let { id, label, text, rows = 3, focuses = false, ontake, onend }: Props = $props();

  let field: HTMLTextAreaElement;
  /** What was taken last, before `text` says so. */
  let taken: string | null = null;
  let composing = $state(false);

  function fit(): void {
    field.style.height = "auto";
    // With its border, which `scrollHeight` leaves out.
    field.style.height = `${field.scrollHeight + field.offsetHeight - field.clientHeight}px`;
  }

  async function take(value = field.value): Promise<void> {
    if (value.trimEnd() === (taken ?? text)) return;
    const before = taken;
    taken = value.trimEnd();
    if (!(await ontake(value)) && taken === value.trimEnd()) taken = before;
  }

  function onKey(e: KeyboardEvent): void {
    if (isInputMethodKey(e)) return;
    if (e.key === "Escape") {
      field.value = text;
      fit();
    } else if (e.key !== "Enter" || !e.ctrlKey) return;
    e.preventDefault();
    e.stopPropagation();
    void take();
    onend?.(false);
  }

  function onBlur(): void {
    void take();
    // Another window has the focus now, and this field gets it back.
    if (document.activeElement !== field) onend?.(true);
  }

  // What another program or an undo has changed.
  let shown: string | undefined;
  $effect(() => {
    if (text === shown) return;
    const isUntouched = shown === undefined || field.value.trimEnd() === shown || document.activeElement !== field;
    shown = text;
    taken = null;
    if (!isUntouched || field.value.trimEnd() === text) return;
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
      if (isWritten) remember();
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
