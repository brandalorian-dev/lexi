<script lang="ts">
  // A field that finds entries of the Compendium by their names and keywords.
  import { GROUP_NAMES, isInputMethodKey, type FoundEntry } from "./details";

  interface Props {
    /** Of the list with what was found. */
    id: string;
    label: string;
    hint: string;
    disabled: boolean;
    /** The file it is for, which is not offered. */
    path: string | null;
    find: (query: string) => Promise<FoundEntry[]>;
    /** What to say about an entry besides, if anything. */
    note?: (entry: FoundEntry) => string;
    onpick: (entry: FoundEntry) => void;
  }

  let { id, label, hint, disabled, path, find, note = () => "", onpick }: Props = $props();

  let field: HTMLInputElement;
  let query = $state("");
  let found: FoundEntry[] = $state.raw([]);
  /** What was typed when these were found. */
  let foundFor = "";
  let current = $state(0);
  let searches = 0;

  export function focus(): void {
    field.focus();
  }

  async function search(): Promise<void> {
    const turn = ++searches;
    if (query.trim() === "") {
      found = [];
      return;
    }
    const wanted = query;
    const entries = await find(wanted).catch((error: unknown) => {
      console.error("lexi: the entries could not be searched", error);
      return [];
    });
    if (turn !== searches) return;
    foundFor = wanted;
    found = entries.filter((e) => e.file.path !== path);
    current = 0;
  }

  function end(): void {
    searches++;
    found = [];
  }

  function pick(entry: FoundEntry): void {
    end();
    query = "";
    field.focus();
    onpick(entry);
  }

  function onKey(e: KeyboardEvent): void {
    if (isInputMethodKey(e) || found.length === 0) return;
    // What was found for other words is not what the user means.
    const entry = foundFor === query ? found[current] : undefined;
    if (e.key === "Escape") end();
    else if (e.key === "Enter") {
      if (entry) pick(entry);
    } else if (e.key === "ArrowDown") current = (current + 1) % found.length;
    else if (e.key === "ArrowUp") current = (current + found.length - 1) % found.length;
    else return;
    e.preventDefault();
  }
</script>

<div class="find">
  <input
    type="text"
    role="combobox"
    aria-label={label}
    aria-expanded={found.length > 0}
    aria-controls={id}
    aria-autocomplete="list"
    aria-activedescendant={found.length > 0 ? `${id}-${current}` : undefined}
    placeholder={hint}
    autocomplete="off"
    {disabled}
    bind:this={field}
    bind:value={query}
    oninput={search}
    onkeydown={onKey}
    onblur={end}
  />
  <ul {id} role="listbox" aria-label="Entries" hidden={found.length === 0}>
    {#each found as entry, i (entry.file.path)}
      <!-- The keys are those of the field. Pressing the mouse there would take the focus from it. -->
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <li
        id={`${id}-${i}`}
        role="option"
        aria-selected={i === current}
        onmousedown={(e) => e.preventDefault()}
        onclick={() => pick(entry)}
      >
        <span>{entry.file.name}</span>
        <span class="note">{entry.by !== null ? `${entry.by} · ` : ""}{GROUP_NAMES[entry.file.group]}{note(entry)}</span>
      </li>
    {/each}
  </ul>
</div>

<style>
  .find {
    position: relative;
    flex: 1;
    min-width: 0;
  }

  input {
    font: inherit;
    font-size: 0.85rem;
    box-sizing: border-box;
    width: 100%;
    padding: 0.25rem 0.4rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--paper);
    color: var(--text);
  }

  input:disabled {
    opacity: 0.5;
    cursor: default;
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
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 0 0.5rem;
    padding: 0.25rem 0.4rem;
    border-radius: 4px;
    cursor: pointer;
  }

  li[aria-selected="true"] {
    background: var(--chrome);
  }

  .note {
    color: var(--muted);
    font-size: 0.8rem;
  }
</style>
