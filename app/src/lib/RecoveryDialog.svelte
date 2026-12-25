<script lang="ts">
  // After a crash: the texts that were not saved, to restore or discard each (M3_PLAN section
  // 3.7). Closing it decides nothing; what is left is offered again at the next start.
  import { tick } from "svelte";
  import type { Ask } from "./files";
  import { startOf, type FoundCopy } from "./recovery";

  interface Props {
    ask: Ask;
    /** Opens the text. False if it could not be. */
    onrestore: (copy: FoundCopy) => Promise<boolean>;
    /** Removes the copy for good. */
    onforget: (copy: FoundCopy) => Promise<void>;
    onclosed: () => void;
  }

  let { ask, onrestore, onforget, onclosed }: Props = $props();

  let dialog: HTMLDialogElement;
  let copies: readonly FoundCopy[] = $state.raw([]);
  let busy = $state(false);
  let problem: string | null = $state(null);

  export function open(found: readonly FoundCopy[]): void {
    copies = found;
    dialog.showModal();
    focusFirst();
  }

  async function run(work: () => Promise<void>): Promise<void> {
    if (busy) return;
    busy = true;
    problem = null;
    try {
      await work();
    } catch (error) {
      problem = error instanceof Error ? error.message : String(error);
    }
    busy = false;
    if (copies.length === 0) dialog.close();
    // The button that was pressed is gone.
    else focusFirst();
  }

  /** Once the texts are drawn. */
  function focusFirst(): void {
    void tick().then(() => dialog.querySelector<HTMLElement>("li button")?.focus());
  }

  async function restore(copy: FoundCopy): Promise<void> {
    if (!(await onrestore(copy))) throw new Error(`${copy.name} could not be restored. Its text is still kept.`);
    await forget(copy);
  }

  async function forget(copy: FoundCopy): Promise<void> {
    await onforget(copy);
    copies = copies.filter((c) => c !== copy);
  }

  const restoreAll = (): Promise<void> =>
    run(async () => {
      // Opening a project closes other tabs, so what belongs to one comes first.
      const first = copies.filter((c) => c.root !== null);
      for (const copy of [...first, ...copies.filter((c) => c.root === null)]) await restore(copy);
    });

  const discard = (copy: FoundCopy): Promise<void> =>
    run(async () => {
      const answer = await ask({
        title: `Discard the text of ${copy.name}?`,
        text: "What was not saved before the crash will be lost. The file on disk stays as it is.",
        choices: [{ id: "discard", label: "Discard" }],
        careful: true,
      });
      if (answer !== null) await forget(copy);
    });

  const time = (at: number): string => new Date(at).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="recovery-title"
  oncancel={(e) => busy && e.preventDefault()}
  onclose={onclosed}
>
  <h2 id="recovery-title">Lexi was not closed properly</h2>
  <p>
    {copies.length === 1 ? "This text was" : "These texts were"} not saved. Restoring opens a text again and leaves the
    file on disk as it is until you write in it or save it.
  </p>
  <ul>
    {#each copies as copy (copy.key)}
      <li>
        <div class="about">
          <strong>{copy.name}</strong> <span class="muted">{time(copy.at)}</span>
          <div class="muted where">{copy.path ?? "Not saved to a file yet"}</div>
          <div class="text">{startOf(copy.text)}</div>
        </div>
        <button type="button" disabled={busy} aria-label={`Restore ${copy.name}`} onclick={() => run(() => restore(copy))}
          >Restore</button
        >
        <button type="button" disabled={busy} aria-label={`Discard ${copy.name}`} onclick={() => discard(copy)}
          >Discard…</button
        >
      </li>
    {/each}
  </ul>
  {#if problem}<p role="alert">{problem}</p>{/if}
  <div class="choices">
    {#if copies.length > 1}
      <button type="button" disabled={busy} onclick={restoreAll}>Restore all</button>
    {/if}
    <button type="button" disabled={busy} onclick={() => dialog.close()}>Decide next time</button>
  </div>
</dialog>

<style>
  dialog {
    box-sizing: border-box;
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

  ul {
    max-height: 50vh;
    margin: 0 0 0.75rem;
    padding: 0;
    overflow: auto;
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.5rem 0;
    border-top: 1px solid var(--border);
  }

  .about {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .muted {
    color: var(--muted);
    font-size: 0.85rem;
  }

  .text {
    margin-top: 0.2rem;
  }

  .choices {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
  }

  button {
    flex-shrink: 0;
    font: inherit;
    font-size: 0.9rem;
    padding: 0.25rem 0.75rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--chrome);
    color: var(--text);
    cursor: pointer;
  }

  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
</style>
