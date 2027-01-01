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

  /** The lines that show. An empty one stays until the user leaves it, and is not in the text. */
  let lines: readonly string[] = $state.raw([]);
  const textOf = (lines: readonly string[]): string => linesOf(lines.join("\n")).join("\n");
  let adder: HTMLButtonElement | undefined = $state();
  let before: string | undefined;

  $effect.pre(() => {
    const now = linesOf(text);
    // Another one is not what has just been typed here.
    if (now.join("\n") !== untrack(() => textOf(lines))) lines = now;
  });

  const lineId = (at: number): string => `${id}-${at}`;

  async function take(next: readonly string[]): Promise<boolean> {
    const was = lines;
    // Together with the document, or the user would be in another line.
    lines = next;
    if (textOf(next) === linesOf(text).join("\n")) return true;
    const done = await ontake(textOf(next), before ?? text);
    if (!done) lines = was;
    return done;
  }

  const set = (at: number, typed: string): Promise<boolean> =>
    take(lines.flatMap((line, i) => (i !== at ? [line] : typed.trim() === "" ? [""] : linesOf(typed))));

  async function add(): Promise<void> {
    if (lines.at(-1) !== "") lines = [...lines, ""];
    await tick();
    document.getElementById(lineId(lines.length - 1))?.focus();
  }

  async function drop(at: number): Promise<void> {
    await take(lines.filter((_, i) => i !== at));
    await tick();
    adder?.focus();
  }

  /** Enter goes on with the next line. */
  function onKey(e: KeyboardEvent, at: number): void {
    if (isInputMethodKey(e) || e.key !== "Enter") return;
    e.preventDefault();
    e.stopPropagation();
    const field = e.target as HTMLTextAreaElement;
    if (field.value.trim() === "") return;
    const next = document.getElementById(lineId(at + 1));
    // Leaving it takes it over.
    if (next) next.focus();
    else {
      field.blur();
      void add();
    }
  }

  function onLeave(e: FocusEvent & { currentTarget: HTMLElement }): void {
    const to = e.relatedTarget;
    if (!(to instanceof Node) || !e.currentTarget.contains(to)) before = undefined;
    // Once what was typed has been taken.
    setTimeout(() => {
      const focused = document.activeElement?.id;
      if (lines.some((line, i) => line === "" && lineId(i) !== focused)) lines = lines.filter((line, i) => line !== "" || lineId(i) === focused);
    });
  }
</script>

<div class="lines" onfocusin={() => (before ??= text)} onfocusout={onLeave}>
  {#each lines as line, at (at)}
    <!-- Only Enter, which would make a new line in the field. -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="one" onkeydowncapture={(e) => onKey(e, at)}>
      <GrowingField id={lineId(at)} label={`${one} ${at + 1}`} rows={1} text={line} {hint} {disabled} ontake={(typed) => set(at, typed)} />
      <button type="button" class="drop" aria-label={`Remove ${one.toLowerCase()} ${at + 1}`} title="Remove" {disabled} onclick={() => void drop(at)}>×</button>
    </div>
  {/each}
  {#if lines.at(-1) !== ""}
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
