<script lang="ts">
  // What a file says about itself (M4_PLAN section 3.5, ADR-0018): its abstract, tags and
  // keywords, what it links to and what links to it. Every change is one undo step and is
  // saved with the file. App.svelte makes another one of these for each document.
  import { onDestroy, onMount, tick, untrack } from "svelte";
  import {
    GROUP_NAMES,
    isAssigned,
    isShowable,
    linksOf,
    wordsIn,
    type FileLinks,
    type FoundEntry,
    type LinkRow,
    type LostRow,
    type Lookup,
    type ProjectFile,
    type RowGroup,
  } from "./details";
  import type { EditorView } from "./editor/view";
  import type { HeaderLink, MetadataData } from "./engine";

  interface Props {
    view: EditorView;
    metadata: MetadataData | null;
    /** Goes up with each change of the document. */
    revision: number;
    /** The place of the file in the open project, if it is in it. */
    path: string | null;
    /** Goes up when something in the index has changed. */
    indexed: number;
    lookUp: (path: string, targets: readonly string[]) => Promise<Lookup | null>;
    findEntries: (query: string) => Promise<FoundEntry[]>;
    onopen: (path: string, across: boolean) => void;
    /** Takes the links of one kind to the file at `to` out of the header of the file at `from`. */
    onremove: (from: string, to: string, kind: string | null) => void;
  }

  let { view, metadata, revision, path, indexed, lookUp, findEntries, onopen, onremove }: Props = $props();

  type WordEntry = "tags" | "keywords";

  /** How long after typing the abstract counts, and the links in the text are looked at. */
  const PAUSE_MS = 800;
  const LINKS_MS = 300;
  /** So many files of a group show at first. A character can be in hundreds of scenes. */
  const SHOWN = 20;
  const ENTRIES = ["abstract", "tags", "keywords", "links"];

  const locked = $derived(!metadata || metadata.problem !== null);
  const isUsable = (entry: string): boolean => !locked && !metadata?.unusable.includes(entry);
  const unusable = $derived((metadata?.unusable ?? []).filter((entry) => ENTRIES.includes(entry)));

  let message = $state("");
  /** An input method is writing in one of the fields. */
  let composing = $state(false);
  /** Whether a key is for the input method: WebKit sends its last one after it has ended. */
  const isInputMethodKey = (e: KeyboardEvent): boolean => e.isComposing || e.keyCode === 229;

  /** Runs a change once an input method in the page is done. */
  async function change(run: () => string | null): Promise<boolean> {
    // Waits only if it must: DocumentFile counts on the value being there at once.
    if (view.composing) await view.finishComposition();
    message = run() ?? "";
    return message === "";
  }

  // The abstract

  let abstract: HTMLTextAreaElement | undefined = $state();
  let typing: ReturnType<typeof setTimeout> | undefined;

  function fit(field: HTMLTextAreaElement): void {
    const pane = field.closest(".pane");
    const top = pane?.scrollTop ?? 0;
    field.style.height = "auto";
    // With its border, which `scrollHeight` leaves out.
    field.style.height = `${field.scrollHeight + field.offsetHeight - field.clientHeight}px`;
    // The pane was shorter for a moment, and may have moved.
    if (pane && pane.scrollTop !== top) pane.scrollTop = top;
  }

  /** Also while the field has the focus, so that not much is lost if Lexi crashes. */
  function takeSoon(): void {
    clearTimeout(typing);
    typing = setTimeout(() => void takeAbstract(), PAUSE_MS);
  }

  function onAbstractInput(e: Event): void {
    if (abstract) fit(abstract);
    clearTimeout(typing);
    // The text of an input method counts when it is done.
    if (!(e instanceof InputEvent && e.isComposing)) takeSoon();
  }

  async function takeAbstract(): Promise<void> {
    clearTimeout(typing);
    typing = undefined;
    if (!abstract || !isUsable("abstract")) return;
    const text = abstract.value;
    if (text.trimEnd() === (metadata?.summary ?? "")) return;
    const done = await change(() => view.changeMetadata((ed, now) => ed.setSummary(text, now)));
    if (!done && abstract) showAbstract(abstract, metadata?.summary ?? "");
  }

  function showAbstract(field: HTMLTextAreaElement, text: string): void {
    field.value = text;
    fit(field);
  }

  $effect(() => {
    const text = metadata?.summary ?? "";
    // What is being typed stays, and so does a line break at its end.
    if (abstract && typing === undefined && abstract.value.trimEnd() !== text) showAbstract(abstract, text);
  });
  onMount(() => {
    if (!abstract) return;
    // The pane can get another width, or have had none.
    let width = 0;
    const field = abstract;
    const observer = new ResizeObserver(() => {
      if (field.offsetWidth === width) return;
      width = field.offsetWidth;
      fit(field);
    });
    observer.observe(field);
    return () => observer.disconnect();
  });
  onDestroy(() => clearTimeout(typing));

  // Tags and keywords

  function setWords(entry: WordEntry, words: string[]): Promise<boolean> {
    return change(() => view.changeMetadata((ed, now) => ed.setWords(entry, words, now)));
  }

  function takeWords(field: HTMLInputElement, entry: WordEntry): void {
    const added = wordsIn(field.value);
    if (added.length === 0) return;
    field.value = "";
    void setWords(entry, [...(metadata?.[entry] ?? []), ...added]);
  }

  function onWordKey(e: KeyboardEvent & { currentTarget: HTMLInputElement }, entry: WordEntry): void {
    if (isInputMethodKey(e) || (e.key !== "Enter" && e.key !== ",")) return;
    e.preventDefault();
    takeWords(e.currentTarget, entry);
  }

  async function dropWord(entry: WordEntry, index: number): Promise<void> {
    await setWords(entry, (metadata?.[entry] ?? []).filter((_, i) => i !== index));
    // The button is gone, and would take the focus with it.
    await tick();
    document.getElementById(`details-${entry}`)?.focus();
  }

  // Links

  /** What was asked for, and the answer to it. */
  let known = $state.raw<{ links: HeaderLink[]; texts: string[]; lookup: Lookup } | null>(null);
  /** The links in the text, as one value that changes only when they do. */
  let texts = $state(untrack(() => JSON.stringify(view.textLinks())));
  const headerLinks = $derived(JSON.stringify(metadata?.links ?? []));
  let asked = 0;

  $effect(() => {
    void revision;
    const timer = setTimeout(() => (texts = JSON.stringify(view.textLinks())), LINKS_MS);
    return () => clearTimeout(timer);
  });

  $effect(() => {
    void indexed;
    const at = path;
    const links = JSON.parse(headerLinks) as HeaderLink[];
    const named = JSON.parse(texts) as string[];
    const turn = ++asked;
    if (at === null) {
      known = null;
      return;
    }
    lookUp(at, [...links.map((l) => l.target), ...named])
      .then((lookup) => {
        if (turn === asked) known = lookup && { links, texts: named, lookup };
      })
      .catch((error: unknown) => console.error("lexi: the links could not be looked up", error));
  });

  const links = $derived.by((): FileLinks | null =>
    path !== null && known?.lookup.isText ? linksOf(path, known.links, known.texts, known.lookup) : null,
  );
  /** The groups that show all their files. */
  let whole: ReadonlySet<string> = $state.raw(new Set<string>());

  function open(e: MouseEvent, file: ProjectFile): void {
    onopen(file.path, e.ctrlKey || e.metaKey);
  }

  function dropOwn(targets: readonly string[], kind: string | null): Promise<boolean> {
    return change(() => view.changeMetadata((ed, now) => ed.removeLinks([...targets], kind ?? undefined, now)));
  }

  async function dropLink({ file, kind, own, other }: LinkRow): Promise<void> {
    // If both files have it, it goes from both.
    if (own.length > 0 && !(await dropOwn(own, kind))) return;
    if (other && path !== null) onremove(file.path, path, kind);
    findField?.focus();
  }

  async function dropLost({ target, kind }: LostRow): Promise<void> {
    if (await dropOwn([target], kind)) findField?.focus();
  }

  // Linking to an entry

  let findField: HTMLInputElement | undefined = $state();
  let query = $state("");
  let found: FoundEntry[] = $state.raw([]);
  /** What was typed when these were found. */
  let foundFor = "";
  let current = $state(0);
  let searches = 0;

  /** The entries that the header has already, without a kind. */
  const assigned = $derived(
    new Set((links?.to ?? []).flatMap((g) => g.rows.filter((r) => r.own.length > 0 && r.kind === null).map((r) => r.file.path))),
  );

  async function search(): Promise<void> {
    const turn = ++searches;
    if (query.trim() === "") {
      found = [];
      return;
    }
    const wanted = query;
    const entries = await findEntries(wanted).catch((error: unknown) => {
      console.error("lexi: the entries could not be searched", error);
      return [];
    });
    if (turn !== searches) return;
    foundFor = wanted;
    found = entries.filter((e) => e.file.path !== path);
    current = 0;
  }

  function endSearch(): void {
    searches++;
    found = [];
  }

  async function pick(entry: FoundEntry): Promise<void> {
    endSearch();
    query = "";
    findField?.focus();
    const { target } = entry;
    if (assigned.has(entry.file.path)) return;
    if (target === null) {
      message = `Lexi cannot link to ${entry.file.name}, because its name or that of a folder it is in has a character that links cannot have.`;
      return;
    }
    await change(() => view.changeMetadata((ed, now) => ed.addLink(target, now)));
  }

  function onFindKey(e: KeyboardEvent): void {
    if (isInputMethodKey(e)) return;
    // What was found for other words is not what the user means.
    const entry = foundFor === query ? found[current] : undefined;
    if (e.key === "Escape" && found.length > 0) endSearch();
    else if (e.key === "Enter" && found.length > 0) {
      if (entry) void pick(entry);
    }
    else if ((e.key === "ArrowDown" || e.key === "ArrowUp") && found.length > 0) {
      current = (current + (e.key === "ArrowDown" ? 1 : found.length - 1)) % found.length;
    } else return;
    e.preventDefault();
  }
