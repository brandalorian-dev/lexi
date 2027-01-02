<script lang="ts">
  // The page of an entry of the Compendium: its profile (profile.ts), and the text of its file
  // as notes at the end. It only shows; the form in the Information pane changes it.
  import { untrack } from "svelte";
  import { FORM_NAMES } from "./card";
  import { isShowable, linksOf, type FileLinks, type Lookup, type ProjectFile } from "./details";
  import type { DetailedDocument } from "./editor/document";
  import { BLOCK_ATTR, LINK_ATTR, renderBlock } from "./editor/render";
  import type { BlockData, HeaderLink, MetadataData } from "./engine";
  import { placeIn } from "./links";
  import { historyOf, timesText } from "./moments";
  import { isCurrent, PRIMARY } from "./names";
  import { hasNotes, profileOf, type ProfileField } from "./profile";

  interface Props {
    document: DetailedDocument;
    path: string;
    /** What the project calls it. */
    name: string;
    /** Goes up when something in the index has changed. */
    indexed: number;
    /** In percent, as for texts. */
    zoom: number;
    moments: readonly string[];
    lookUp: (path: string, targets: readonly string[]) => Promise<Lookup | null>;
    /** `place` is a heading, such as `#Youth`, or empty. */
    onopen: (path: string, across: boolean, place: string) => void;
    /** Goes to the form. */
    onedit: () => void;
    /** Goes to the text of the file. */
    onnotes: () => void;
  }

  let { document: shown, path, name, indexed, zoom, moments, lookUp, onopen, onedit, onnotes }: Props = $props();

  interface About {
    readonly metadata: MetadataData | null;
    /** Null until the rest shows. */
    readonly blocks: readonly BlockData[] | null;
    readonly texts: readonly string[];
  }
  const look = (isFirst = false): About => ({ metadata: shown.metadata, blocks: isFirst ? null : shown.textBlocks(), texts: shown.textLinks() });
  let about: About = $state.raw(untrack(() => look(true)));
  $effect(() => {
    about = untrack(() => look(true));
    // Notes can be as long as a chapter. What is above them does not wait until they are drawn.
    let later: ReturnType<typeof setTimeout> | undefined;
    const frame = requestAnimationFrame(() => (later = setTimeout(() => (about = look()))));
    const stop = shown.watch(() => (about = look()));
    return () => {
      cancelAnimationFrame(frame);
      clearTimeout(later);
      stop();
    };
  });

  const metadata = $derived(about.metadata);
  /** What is looked up, as one value that changes only when it does. */
  const wanted = $derived(JSON.stringify([metadata?.links ?? [], about.texts]));
  let known = $state.raw<{ readonly links: readonly HeaderLink[]; readonly texts: readonly string[]; readonly lookup: Lookup } | null>(null);
  $effect(() => {
    void indexed;
    const at = path;
    const [links, texts] = JSON.parse(wanted) as [HeaderLink[], string[]];
    let isOver = false;
    lookUp(at, [...links.map((l) => l.target), ...texts])
      .then((lookup) => {
        if (!isOver) known = lookup && { links, texts, lookup };
      })
      .catch((error: unknown) => console.error("lexi: the profile could not be looked up", error));
    return () => (isOver = true);
  });

  const form = $derived(known?.lookup.form?.key ?? null);
  const links = $derived.by((): FileLinks | null => (known ? linksOf(path, known.links, known.texts, known.lookup) : null));
  const relations = $derived(links?.relations ?? []);
  const names = $derived(metadata?.names ?? []);
  /** Those that hold now. The name of the file, if it is of no kind or the primary one, only says again what stands above. */
  const current = $derived(names.filter((n) => isCurrent(n) && (n.name !== null || (n.kind !== null && n.kind.toLowerCase() !== PRIMARY))));
  const showsNames = $derived(current.some((n) => (n.name ?? name) !== name));
  const parts = $derived(form === null ? [] : profileOf(form, metadata?.fields ?? []));
  const past = $derived(
    historyOf(metadata?.history ?? [], names.filter((n) => n.until), relations.filter((r) => r.times.until !== null), moments),
  );
  const lasting = $derived(relations.filter((r) => r.times.until === null));
  const words = $derived(
    (
      [
        ["Keywords", metadata?.keywords ?? []],
        ["Tags", metadata?.tags ?? []],
      ] as const
    ).filter(([, all]) => all.length > 0),
  );
  const isWritten = $derived(about.blocks !== null && hasNotes(about.blocks));
  const isEmpty = $derived(
    form !== null && about.blocks !== null && !metadata?.summary && !showsNames && parts.length + past.length + lasting.length + words.length === 0 && !isWritten,
  );

  const capital = (text: string): string => text.charAt(0).toUpperCase() + text.slice(1);

  /** The files that the links in the notes lead to, by the names in these. */
  const leads = $derived.by(() => {
    const all = new Map<string, string>();
    for (const [i, text] of (known?.texts ?? []).entries()) {
      const to = known?.lookup.targets[(known?.links.length ?? 0) + i];
      if (to?.leads === "to" && isShowable(to.file)) all.set(text, to.file.path);
    }
    return all;
  });

  /** Draws the notes as the page of a text does. */
  function draw(element: HTMLElement): void {
    const blocks = (about.blocks ?? []).map((block) => {
      const drawn = renderBlock(document, block);
      drawn.removeAttribute(BLOCK_ATTR);
      return drawn;
    });
    for (const block of blocks) {
      for (const link of block.querySelectorAll<HTMLElement>(`.link:not(.web)[${LINK_ATTR}]`)) {
        const target = link.getAttribute(LINK_ATTR) ?? "";
        const place = placeIn(target);
        const name = target.slice(0, target.length - place.length).trim();
        // One without a name is a place in this file.
        const to = name === "" ? path : leads.get(name);
        if (to === undefined) continue;
        link.setAttribute("role", "link");
        link.tabIndex = 0;
        link.onclick = (e) => onopen(to, e.ctrlKey || e.metaKey, place);
        link.onkeydown = (e) => {
          if (e.key === "Enter") onopen(to, e.ctrlKey || e.metaKey, place);
        };
      }
    }
    element.replaceChildren(...blocks);
  }
