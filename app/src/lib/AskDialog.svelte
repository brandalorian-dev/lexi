<script lang="ts">
  // One modal question at a time. Escape and Cancel answer null.
  import type { Question } from "./files";

  let dialog: HTMLDialogElement;
  let question: Question | null = $state(null);
  let answer: ((id: string | null) => void) | undefined;
  let chosen: string | null = null;

  export function ask<Id extends string>(next: Question<Id>): Promise<Id | null> {
    // The window was asked to close, for example, while another question is open.
    answer?.(null);
    question = next;
    chosen = null;
    return new Promise((resolve) => {
      answer = resolve as (id: string | null) => void;
      if (!dialog.open) dialog.showModal();
      // The buttons are drawn a moment later.
      requestAnimationFrame(() => dialog.querySelector<HTMLElement>("[data-default]")?.focus());
    });
  }

  function choose(id: string | null): void {
    chosen = id;
    dialog.close();
  }

  function onClose(): void {
    answer?.(chosen);
    answer = undefined;
  }
</script>

<dialog bind:this={dialog} onclose={onClose} aria-labelledby="ask-title" aria-describedby="ask-text">
  {#if question}
    <h2 id="ask-title">{question.title}</h2>
    <p id="ask-text">{question.text}</p>
    <div class="choices">
      {#each question.choices as choice, i (choice.id)}
        <button
          type="button"
          data-default={i === 0 && !question.careful ? "" : undefined}
          onclick={() => choose(choice.id)}>{choice.label}</button
        >
      {/each}
      <button type="button" data-default={question.careful ? "" : undefined} onclick={() => choose(null)}>
        Cancel
      </button>
    </div>
  {/if}
</dialog>

<style>
  dialog {
    max-width: 30rem;
    padding: 1rem 1.25rem;
    color: var(--text);
    background: var(--paper);
    border: 1px solid var(--border);
    border-radius: 8px;
    box-shadow: 0 6px 24px var(--shadow);
  }

  dialog::backdrop {
    background: rgb(0 0 0 / 0.3);
  }

  h2 {
    margin: 0 0 0.5rem;
    font-size: 1rem;
    overflow-wrap: anywhere;
  }

  p {
    margin: 0 0 1rem;
  }

  .choices {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 0.5rem;
  }

  button {
    font: inherit;
    padding: 0.3rem 0.8rem;
    color: var(--text);
    background: var(--chrome);
    border: 1px solid var(--border);
    border-radius: 6px;
    cursor: pointer;
  }

  button:focus-visible,
  button:focus {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
</style>
