<script lang="ts">
  // The list of what a link can lead to (M4_PLAN section 3.7): under the brackets that were
  // typed in the page, which keeps the focus, or with a field of its own for "Link to…".
  import { GROUP_NAMES, isInputMethodKey } from "./details";
  import type { Box } from "./editor/linking";
  import { placeNear, type LinkOffer } from "./links";

  interface Props {
    id: string;
    box: Box;
    /** It has a field, with this text at first. Null for what is typed in the page. */
    typed: string | null;
    offers: readonly LinkOffer[];
    current: number;
    /** The search for what was typed is over. */
    settled: boolean;
    /** The text is in a project. Otherwise there are only web addresses. */
    hasFiles: boolean;
    onquery: (text: string) => void;
    /** Returns whether the key was for the list. */
    onkey: (key: string) => boolean;
    onpick: (offer: LinkOffer) => void;
    /** The field has lost the focus. */
    onleave: () => void;
  }

  let { id, box, typed, offers, current, settled, hasFiles, onquery, onkey, onpick, onleave }: Props = $props();

  let element: HTMLElement;
  let field: HTMLInputElement | undefined = $state();

  $effect(() => {
    // Its height changes with them.
    void offers;
    void settled;
    const { left, top } = placeNear(box, element.getBoundingClientRect(), { width: innerWidth, height: innerHeight });
    element.style.left = `${left}px`;
    element.style.top = `${top}px`;
  });

  $effect(() => {
    field?.focus();
    field?.select();
  });

  function onKeyDown(e: KeyboardEvent): void {
    if (isInputMethodKey(e) || e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return;
    if (onkey(e.key)) e.preventDefault();
  }

  const keyOf = (offer: LinkOffer): string => (offer.what === "file" ? offer.entry.file.path : offer.what);
</script>

<!-- A press of the mouse would take the focus from where it is. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="list"
  data-keeps-focus
  bind:this={element}
  onmousedown={(e) => {
    if (e.target !== field) e.preventDefault();
  }}
>
  {#if typed !== null}
    <input
      type="text"
      role="combobox"
      aria-label="Link to"
      aria-expanded={offers.length > 0}
      aria-controls={id}
      aria-autocomplete="list"
      aria-activedescendant={offers.length > 0 ? `${id}-${current}` : undefined}
      placeholder={hasFiles ? "A file, or a web address" : "A web address"}
      autocomplete="off"
      spellcheck="false"
      value={typed}
      bind:this={field}
      oninput={(e) => onquery(e.currentTarget.value)}
      onkeydown={onKeyDown}
      onblur={onleave}
    />
  {/if}
  <ul {id} role="listbox" aria-label="Files to link to" aria-busy={!settled}>
    {#each offers as offer, i (keyOf(offer))}
      <!-- The keys are those of the page or of the field. -->
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <li id={`${id}-${i}`} role="option" aria-selected={i === current} onclick={() => onpick(offer)}>
        {#if offer.what === "file"}
          {const { file, by } = $derived(offer.entry)}
          <span>{file.name}</span>
          <span class="note">{by !== null ? `${by} · ` : ""}{GROUP_NAMES[file.group]}</span>
        {:else if offer.what === "web"}
          <span>{offer.address}</span>
          <span class="note">Web address</span>
        {:else}
          <span>New entry “{offer.name}”…</span>
        {/if}
      </li>
    {/each}
  </ul>
  {#if offers.length === 0}<p class="note">
      {#if !hasFiles}This text is in no project, so it can only have links to web addresses.
      {:else}{settled ? "No file fits." : "Searching…"}{/if}
    </p>{/if}
</div>

<style>
  .list {
    position: fixed;
    z-index: 3;
    box-sizing: border-box;
    width: 20rem;
    max-width: calc(100vw - 8px);
    padding: 0.2rem;
    font-size: 0.85rem;
    color: var(--text);
    background: var(--paper);
    border: 1px solid var(--border);
    border-radius: 6px;
    box-shadow: 0 4px 12px var(--shadow);
  }

  input {
    box-sizing: border-box;
    width: 100%;
    margin-bottom: 0.2rem;
    padding: 0.25rem 0.4rem;
    font: inherit;
    color: var(--text);
    background: var(--paper);
    border: 1px solid var(--border);
    border-radius: 4px;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 0 0.5rem;
    padding: 0.25rem 0.4rem;
    overflow-wrap: anywhere;
    border-radius: 4px;
    cursor: pointer;
  }

  li[aria-selected="true"] {
    background: var(--chrome);
  }

  .note {
    margin: 0;
    color: var(--muted);
    font-size: 0.8rem;
  }

  p.note {
    padding: 0.25rem 0.4rem;
  }
</style>
