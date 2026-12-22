<script lang="ts">
  // Covers the window while one of the system's file dialogs is open. On Linux that
  // dialog does not block Lexi's window and can end up behind it.
  import { onMount } from "svelte";

  let dialog: HTMLDialogElement;

  onMount(() => {
    dialog.showModal();
    return () => dialog.close();
  });

  /** Only the system's dialog can end this. */
  function keepOpen(e: Event): void {
    e.preventDefault();
  }
</script>

<dialog
  bind:this={dialog}
  oncancel={keepOpen}
  onkeydown={(e) => e.key === "Escape" && keepOpen(e)}
  aria-labelledby="picking-text"
>
  <p id="picking-text">Choose a file in the file dialog, or cancel it to go on writing.</p>
</dialog>

<style>
  dialog {
    padding: 0.75rem 1.25rem;
    color: var(--text);
    background: var(--paper);
    border: 1px solid var(--border);
    border-radius: 8px;
    box-shadow: 0 6px 24px var(--shadow);
    outline: none;
  }

  dialog::backdrop {
    background: rgb(0 0 0 / 0.3);
  }

  p {
    margin: 0;
  }
</style>
