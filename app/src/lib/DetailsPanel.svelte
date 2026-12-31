<script lang="ts">
  // What a file says about itself (M4_PLAN sections 3.5 and 3.6, ADR-0018): its abstract,
  // tags and links, and for an entry of the Compendium the form with its names, fields,
  // keywords and relationships. Every change is one undo step and is
  // saved with the file. App.svelte makes another one of these for each document.
  import { tick, untrack } from "svelte";
  import {
    ALWAYS,
    EARLIER,
    fieldsAt,
    historyOf,
    holdsAt,
    pastText,
    placeOf,
    sameTimes,
    timesText,
    type Times,
  } from "./moments";
  import {
    bondOf,
    bondTexts,
    GROUP_NAMES,
    isAssigned,
    isInputMethodKey,
    isRepeated,
    isShowable,
    linksOf,
    otherSide,
    wordsIn,
    type Bond,
    type EntryType,
    type FileLinks,
    type FoundEntry,
    type LinkChange,
    type LinkRow,
    type LostRow,
    type Lookup,
    type ProjectFile,
    type RelationRow,
    type RowGroup,
  } from "./details";
  import { lineOf, type CardData } from "./card";
  import { unlinked, type MentionLook } from "./keywords";
  import type { DetailedDocument } from "./editor/document";
  import type { HeaderLink, MetadataData } from "./engine";
  import "./details.css";
  import EntryField from "./EntryField.svelte";
  import FormPart from "./FormPart.svelte";
  import GrowingField from "./GrowingField.svelte";
  import HistoryPart from "./HistoryPart.svelte";
  import { rowsOf, type NameRow, type NewNameKind } from "./names";
  import NamesPart from "./NamesPart.svelte";
  import { setPanelIds } from "./panelIds";
  import type { NameOutcome } from "./projects";
  import type { RankChange } from "./renaming";
  import RelationsPart from "./RelationsPart.svelte";

  interface Props {
    document: DetailedDocument;
    /** What the ids in it start with. */
    ids?: string;
    /** The place of the file in the open project, if it is in it. */
    path: string | null;
    /** What the project calls it. The index says so too, but only a moment after a rename. */
    called: string | null;
    /** Goes up when something in the index has changed. */
    indexed: number;
    lookUp: (path: string, targets: readonly string[]) => Promise<Lookup | null>;
    /** Finds entries of these types, or of all if there are none. */
    findEntries: (query: string, types: readonly EntryType[]) => Promise<FoundEntry[]>;
    readCards: (paths: readonly string[]) => Promise<CardData[]>;
    /** What the text of a file mentions, and which files mention it. */
    lookAtMentions: (path: string) => Promise<MentionLook | null>;
    /** When a scene with these tags takes place, or null for now. */
    momentOf: (path: string, tags: readonly string[]) => string | null;
    onopen: (path: string, across: boolean) => void;
    /**
     * Changes the links of one kind and time to the file at `to`, in the header of the file at
     * `from`.
     */
    onlinks: (from: string, to: string, bond: Bond, change: LinkChange) => void;
    /** Adds a kind of relationship to the project. Returns why it could not, if so. */
    onkind: (name: string, other: string | null) => Promise<string | null>;
    /** Adds a kind of name for entries like the one at `path`. Returns why it could not, if so. */
    onnamekind: (path: string, kind: NewNameKind) => Promise<string | null>;
    /** Asks what becomes of the links when names change, and does it. */
    onnamechange: (path: string, before: readonly NameRow[], next: readonly NameRow[]) => Promise<NameOutcome>;
    /** The same for a rank of an organization, about the characters that have it. */
    onrankchange: (path: string, change: RankChange) => Promise<NameOutcome>;
    /** Gives the file one of the names, which are as in `names` then. Returns why it could not, or false if the user cancelled. */
    onrename: (path: string, name: string, names: readonly NameRow[]) => Promise<string | false | null>;
    /** The moments of the project, in the order of the story. */
    moments: readonly string[];
    /** Adds one to them. Returns why it could not, if so. */
    onmoment: (name: string) => Promise<string | false | null>;
  }

  let { document: shown, ids = "details", path, called, indexed, lookUp, findEntries, readCards, lookAtMentions, momentOf, onopen, onlinks, onkind, onnamekind, onnamechange, onrankchange, onrename, moments, onmoment }: Props = $props();

  // svelte-ignore state_referenced_locally
  const id = setPanelIds(ids);
  let panel: HTMLElement | undefined = $state();

  // svelte-ignore state_referenced_locally
  let about: { metadata: MetadataData | null; revision: number } = $state.raw({ metadata: shown.metadata, revision: shown.revision });
  $effect(() => {
    const look = (): void => {
      const { metadata, revision } = shown;
      about = { metadata, revision };
    };
    look();
    return panel && shown.watch(look, panel);
  });
  const metadata = $derived(about.metadata);
  /** Goes up with each change of the document. */
  const revision = $derived(about.revision);
  /** When a scene takes place, or null for now. */
  const moment = $derived(path === null ? null : momentOf(path, metadata?.tags ?? []));

  type WordEntry = "tags" | "keywords";

  /** How long after a change the links in the text are looked at. */
  const LINKS_MS = 300;
  /** How long after a change in the project the mentions are looked up again. */
  const MENTIONS_MS = 200;
  /**
   * The links are looked up again so long after something changed in the project. Moving a
   * folder tells it twice, and what the user has done shows first (M3_PLAN 5.3).
   */
  const AGAIN_MS = 100;

  /** Looks at once, or a little later if it is only to see whether something has changed. */
  function lookSoon(isAgain: boolean, look: () => void): () => void {
    if (!isAgain) look();
    const timer = isAgain ? setTimeout(look, AGAIN_MS) : undefined;
    return () => clearTimeout(timer);
  }
  /** So many files of a group show at first. A character can be in hundreds of scenes. */
  const SHOWN = 20;
  const ENTRIES = ["abstract", "tags", "keywords", "names", "links", "fields", "history"];

  const locked = $derived(!metadata || metadata.problem !== null);
  const isUsable = (entry: string): boolean => !locked && !metadata?.unusable.includes(entry);
  const unusable = $derived((metadata?.unusable ?? []).filter((entry) => ENTRIES.includes(entry)));

  let message = $state("");
  /** An input method is writing in one of the fields. */
  let composing = $state(false);
  /** Runs a change once an input method in the page is done. */
  async function change(run: () => string | null): Promise<boolean> {
    // Waits only if it must: DocumentFile counts on the value being there at once.
    if (shown.composing) await shown.finishComposition();
    message = run() ?? "";
    return message === "";
  }

  /** The links that were asked for, and the answer to it. */
  let known = $state.raw<{ links: HeaderLink[]; texts: string[]; lookup: Lookup } | null>(null);

  // The form of an entry

  const form = $derived(known?.lookup.form ?? null);
  const file = $derived(called ?? known?.lookup.name ?? "");

  function setNames(rows: readonly NameRow[]): Promise<boolean> {
    const from = Int32Array.from(rows, (r) => r.from);
    const texts = rows.flatMap((r) => [r.name, r.kind, r.after, r.until, r.underline].map((text) => text ?? ""));
    return change(() => shown.changeMetadata((ed, now) => ed.setNames(from, texts, now)));
  }

  // History

  /** The moment as of which the entry shows; it starts with now. */
  let chosen: string | null = $state(null);
  const at = $derived(chosen !== null && placeOf(chosen, moments) !== null ? chosen : null);
  const names = $derived(rowsOf(metadata?.names ?? []));
  const history = $derived(metadata?.history ?? []);
  const fields = $derived(at === null ? (metadata?.fields ?? []) : fieldsAt(metadata?.fields ?? [], history, at, moments));

  function setField(name: string, text: string): Promise<boolean> {
    if (at === null) return change(() => shown.changeMetadata((ed, now) => ed.setField(name, text, now)));
    const past = pastText(name, text, metadata?.fields ?? [], history, at, moments);
    return setPast(at, name, past);
  }

  function setPast(until: string, field: string, text: string | null): Promise<boolean> {
    return change(() => shown.changeMetadata((ed, now) => ed.setPast(until, field, text ?? undefined, now)));
  }

  async function addMoment(name: string): Promise<boolean> {
    const error = await onmoment(name);
    message = error || "";
    return error === null;
  }

  /** Says when a name holds, or takes it away. */
  function setNameTimes(row: NameRow, times: Times | null): void {
    void setNames(names.flatMap((n) => (n.from !== row.from ? [n] : times === null ? [] : [{ ...n, ...times }])));
  }

  /** Says what went wrong with a question about names. */
  function told(outcome: NameOutcome): NameOutcome {
    message = typeof outcome === "object" && "error" in outcome ? outcome.error : "";
    return outcome;
  }

  async function changeRank(change: RankChange): Promise<boolean | null> {
    if (path === null) return null;
    const outcome = told(await onrankchange(path, change));
    return outcome === "unasked" ? null : outcome === "done";
  }

  async function rename(name: string, rows: readonly NameRow[]): Promise<boolean> {
    if (path === null) return false;
    const error = await onrename(path, name, rows);
    message = error || "";
    return error === null;
  }

  async function addNameKind(kind: NewNameKind): Promise<boolean> {
    if (path === null) return false;
    message = (await onnamekind(path, kind)) ?? "";
    if (message !== "") return false;
    kindsAdded++;
    return true;
  }

  // Tags and keywords

  function setWords(entry: WordEntry, words: string[]): Promise<boolean> {
    return change(() => shown.changeMetadata((ed, now) => ed.setWords(entry, words, now)));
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
    document.getElementById(id(entry))?.focus();
  }

  // Links

  /** The links in the text, as one value that changes only when they do. */
  let texts = $state(untrack(() => JSON.stringify(shown.textLinks())));
  /** The page has not all the headings that one of its type starts with. */
  let lacksHeadings = $state(false);
  const headerLinks = $derived(JSON.stringify(metadata?.links ?? []));
  let asked = 0;
  /** What was looked up last, apart from where. */
  let askedFor = "";
  /** Goes up when the project has another kind of relationship or name. */
  let kindsAdded = $state(0);

  $effect(() => {
    void revision;
    const timer = setTimeout(() => (texts = JSON.stringify(shown.textLinks())), LINKS_MS);
    // Again once the form is known.
    lacksHeadings = shown.lacksHeadings(form?.headings ?? []);
    return () => clearTimeout(timer);
  });

  $effect(() => {
    void indexed;
    const at = path;
    const links = JSON.parse(headerLinks) as HeaderLink[];
    const named = JSON.parse(texts) as string[];
    const wanted = JSON.stringify([headerLinks, texts, kindsAdded]);
    const isAgain = wanted === askedFor;
    if (at === null) {
      asked++;
      askedFor = "";
      known = null;
      return;
    }
    askedFor = wanted;
    return lookSoon(isAgain, () => {
      const turn = ++asked;
      lookUp(at, [...links.map((l) => l.target), ...named])
        .then((lookup) => {
          if (turn === asked) known = lookup && { links, texts: named, lookup };
        })
        .catch((error: unknown) => console.error("lexi: the links could not be looked up", error));
    });
  });

  const links = $derived.by((): FileLinks | null =>
    path !== null && known?.lookup.isText ? linksOf(path, known.links, known.texts, known.lookup) : null,
  );
  /** The groups that show all their files. */
  let whole: ReadonlySet<string> = $state.raw(new Set<string>());

  // The characters of a scene, as they are when it takes place (docs/profiles/character.md, D18)

  let cards: readonly CardData[] = $state.raw([]);
  /** The files of those that show, as one value that changes only when they do. */
  const characters = $derived.by(() => {
    if (form) return "[]";
    const rows = links?.to.find(({ group }) => group === "characters")?.rows ?? [];
    return JSON.stringify((whole.has("to characters") ? rows : rows.slice(0, SHOWN)).map((r) => r.file.path));
  });
  /** Whose cards were read last. */
  let cardsFor = "";
  const lines = $derived(new Map(cards.map((card) => [card.file.path, lineOf(card, moment, moments)])));

  $effect(() => {
    void indexed;
    const paths = JSON.parse(characters) as string[];
    const isAgain = characters === cardsFor;
    cardsFor = characters;
    let isOver = false;
    const stop = lookSoon(isAgain, () => {
      (paths.length === 0 ? Promise.resolve([]) : readCards(paths))
        .then((read) => {
          if (!isOver) cards = read;
        })
        .catch((error: unknown) => console.error("lexi: the characters could not be read", error));
    });
    return () => {
      isOver = true;
      stop();
    };
  });

  // Mentions, as in the files on disk: autosave follows soon

  let mentions: MentionLook | null = $state.raw(null);
  const mentioned = $derived(mentions && links ? unlinked(mentions, links) : null);

  $effect(() => {
    void indexed;
    const at = path;
    let isOver = false;
    const look = async (): Promise<void> => {
      const found = at === null ? null : await lookAtMentions(at);
      if (!isOver) mentions = found;
    };
    // The rest shows first.
    const timer = setTimeout(
      () => void look().catch((error: unknown) => console.error("lexi: the mentions could not be looked up", error)),
      MENTIONS_MS,
    );
    return () => {
      isOver = true;
      clearTimeout(timer);
    };
  });

  function open(e: MouseEvent, file: ProjectFile): void {
    onopen(file.path, e.ctrlKey || e.metaKey);
  }

  function changeOwn(targets: readonly string[], bond: Bond, into: Bond | null): Promise<boolean> {
    return change(() =>
      shown.changeMetadata((ed, now) => ed.changeLinks([...targets], bondTexts(bond), into ? bondTexts(into) : undefined, now)),
    );
  }

  let linkField: EntryField | undefined = $state();
  let relationField: EntryField | undefined = $state();

  async function dropLink({ file, own, times, other, otherTimes }: LinkRow): Promise<void> {
    // If both files have it, it goes from both.
    for (const t of times) if (!(await changeOwn(own, bondOf(null, t), null))) return;
    if (other && path !== null) for (const t of otherTimes) onlinks(file.path, path, bondOf(null, t), { into: null });
    linkField?.focus();
  }

  async function dropLost({ target, kind, times }: LostRow): Promise<void> {
    if (await changeOwn([target], bondOf(kind, times), null)) linkField?.focus();
  }

  /** The entries that the header has already, without a kind. */
  const assigned = $derived(
    new Set((links?.to ?? []).flatMap((g) => g.rows.filter((r) => r.own.length > 0).map((r) => r.file.path))),
  );

  async function link(entry: FoundEntry, kind: string | null): Promise<void> {
    const { target, file } = entry;
    const is = (r: RelationRow): boolean => r.file.path === file.path && r.label === kind && sameTimes(r.times, ALWAYS);
    if (kind === null ? assigned.has(file.path) : links?.relations.some(is)) return;
    if (target === null) {
      message = `Lexi cannot link to ${file.name}, because its name or that of a folder it is in has a character that links cannot have.`;
      return;
    }
    await change(() => shown.changeMetadata((ed, now) => ed.addLink(target, kind ?? undefined, now)));
  }

  // Relationships

  const relationships = $derived(known?.lookup.relationships ?? []);

  const relations = $derived(links?.relations ?? []);
  const past = $derived(form ? historyOf(history, names.filter((n) => n.until), relations.filter((r) => r.times.until !== null), moments) : []);

  /**
   * Gives it another kind, lets it hold at other times, or takes it away, in whichever file has
   * it, or in both.
   */
  async function relate(row: RelationRow, into: string | null, times: Times = row.times): Promise<void> {
    const bond = bondOf(row.label, row.times);
    if (row.own.length > 0 && !(await changeOwn(row.own, bond, into === null ? null : bondOf(into, times)))) return;
    if (row.other === null || path === null) return;
    // What Lexi does not know keeps what it is called there.
    const other = into === null ? null : into === row.label ? row.other : otherSide(into, relationships, form?.entry ?? null, row.file.entry);
    const there = other === null ? null : bondOf(other, times);
    if (into === null || there !== null) onlinks(row.file.path, path, bondOf(row.other, row.times), { into: there });
  }

  /** Its note, in the file that has the relationship, or in both. */
  async function noteOn(row: RelationRow, note: string): Promise<void> {
    const set = (): string | null =>
      shown.changeMetadata((ed, now) => ed.setNote([...row.own], bondTexts(bondOf(row.label, row.times)), note, now));
    if (row.own.length > 0 && !(await change(set))) return;
    if (row.other !== null && path !== null) onlinks(row.file.path, path, bondOf(row.other, row.times), { note });
  }

  async function addKind(name: string, other: string | null): Promise<boolean> {
    message = (await onkind(name, other)) ?? "";
    if (message !== "") return false;
    kindsAdded++;
    return true;
  }
