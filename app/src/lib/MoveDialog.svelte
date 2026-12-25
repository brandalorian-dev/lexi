<script lang="ts">
  // "Move to…": moves the selected items to another folder without the mouse (M3_PLAN
  // section 3.5). The field keeps the focus; the arrow keys go through the folders.
  import { tick } from "svelte";
  import type { Destination } from "./project";

  let dialog: HTMLDialogElement;
  let list: HTMLDivElement | undefined = $state();
  let typed = $state("");
  let folders: readonly Destination[] = $state.raw([]);
  /** What is to be moved, in words. */
  let what = $state("");
  let chosen: string | null = $state(null);
  let move: (folder: string) => void = () => {};

  const wanted = $derived(typed.trim().toLowerCase());
  const shown = $derived(folders.filter((f) => f.name.toLowerCase().includes(wanted)));
  const usable = $derived(shown.filter((f) => !f.isHere));
  /** Of a search the first one found, unless the user chose another. */
  const active = $derived(
    usable.find((f) => f.path === chosen) ?? (wanted === "" ? undefined : usable[0]),
  );

  /** `onmove` gets the folder that the user chose. */
  export function open(items: string, destinations: readonly Destination[], onmove: (folder: string) => void): void {
    if (dialog.open) return;
    what = items;
    folders = destinations;
    move = onmove;
    typed = "";
    chosen = null;
    dialog.showModal();
  }

  function submit(e: Event): void {
    e.preventDefault();
    if (!active) return;
    const { path } = active;
    dialog.close();
    move(path);
  }

  function onKeyDown(e: KeyboardEvent): void {
    if (e.isComposing || e.keyCode === 229 || (e.key !== "ArrowDown" && e.key !== "ArrowUp")) return;
    e.preventDefault();
    const at = active ? usable.indexOf(active) : -1;
    const next = e.key === "ArrowDown" ? at + 1 : at < 0 ? usable.length - 1 : at - 1;
    chosen = usable[Math.max(0, Math.min(next, usable.length - 1))]?.path ?? null;
    void tick().then(() => list?.querySelector("[aria-selected=true]")?.scrollIntoView({ block: "nearest" }));
  }

  const idOf = (folder: Destination): string => `destination-${folders.indexOf(folder)}`;
</script>

<dialog bind:this={dialog} aria-labelledby="move-title">
  <form onsubmit={submit}>
    <h2 id="move-title">Move {what} to…</h2>
    <!-- svelte-ignore a11y_autofocus -->
    <input
      role="combobox"
      aria-label="Find a folder"
      aria-expanded="true"
      aria-controls="destinations"
      aria-autocomplete="list"
      aria-activedescendant={active && idOf(active)}
      placeholder="Find a folder"
      spellcheck="false"
      autocomplete="off"
      autofocus
      bind:value={typed}
      onkeydown={onKeyDown}
    />
    <div id="destinations" class="list" role="listbox" aria-label="Folders" bind:this={list}>
      {#each shown as folder (folder.path)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div
          id={idOf(folder)}
          class="folder"
          role="option"
          tabindex="-1"
          aria-selected={folder === active}
          aria-disabled={folder.isHere}
          style:--level={wanted === "" ? folder.level : 1}
          onmousedown={(e) => e.preventDefault()}
          onclick={() => {
            if (!folder.isHere) chosen = folder.path;
          }}
          ondblclick={(e) => {
            if (!folder.isHere) submit(e);
          }}
        >
          {folder.name}{#if folder.isHere}<span class="more">already here</span>{:else if wanted !== "" && folder.within}<span
              class="more">in {folder.within}</span
            >{/if}
        </div>
      {:else}
        <p class="more">No folder has this in its name.</p>
      {/each}
    </div>
    <div class="choices">
      <button type="submit" disabled={!active}>Move</button>
      <button type="button" onclick={() => dialog.close()}>Cancel</button>
    </div>
  </form>
</dialog>

<style>
  dialog {
    width: 26rem;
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

  form {
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
  }

  h2 {
    margin: 0;
    overflow: hidden;
    font-size: 1rem;
    text-overflow: ellipsis;
  }

  input {
    padding: 0.3rem 0.4rem;
    font: inherit;
    color: var(--text);
    background: var(--paper);
    border: 1px solid var(--border);
    border-radius: 4px;
  }

  .list {
    height: 16rem;
    overflow-y: auto;
    border: 1px solid var(--border);
    border-radius: 4px;
  }

  .folder {
    padding: 0.2rem 0.5rem 0.2rem calc(0.5rem + (var(--level) - 1) * 0.9rem);
    cursor: pointer;
  }

  .folder[aria-selected="true"] {
    color: var(--accent-text);
    background: var(--accent);
  }

  .folder[aria-disabled="true"] {
    opacity: 0.5;
    cursor: default;
  }

  .more {
    margin-left: 0.6rem;
    font-size: 0.85rem;
    opacity: 0.7;
  }

  .choices {
    display: flex;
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

  button:disabled {
    opacity: 0.5;
    cursor: default;
  }

  button:focus,
  input:focus {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
</style>
