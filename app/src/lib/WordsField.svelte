<script lang="ts">
  // The tags or keywords of something, each with a button to take it away, and a field for more.
  import { tick } from "svelte";
  import { isInputMethodKey, wordsIn } from "./details";
  import "./details.css";

  interface Props {
    id: string;
    label: string;
    hint: string;
    words: readonly string[];
    disabled?: boolean;
    onset: (words: string[]) => Promise<unknown>;
  }

  let { id, label, hint, words, disabled = false, onset }: Props = $props();

  let field: HTMLInputElement;

  /** The list with what was changed last, until all of that is done: `words` can be behind it. */
  let sent: readonly string[] | null = null;
  let changing = 0;

  async function set(next: string[]): Promise<void> {
    sent = next;
    changing++;
    try {
      await onset(next);
      await tick();
    } finally {
      if (--changing === 0) sent = null;
    }
  }

  function take(): void {
    const added = wordsIn(field.value);
    if (added.length === 0) return;
    field.value = "";
    void set([...(sent ?? words), ...added]);
  }

  function onKey(e: KeyboardEvent): void {
    if (isInputMethodKey(e) || (e.key !== "Enter" && e.key !== ",")) return;
    e.preventDefault();
    take();
  }

  async function drop(word: string): Promise<void> {
    const all = sent ?? words;
    const index = all.indexOf(word);
    if (index >= 0) await set(all.filter((_, i) => i !== index));
    // The button is gone, and would take the focus with it.
    await tick();
    field?.focus();
  }
</script>

<div class="part">
  <label for={id}>{label}</label>
  {#if words.length > 0}
    <ul class="words" aria-label={label}>
      {#each words as word, i (i)}
        <li>
          {word}
          <button type="button" class="drop" aria-label={`Remove ${word}`} title="Remove" {disabled} onclick={() => drop(word)}>×</button>
        </li>
      {/each}
    </ul>
  {/if}
  <input {id} type="text" placeholder={hint} autocomplete="off" {disabled} bind:this={field} onkeydown={onKey} onchange={take} />
</div>

<style>
  .words {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
    margin-bottom: 0.35rem;
  }

  .words li {
    display: flex;
    align-items: center;
    max-width: 100%;
    overflow-wrap: anywhere;
    padding-left: 0.45rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--paper);
  }
</style>