</script>

{#snippet file(to: ProjectFile)}
  {#if isShowable(to)}
    <button type="button" class="file" title={`Open ${to.path}. With Ctrl, in the other half of the window`} onclick={(e) => onopen(to.path, e.ctrlKey || e.metaKey, "")}
      >{to.name}</button
    >
  {:else}
    {to.name}
  {/if}
{/snippet}

{#snippet body({ text, lines }: ProfileField)}
  {#if lines}
    <ul>
      {#each lines as line, i (i)}<li>{line}</li>{/each}
    </ul>
  {:else}
    <p class="text">{text ?? "Not plain text, so Lexi cannot show it."}</p>
  {/if}
{/snippet}

{#snippet list(fields: readonly ProfileField[])}
  {const plain = $derived(fields.filter((f) => f.isPlain))}
  {const short = $derived(fields.filter((f) => !f.isPlain && !f.long && !f.lines))}
  {const long = $derived(fields.filter((f) => !f.isPlain && (f.long || f.lines)))}
  {#each plain as field (field.name)}{@render body(field)}{/each}
  {#if short.length > 0}
    <dl>
      {#each short as { name, text } (name)}
        <dt>{name}</dt>
        <dd>{text ?? "Not plain text, so Lexi cannot show it."}</dd>
      {/each}
    </dl>
  {/if}
  {#each long as field (field.name)}
    <h4>{field.name}</h4>
    {@render body(field)}
  {/each}
{/snippet}

<div class="bar">
  <button type="button" onclick={onedit}>Edit the details</button>
  <button type="button" title="The text of the file, for anything that has no field" onclick={onnotes}>{isWritten || about.blocks === null ? "Edit the notes" : "Write notes"}</button>
</div>
<article style:--zoom={zoom / 100}>
  <h1>{name}</h1>
  {#if form}<p class="type">{FORM_NAMES[form]}</p>{/if}
  {#if metadata?.problem}
    <p class="muted">The header at the top of this file cannot be read, so Lexi can show only its text.</p>
  {/if}
  {#if metadata?.summary}<p class="text summary">{metadata.summary}</p>{/if}
  {#if isEmpty}<p class="muted">Nothing is filled in yet. What you fill in under Details shows here.</p>{/if}

  {#if showsNames}
    <section aria-label="Names">
      <h2>Names</h2>
      <dl>
        {#each current as n, i (i)}
          <dt>{capital(n.kind ?? "name")}</dt>
          <dd>{n.name ?? name}{#if n.after}<span class="muted"> ({timesText(n)})</span>{/if}</dd>
        {/each}
      </dl>
    </section>
  {/if}

  {#each parts as part (part.name)}
    <section aria-label={part.name}>
      {#if part.inner}<h3>{part.name}</h3>{:else}<h2>{part.name}</h2>{/if}
      {@render list(part.fields)}
      {#each part.groups as group, i (i)}
        <h4>{group.title}</h4>
        {@render list(group.fields)}
      {/each}
    </section>
  {/each}

  {#if lasting.length > 0}
    <section aria-label="Relationships">
      <h2>Relationships</h2>
      <ul class="relations">
        {#each lasting as row, i (i)}
          <li>
            {capital(row.label)} {@render file(row.file)}{#if row.note}<span class="muted">: {row.note}</span>{/if}
            {#if timesText(row.times)}<span class="muted">({timesText(row.times)})</span>{/if}
          </li>
        {/each}
      </ul>
    </section>
  {/if}

  {#if past.length > 0}
    <section aria-label="History">
      <h2>History</h2>
      {#each past as row (row.until.toLowerCase())}
        <h3>Until {row.until}</h3>
        {#if row.note}<p class="text">{row.note}</p>{/if}
        <dl>
          {#each row.fields as field, i (i)}
            <dt>{field.name}</dt>
            <dd class="text">{field.value === null ? "Not plain text, so Lexi cannot show it." : field.value || "Nothing yet"}</dd>
          {/each}
          {#each row.names as n, i (i)}
            <dt>{capital(n.kind ?? "name")}</dt>
            <dd>{n.name ?? name}</dd>
          {/each}
          {#each row.relations as r, i (i)}
            <dt>{capital(r.label)}</dt>
            <dd>{@render file(r.file)}{#if r.note}<span class="muted">: {r.note}</span>{/if}</dd>
          {/each}
        </dl>
      {/each}
    </section>
  {/if}

  {#if words.length > 0}
    <section aria-label="Keywords and tags">
      <h2>{words.map(([label]) => label).join(" and ").replace("and Tags", "and tags")}</h2>
      {#each words as [label, all] (label)}
        <p>{#if words.length > 1}<span class="muted">{label}: </span>{/if}{all.join(", ")}</p>
      {/each}
    </section>
  {/if}

  {#if isWritten}
    <section aria-label="Notes">
      <h2>Notes</h2>
      <div class="notes" {@attach draw}></div>
    </section>
  {/if}
</article>

<style>
  .bar {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 0.4rem;
  }

  .bar button {
    font: inherit;
    font-size: 0.85rem;
    padding: 0.2rem 0.6rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--chrome);
    color: inherit;
    cursor: pointer;
  }

  article {
    max-width: calc(6.5in * var(--zoom));
    margin: 0 auto;
    font-family: Georgia, Gelasio, serif;
    font-size: calc(12pt * var(--zoom));
    line-height: 1.45;
    color: var(--ink);
    overflow-wrap: anywhere;
  }

  :is(h1, h2, h3, h4, p, ul, dl) {
    margin: 0;
  }

  h1 {
    font-size: 1.9em;
    font-weight: normal;
    line-height: 1.2;
  }

  .type {
    color: var(--muted);
  }

  .summary {
    margin-top: 0.8em;
    font-style: italic;
  }

  h2 {
    margin: 1.4em 0 0.4em;
    padding-bottom: 0.15em;
    border-bottom: 1px solid var(--border);
    font-size: 1.25em;
    font-weight: normal;
  }

  h3 {
    margin: 0.9em 0 0.3em;
    font-size: 1.05em;
  }

  h4 {
    margin: 0.7em 0 0.15em;
    font-size: 1em;
    font-weight: normal;
    font-style: italic;
  }

  .text {
    white-space: pre-line;
  }

  .muted {
    color: var(--muted);
  }

  h1 ~ .muted {
    margin-top: 0.8em;
  }

  dl {
    display: grid;
    grid-template-columns: minmax(6em, 11em) 1fr;
    gap: 0.2em 1em;
  }

  dt {
    color: var(--muted);
  }

  dd {
    margin: 0;
  }

  ul {
    padding-left: 1.2em;
  }

  .file {
    font: inherit;
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent);
    cursor: pointer;
  }

  .file:hover {
    text-decoration: underline;
  }

  /* The notes, much as on the page of a text (Editor.svelte), with headings below those here. */
  .notes :global(.block) {
    margin: 0 0 0.5em;
    white-space: pre-wrap;
  }

  .notes :global(:is(h1, h2).block) {
    font-size: 1.05em;
    font-weight: bold;
  }

  .notes :global(:is(h3, h4, h5, h6).block) {
    font-size: 1em;
    font-weight: normal;
    font-style: italic;
  }

  .notes :global(blockquote.block) {
    margin-inline: 2em;
  }

  .notes :global(.sceneBreak) {
    text-align: center;
  }

  .notes :global(.sceneBreak)::after {
    content: "*   *   *";
  }

  .notes :global(pre.raw) {
    font-family: ui-monospace, monospace;
    font-size: 0.85em;
    color: var(--muted);
    background: var(--chrome);
    padding: 0.3em 0.5em;
  }

  .notes :global(.b) {
    font-weight: bold;
  }

  .notes :global(.i) {
    font-style: italic;
  }

  .notes :global(.u) {
    text-decoration: underline;
  }

  .notes :global(.s) {
    text-decoration: line-through;
  }

  .notes :global(.u.s) {
    text-decoration: underline line-through;
  }

  .notes :global(.link) {
    color: var(--accent);
  }

  .notes :global(.link[role="link"]) {
    cursor: pointer;
  }
</style>