</script>

{#snippet words(entry: WordEntry, label: string, hint: string)}
  <div class="part">
    <label for={id(entry)}>{label}</label>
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
      id={id(entry)}
      type="text"
      placeholder={hint}
      autocomplete="off"
      disabled={!isUsable(entry)}
      onkeydown={(e) => onWordKey(e, entry)}
      onchange={(e) => takeWords(e.currentTarget, entry)}
    />
  </div>
{/snippet}

{#snippet name(file: ProjectFile)}
  {#if isShowable(file)}
    <button
      type="button"
      class="name"
      title={`Open ${file.path}. With Ctrl, in the other half of the window`}
      onclick={(e) => open(e, file)}>{file.name}</button
    >
  {:else}
    <span class="name" title={file.path}>{file.name}</span>
  {/if}
{/snippet}

{#snippet more(key: string, count: number)}
  {#if count > SHOWN && !whole.has(key)}
    <button type="button" class="more" onclick={() => (whole = new Set([...whole, key]))}>Show all {count}</button>
  {/if}
{/snippet}

{#snippet groups(side: "to" | "from", all: readonly RowGroup[])}
  {#each all as { group, rows } (group)}
    <h4>{GROUP_NAMES[group]}</h4>
    <ul class="links" aria-label={GROUP_NAMES[group]}>
      {#each whole.has(`${side} ${group}`) ? rows : rows.slice(0, SHOWN) as row (row.file.path)}
        <li>
          {@render name(row.file)}
          {#if side === "to" && lines.get(row.file.path)}<span class="note">{lines.get(row.file.path)}</span>{/if}
          {const when = $derived([...row.times, ...row.otherTimes].map(timesText).find((t) => t !== ""))}
          {#if when}<span class="note">{when}</span>{/if}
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
    {@render more(`${side} ${group}`, rows.length)}
  {/each}
{/snippet}

<section
  class="details"
  aria-label="Details"
  bind:this={panel}
  data-file-panel
  data-types-on
  data-composing={composing ? "" : undefined}
  oncompositionstart={() => (composing = true)}
  oncompositionupdate={() => (composing = true)}
  oncompositionend={() => (composing = false)}
  onfocusout={() => (composing = false)}
  onchangecapture={(e) => {
    if (isRepeated(e)) e.stopPropagation();
  }}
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

  {#if form}
    <div class="line as-of">
      <label for={id("as-of")}>As of</label>
      <select id={id("as-of")} value={at ?? ""} onchange={(e) => (chosen = e.currentTarget.value || null)}>
        <option value="">Now</option>
        {#each [EARLIER, ...moments] as moment (moment)}<option value={moment}>{moment}</option>{/each}
      </select>
    </div>
  {/if}
  {#if form && at !== null}
    <p class="note then">
      As it was at {at}. A field that you change here says so until then. Names, relationships and named groups are changed
      under “Now”.
    </p>
    <div class="part names">
      <h3>Names</h3>
      <ul aria-label="Names then">
        {#each names.filter((n) => holdsAt(n, at, moments)) as row (row.from)}
          <li>{row.name ?? file} {#if row.kind}<span class="note">{row.kind}</span>{/if}</li>
        {:else}
          <li>{file}</li>
        {/each}
      </ul>
    </div>
  {:else if form}
    <NamesPart
      {form}
      {file}
      names={metadata?.names ?? []}
      disabled={!isUsable("names")}
      onnames={setNames}
      onasks={async (before, next) => (path === null ? "unasked" : told(await onnamechange(path, before, next)))}
      onrename={rename}
      onkind={addNameKind}
      {moments}
      onmoment={addMoment}
    />
  {/if}
  {#if form}
    <FormPart
      {form}
      {fields}
      disabled={!isUsable(at === null ? "fields" : "history")}
      {at}
      {moments}
      {history}
      onset={setField}
      onkeep={(name, old, until) => setPast(until, name, old)}
      onmoment={addMoment}
      onrename={(name, to) => change(() => shown.changeMetadata((ed, now) => ed.renameField(name, to, now)))}
      ongroup={(field, at, isNew, name, text) =>
        change(() =>
          shown.changeMetadata((ed, now) =>
            isNew ? ed.insertGroup(field, at, name, text, now) : ed.setInGroup(field, at, name, text, now),
          ),
        )}
      onrank={changeRank}
      ondropgroup={(field, at) => change(() => shown.changeMetadata((ed, now) => ed.dropGroup(field, at, now)))}
      onmessage={(text) => (message = text)}
    />
    {#if lacksHeadings}
      <div class="part">
        <button type="button" class="button" onclick={() => void change(() => shown.addHeadings(form.headings))}>
          Add headings to the page
        </button>
        <p class="note">{form.headings.map(([, text]) => text).join(", ")}</p>
      </div>
    {/if}
  {/if}
  {#if links && (form || links.relations.length > 0)}
    <RelationsPart
      rows={form ? relations.filter((r) => holdsAt(r.times, at, moments)) : relations}
      all={relationships}
      entry={form?.entry ?? null}
      {path}
      disabled={!isUsable("links")}
      find={findEntries}
      {name}
      onrelate={relate}
      ontimes={(row, times) => relate(row, row.label, times)}
      past={at !== null}
      {moments}
      onmoment={addMoment}
      onnote={noteOn}
      onadd={(entry, kind) => void link(entry, kind)}
      onkind={addKind}
    />
  {/if}
  {#if past.length > 0}
    <HistoryPart
      rows={past}
      {file}
      {moments}
      disabled={!isUsable("history") || !isUsable("names") || !isUsable("links")}
      {name}
      onshow={(moment) => {
        chosen = moment;
        document.getElementById(id("as-of"))?.focus();
      }}
      ondropfield={(until, field) => void setPast(until, field, null)}
      onnote={(until, note) => void change(() => shown.changeMetadata((ed, now) => ed.setPastNote(until, note, now)))}
      onname={setNameTimes}
      onrelation={(row, times) => void relate(row, times === null ? null : row.label, times ?? undefined)}
      onmoment={addMoment}
    />
  {/if}

  <div class="part">
    <label for={id("abstract")}>Abstract</label>
    <GrowingField
      id={id("abstract")}
      rows={3}
      text={metadata?.summary ?? ""}
      disabled={!isUsable("abstract")}
      ontake={(text) => change(() => shown.changeMetadata((ed, now) => ed.setSummary(text, now)))}
    />
  </div>
  {#if form}{@render words("keywords", "Keywords", "Add a word that leads here")}{/if}
  {@render words("tags", "Tags", "Add a tag")}

  {#if links}
    <div class="part linked">
      <h3>Links to</h3>
      <EntryField
        bind:this={linkField}
        id={id("found")}
        label={`Link to an entry of the ${known?.lookup.compendium ?? "Compendium"}`}
        hint="Add a character, place or other entry"
        disabled={!isUsable("links")}
        {path}
        find={(query) => findEntries(query, [])}
        note={(entry) => (assigned.has(entry.file.path) ? " · linked" : "")}
        onpick={(entry) => void link(entry, null)}
      />
      {#if moment !== null && cards.length > 0}
        <p class="note">The characters are as of {moment}, when this takes place.</p>
      {/if}
      {@render groups("to", links.to)}
      {#if links.lost.length > 0}
        <h4>Not found</h4>
        <ul class="links" aria-label="Not found">
          {#each links.lost as row (JSON.stringify([row.target, row.kind, row.times.after, row.times.until]))}
            <li>
              <span class="name">{row.target}</span>
              {#if row.kind !== null}<span class="note">{[row.kind, timesText(row.times)].filter((t) => t !== "").join(", ")}</span>{/if}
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
    {#if mentioned && mentioned.entries.length > 0}
      <div class="part linked">
        <h3>Mentioned in the text</h3>
        <ul class="links" aria-label="Mentioned in the text">
          {#each whole.has("mentions") ? mentioned.entries : mentioned.entries.slice(0, SHOWN) as entry (entry.file.path)}
            <li>
              {@render name(entry.file)}
              <button
                type="button"
                class="more"
                aria-label={`Link to ${entry.file.name}`}
                title="Add it to the links of this file"
                disabled={!isUsable("links")}
                onclick={() => void link(entry, null).then(() => linkField?.focus())}>Link</button
              >
            </li>
          {/each}
        </ul>
        {@render more("mentions", mentioned.entries.length)}
      </div>
    {/if}
    <div class="part linked">
      <h3>Linked from</h3>
      {@render groups("from", links.from)}
      {#if links.from.length === 0}<p class="none">No other file links here.</p>{/if}
    </div>
    {#if mentioned && mentioned.from.length > 0}
      <div class="part linked">
        <h3>Mentioned in</h3>
        <ul class="links" aria-label="Mentioned in">
          {#each whole.has("from mentions") ? mentioned.from : mentioned.from.slice(0, SHOWN) as file (file.path)}
            <li>{@render name(file)}</li>
          {/each}
        </ul>
        {@render more("from mentions", mentioned.from.length)}
      </div>
    {/if}
  {/if}
</section>

<style>
  /* A drawing layer of its own, as for the style panel. */
  .details {
    will-change: transform;
  }

  .as-of label {
    margin: 0;
    flex: none;
  }

  .then {
    margin: 0 0 0.6rem;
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