</script>

{#snippet words(entry: WordEntry, label: string, hint: string)}
  <div class="part">
    <label for={`details-${entry}`}>{label}</label>
    {#if metadata && metadata[entry].length > 0}
      <ul class="words" aria-label={label}>
        {#each metadata[entry] as word, i (i)}
          <li>
            {word}
            <button
              type="button"
              class="drop"
              aria-label={`Remove ${word}`}
              title="Remove"
              disabled={!isUsable(entry)}
              onclick={() => dropWord(entry, i)}>×</button
            >
          </li>
        {/each}
      </ul>
    {/if}
    <input
      id={`details-${entry}`}
      type="text"
      placeholder={hint}
      autocomplete="off"
      disabled={!isUsable(entry)}
      onkeydown={(e) => onWordKey(e, entry)}
      onchange={(e) => takeWords(e.currentTarget, entry)}
    />
  </div>
{/snippet}

{#snippet groups(side: "to" | "from", all: readonly RowGroup[])}
  {#each all as { group, rows } (group)}
    <h4>{GROUP_NAMES[group]}</h4>
    <ul class="links" aria-label={GROUP_NAMES[group]}>
      {#each whole.has(`${side} ${group}`) ? rows : rows.slice(0, SHOWN) as row (`${row.file.path}\n${row.kind ?? ""}`)}
        <li>
          {#if isShowable(row.file)}
            <button
              type="button"
              class="name"
              title={`Open ${row.file.path}. With Ctrl, in the other half of the window`}
              onclick={(e) => open(e, row.file)}>{row.file.name}</button
            >
          {:else}
            <span class="name" title={row.file.path}>{row.file.name}</span>
          {/if}
          {#if row.kind !== null}<span class="note">{row.kind}</span>{/if}
          {#if isAssigned(row)}
            <button
              type="button"
              class="drop"
              aria-label={`Remove the link ${side === "to" ? "to" : "from"} ${row.file.name}`}
              title="Remove the link"
              disabled={row.own.length > 0 && !isUsable("links")}
              onclick={() => dropLink(row)}>×</button
            >
          {:else}
            <span class="note">in the text</span>
          {/if}
        </li>
      {/each}
    </ul>
    {#if rows.length > SHOWN && !whole.has(`${side} ${group}`)}
      <button type="button" class="more" onclick={() => (whole = new Set([...whole, `${side} ${group}`]))}>
        Show all {rows.length}
      </button>
    {/if}
  {/each}
{/snippet}

<section
  class="details"
  aria-label="Details"
  data-file-panel
  data-types-on
  data-composing={composing ? "" : undefined}
  oncompositionstart={() => (composing = true)}
  oncompositionupdate={() => (composing = true)}
  oncompositionend={() => (composing = false)}
  onfocusout={() => (composing = false)}
>
  <!-- Always there, so that screen readers notice when something comes in. -->
  <div class="messages" role="status">
    {#if metadata?.problem}
      <p>
        The details cannot be read or changed, because the header at the top of this file
        {metadata.problem === "invalid" ? "is not valid YAML" : "is not a plain list of entries"}. The text can still be
        edited, and the header stays as it is.
      </p>
    {/if}
    {#each unusable as entry (entry)}
      <p>Lexi cannot change the {entry} in this file's header, because of the form it is written in. It stays as it is.</p>
    {/each}
    {#if message}<p class="error">{message}</p>{/if}
  </div>

  <div class="part">
    <label for="details-abstract">Abstract</label>
    <textarea
      id="details-abstract"
      rows="3"
      disabled={!isUsable("abstract")}
      bind:this={abstract}
      oninput={onAbstractInput}
      oncompositionend={takeSoon}
      onchange={takeAbstract}
      onblur={takeAbstract}
    ></textarea>
  </div>

  {@render words("tags", "Tags", "Add a tag")}
  {#if known?.lookup.isEntry}{@render words("keywords", "Keywords", "Add a word that leads here")}{/if}

  {#if links}
    <div class="part">
      <h3>Links to</h3>
      <div class="find">
        <input
          type="text"
          role="combobox"
          aria-label="Link to an entry of the Compendium"
          aria-expanded={found.length > 0}
          aria-controls="details-found"
          aria-autocomplete="list"
          aria-activedescendant={found.length > 0 ? `details-found-${current}` : undefined}
          placeholder="Add a character, place or other entry"
          autocomplete="off"
          disabled={!isUsable("links")}
          bind:this={findField}
          bind:value={query}
          oninput={search}
          onkeydown={onFindKey}
          onblur={endSearch}
        />
        <ul id="details-found" role="listbox" aria-label="Entries" hidden={found.length === 0}>
          {#each found as entry, i (entry.file.path)}
            <!-- The keys are those of the field. Pressing the mouse there would take the focus from it. -->
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <li
              id={`details-found-${i}`}
              role="option"
              aria-selected={i === current}
              onmousedown={(e) => e.preventDefault()}
              onclick={() => pick(entry)}
            >
              <span>{entry.file.name}</span>
              <span class="note">
                {entry.by !== null ? `${entry.by} · ` : ""}{GROUP_NAMES[entry.file.group]}{assigned.has(entry.file.path) ? " · linked" : ""}
              </span>
            </li>
          {/each}
        </ul>
      </div>
      {@render groups("to", links.to)}
      {#if links.lost.length > 0}
        <h4>Not found</h4>
        <ul class="links" aria-label="Not found">
          {#each links.lost as row (`${row.target}\n${row.kind ?? ""}`)}
            <li>
              <span class="name">{row.target}</span>
              {#if row.kind !== null}<span class="note">{row.kind}</span>{/if}
              <span class="note">{row.unclear ? "several files fit" : row.own ? "no such file" : "in the text"}</span>
              {#if row.own}
                <button
                  type="button"
                  class="drop"
                  aria-label={`Remove the link to ${row.target}`}
                  title="Remove the link"
                  disabled={!isUsable("links")}
                  onclick={() => dropLost(row)}>×</button
                >
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    </div>
    <div class="part">
      <h3>Linked from</h3>
      {@render groups("from", links.from)}
      {#if links.from.length === 0}<p class="none">No other file links here.</p>{/if}
    </div>
  {/if}
</section>

<style>
  /* A drawing layer of its own, as for the style panel. */
  .details {
    will-change: transform;
  }

  .part {
    margin-bottom: 0.9rem;
  }

  label,
  h3 {
    display: block;
    font-size: 0.9rem;
    font-weight: 600;
    margin: 0 0 0.3rem;
  }

  h4 {
    font-size: 0.8rem;
    font-weight: 600;
    color: var(--muted);
    margin: 0.6rem 0 0.2rem;
  }

  input,
  textarea {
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

  textarea {
    display: block;
    resize: none;
    overflow: hidden;
    line-height: 1.4;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    font-size: 0.85rem;
  }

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

  .links li {
    display: flex;
    align-items: baseline;
    gap: 0.4rem;
    min-height: 1.5rem;
  }

  .name {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
    text-align: left;
  }

  .note {
    color: var(--muted);
    font-size: 0.8rem;
  }

  button {
    font: inherit;
    padding: 0;
    border: 0;
    border-radius: 4px;
    background: none;
    color: inherit;
    cursor: pointer;
  }

  button.name:hover,
  .more:hover {
    text-decoration: underline;
  }

  .more {
    font-size: 0.8rem;
    color: var(--muted);
  }

  .drop {
    flex: none;
    width: 1.4rem;
    color: var(--muted);
  }

  .drop:hover:not(:disabled) {
    color: var(--text);
  }

  .find {
    position: relative;
  }

  .find ul {
    position: absolute;
    z-index: 1;
    inset-inline: 0;
    top: calc(100% + 2px);
    padding: 0.2rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--paper);
    box-shadow: 0 4px 12px rgb(0 0 0 / 20%);
  }

  .find li {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 0 0.5rem;
    padding: 0.25rem 0.4rem;
    border-radius: 4px;
    cursor: pointer;
  }

  .find li[aria-selected="true"] {
    background: var(--chrome);
  }

  [hidden] {
    display: none;
  }

  .none {
    margin: 0;
    font-size: 0.85rem;
    color: var(--muted);
  }

  :disabled {
    opacity: 0.5;
    cursor: default;
  }

  .messages p {
    margin: 0 0 0.6rem;
    font-size: 0.85rem;
    color: var(--muted);
  }

  .messages .error {
    color: #b3261e;
  }

  :global([data-theme="dark"]) .messages .error {
    color: #f2b8b5;
  }
</style>
