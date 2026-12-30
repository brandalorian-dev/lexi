<script lang="ts">
  // A field for text of several lines that is as high as its text. What is typed counts after
  // a pause and when the field is left; each time is one undo step of the document. It can
  // offer values: the arrow keys go through them, and Enter takes the one that is marked.
  import { onDestroy, onMount } from "svelte";
  import { isInputMethodKey } from "./details";

  interface Props {
    id: string;
    text: string;
    rows: number;
    disabled: boolean;
    /** An example that shows while the field is empty. */
    hint?: string;
    /** What is offered. */
    values?: readonly string[];
    /** It counts only when the field is left, or Enter is pressed. */
    waits?: boolean;
    /** Takes the text over; `before` is what was there when the user came. Returns whether that was possible. */
    ontake: (text: string, before: string) => Promise<boolean>;
  }

  let { id, text, rows, disabled, hint = "", values = [], waits = false, ontake }: Props = $props();

  const PAUSE_MS = 800;
  const OFFERED = 6;
  let field: HTMLTextAreaElement;
  let typing: ReturnType<typeof setTimeout> | undefined;
  /** The text when the field got the focus. */
  let before: string | undefined;

  function fit(): void {
    const pane = field.closest(".pane");
    const top = pane?.scrollTop ?? 0;
    field.style.height = "auto";
    // With its border, which `scrollHeight` leaves out.
    field.style.height = `${field.scrollHeight + field.offsetHeight - field.clientHeight}px`;
    // The pane was shorter for a moment, and may have moved.
    if (pane && pane.scrollTop !== top) pane.scrollTop = top;
  }

  function show(value: string): void {
    field.value = value;
    fit();
  }

  /** Also while the field has the focus, so that not much is lost if Lexi crashes. */
  function takeSoon(): void {
    clearTimeout(typing);
    // While it waits, what is there stays in the field.
    typing = setTimeout(() => (waits ? undefined : void take()), PAUSE_MS);
  }

  /** The values that fit what is typed. */
  let offers: readonly string[] = $state.raw([]);
  /** The marked one, or -1. */
  let current = $state(-1);

  function offer(all: boolean): void {
    const typed = field.value.trim().toLowerCase();
    const fits = (value: string): boolean => value.toLowerCase().includes(typed) && value.toLowerCase() !== typed;
    offers = typed !== "" || all ? values.filter(fits).slice(0, OFFERED) : [];
    current = -1;
  }

  function pick(value: string): void {
    show(value);
    offers = [];
    void take();
  }

  function onKey(e: KeyboardEvent): void {
    if (isInputMethodKey(e)) return;
    if (waits && e.key === "Enter" && current < 0) void take();
    else if (offers.length === 0) {
      if (e.key !== "ArrowDown" || field.value !== "") return;
      offer(true);
      if (offers.length === 0) return;
      current = 0;
    } else if (e.key === "Escape") offers = [];
    else if (e.key === "Enter" && current >= 0) pick(offers[current] ?? "");
    else if (e.key === "ArrowDown") current = (current + 1) % offers.length;
    else if (e.key === "ArrowUp" && current >= 0) current--;
    else return;
    e.preventDefault();
    e.stopPropagation();
  }

  function onInput(e: Event): void {
    fit();
    offer(false);
    clearTimeout(typing);
    // The text of an input method counts when it is done.
    if (!(e instanceof InputEvent && e.isComposing)) takeSoon();
  }

  /** A question can be open about it, which the focus goes to. */
  let taking = false;

  async function take(): Promise<void> {
    clearTimeout(typing);
    typing = undefined;
    if (disabled || taking || field.value.trimEnd() === text) return;
    taking = waits;
    try {
      if (!(await ontake(field.value, before ?? text)) && field) show(text);
    } finally {
      taking = false;
    }
  }

  $effect(() => {
    const now = text;
    // What is being typed stays, and so does a line break at its end.
    if (typing === undefined && field.value.trimEnd() !== now) show(now);
  });
  onMount(() => {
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
  onDestroy(() => clearTimeout(typing));
</script>

<div class="growing">
  <textarea
    {id}
    {rows}
    {disabled}
    placeholder={hint}
    aria-autocomplete={values.length > 0 ? "list" : undefined}
    aria-controls={values.length > 0 ? `${id}-values` : undefined}
    aria-activedescendant={current >= 0 ? `${id}-value-${current}` : undefined}
    bind:this={field}
    oninput={onInput}
    onkeydown={onKey}
    oncompositionend={takeSoon}
    onchange={take}
    onfocus={() => (before = text)}
    onblur={() => {
      offers = [];
      void take();
      before = undefined;
    }}
  ></textarea>
  {#if values.length > 0}
    <ul id={`${id}-values`} role="listbox" aria-label="Used before" hidden={offers.length === 0}>
      {#each offers as value, i (value)}
        <!-- The keys are those of the field. Pressing the mouse there would take the focus from it. -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          id={`${id}-value-${i}`}
          role="option"
          aria-selected={i === current}
          onmousedown={(e) => e.preventDefault()}
          onclick={() => pick(value)}
        >
          {value}
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .growing {
    position: relative;
  }

  textarea::placeholder {
    color: var(--muted);
    opacity: 0.75;
  }

  ul {
    position: absolute;
    z-index: 1;
    inset-inline: 0;
    top: calc(100% + 2px);
    margin: 0;
    padding: 0.2rem;
    list-style: none;
    font-size: 0.85rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--paper);
    box-shadow: 0 4px 12px rgb(0 0 0 / 20%);
  }

  ul[hidden] {
    display: none;
  }

  li {
    padding: 0.25rem 0.4rem;
    border-radius: 4px;
    cursor: pointer;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  li[aria-selected="true"],
  li:hover {
    background: var(--chrome);
  }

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

  :disabled {
    opacity: 0.5;
    cursor: default;
  }
</style>
