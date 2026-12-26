<script lang="ts">
  // What Lexi is, its version, and the licenses of what is built into it (M3_PLAN 3.10).
  interface Props {
    version: string;
    onclosed: () => void;
  }

  let { version, onclosed }: Props = $props();

  let dialog: HTMLDialogElement;
  let notices: string | null = $state(null);
  let problem = $state(false);

  export function open(): void {
    if (!dialog.open) dialog.showModal();
  }

  /** Long, so it is only read when someone wants to see it. */
  async function load(): Promise<void> {
    if (notices !== null) return;
    problem = false;
    try {
      const text = await (await fetch("/licenses/third-party.txt")).text();
      // `pnpm tauri dev` has no such file and answers with the page instead.
      if (!text.startsWith("Third-party notices")) throw new Error("not the notices");
      notices = text;
    } catch {
      problem = true;
    }
  }
</script>

<dialog bind:this={dialog} onclose={onclosed} aria-labelledby="about-title">
  <h2 id="about-title">Lexi {version}</h2>
  <p>A free, open-source word processor for creative writing projects.</p>
  <p>
    Copyright 2026 The Lexi contributors. Licensed under the Apache License, Version 2.0.<br />
    <span class="address">https://github.com/brandalorian-dev/lexi</span>
  </p>
  <details ontoggle={(e) => e.currentTarget.open && void load()}>
    <summary>Licenses of the libraries and the font in Lexi</summary>
    {#if notices !== null}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex (to scroll it with the keyboard) -->
      <pre tabindex="0" aria-label="License texts">{notices}</pre>
    {:else if problem}
      <p role="alert">The license texts are only in the built app.</p>
    {/if}
  </details>
  <div class="choices">
    <!-- svelte-ignore a11y_autofocus (in a dialog this is where the focus goes) -->
    <button type="button" autofocus onclick={() => dialog.close()}>Close</button>
  </div>
</dialog>

<style>
  dialog {
    width: 40rem;
    max-width: 90vw;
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
  }

  p {
    margin: 0 0 0.75rem;
  }

  .address {
    user-select: text;
  }

  summary {
    cursor: pointer;
  }

  pre {
    height: 50vh;
    margin: 0.5rem 0 0;
    padding: 0.5rem;
    overflow: auto;
    font-size: 0.8rem;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
    border: 1px solid var(--border);
    border-radius: 4px;
  }

  .choices {
    display: flex;
    justify-content: flex-end;
    margin-top: 1rem;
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

  button:focus,
  summary:focus-visible,
  pre:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
</style>
