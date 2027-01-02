<script lang="ts">
  // A field that holds any number of lines, such as the goals of a character: each has a field
  // of its own, and a button adds one. In the file they are the lines of one text.
  import { tick, untrack } from "svelte";
  import { isInputMethodKey } from "./details";
  import { linesOf } from "./forms";
  import GrowingField from "./GrowingField.svelte";

  interface Props {
    /** Of the button. */
    id: string;
    text: string;
    /** What a line is called. */
    one: string;
    hint: string;
    disabled: boolean;
    /** Takes the text over; `before` is what was there when the user came. Returns whether that was possible. */
    ontake: (text: string, before: string) => Promise<boolean>;
  }

  let { id, text, one, hint, disabled, ontake }: Props = $props();

  interface Line {
    /** Stays with it while others come and go: the focus and a click are about one line. */
    readonly key: number;
    readonly text: string;
  }

  let keys = 0;
  const line = (text: string): Line => ({ key: keys++, text });

  /** The lines that show. Empty ones stay until the user leaves all of them, and are not in the text. */
  let lines: readonly Line[] = $state.raw([]);
  const textOf = (lines: readonly Line[]): string => linesOf(lines.map((l) => l.text).join("\n")).join("\n");
  let list: HTMLElement | undefined = $state();
  let adder: HTMLButtonElement | undefined = $state();
  let before: string | undefined;
  /** A mouse button is down on one of them, and the click is still to come. */
  let isPressed = false;

  $effect.pre(() => {
    const now = linesOf(text);
    // Another one is not what has just been typed here.
    untrack(() => {
      if (now.join("\n") !== textOf(lines)) lines = now.map((text, i) => ({ key: lines[i]?.key ?? keys++, text }));
    });
  });

  const lineId = (at: number): string => `${id}-${at}`;

  async function take(next: readonly Line[]): Promise<boolean> {
    const was = lines;
    // Together with the document, or the user would be in another line.
    lines = next;
    if (textOf(next) === linesOf(text).join("\n")) return true;
    const done = await ontake(textOf(next), before ?? text);
    if (!done) lines = was;
    return done;
  }

  /** What was typed can have several lines, if it was pasted. */
  function set(key: number, typed: string): Promise<boolean> {
    const [first = "", ...more] = linesOf(typed);
    return take(lines.flatMap((l) => (l.key === key ? [{ key, text: first }, ...more.map(line)] : [l])));
  }

  async function add(): Promise<void> {
    if (lines.at(-1)?.text !== "") lines = [...lines, line("")];
    await tick();
    document.getElementById(lineId(lines.length - 1))?.focus();
  }

  async function drop(key: number): Promise<void> {
    await take(lines.filter((l) => l.key !== key && l.text !== ""));
    await tick();
    adder?.focus();
  }

  /** Enter goes on with the next line. */
  function onKey(e: KeyboardEvent, at: number): void {
    const field = e.target;
    if (!(field instanceof HTMLTextAreaElement) || isInputMethodKey(e) || e.key !== "Enter") return;
    e.preventDefault();
    e.stopPropagation();
    if (field.value.trim() === "") return;
    const next = document.getElementById(lineId(at + 1));
    // Leaving it takes it over.
    if (next) next.focus();
    else {
      field.blur();
      void add();
    }
  }

  /** Takes the empty lines away once the user has left, and what was typed has been taken. */
  function tidySoon(): void {
    setTimeout(() => {
      if (isPressed || list?.contains(document.activeElement)) return;
      before = undefined;
      if (lines.some((l) => l.text === "")) lines = lines.filter((l) => l.text !== "");
    });
  }

  function onRelease(): void {
    if (!isPressed) return;
    // The click comes first.
    isPressed = false;
    tidySoon();
  }
</script>

<svelte:window onpointerup={onRelease} onpointercancel={onRelease} />

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="lines" bind:this={list} onfocusin={() => (before ??= text)} onfocusout={tidySoon} onpointerdown={() => (isPressed = true)}>
  {#each lines as line, at (line.key)}
    <!-- Only Enter, which would make a new line in the field. -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="one" onkeydowncapture={(e) => onKey(e, at)}>
      <GrowingField id={lineId(at)} label={`${one} ${at + 1}`} rows={1} text={line.text} {hint} {disabled} ontake={(typed) => set(line.key, typed)} />
      <button type="button" class="drop" aria-label={`Remove ${one.toLowerCase()} ${at + 1}`} title="Remove" {disabled} onclick={() => void drop(line.key)}>×</button>
    </div>
  {/each}
  {#if lines.at(-1)?.text !== ""}
    <button type="button" class="more" {id} {disabled} bind:this={adder} onclick={() => void add()}>+ {one}</button>
  {/if}
</div>

<style>
  .one {
    display: flex;
    align-items: baseline;
    gap: 0.4rem;
    margin-bottom: 0.3rem;
  }

  .one :global(.growing) {
    flex: 1;
    min-width: 0;
  }
</style>
