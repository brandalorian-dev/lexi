<script lang="ts">
  // The names of an entry (docs/profiles/character.md, section 3). What follows from what is
  // in names.ts; here every change goes to the document as a whole, as one undo step.
  import { tick } from "svelte";
  import { isInputMethodKey, takeNow, type EntryForm } from "./details";
  import KeepOffer from "./KeepOffer.svelte";
  import { ALWAYS, holdsAt, timesText } from "./moments";
  import {
    afterRename,
    example,
    FAMILY,
    fileKind as fileKindOf,
    fileNameFor,
    FULL,
    GIVEN,
    isCurrent,
    kindGroups,
    MAIN_NAMES,
    nameOf,
    isUnderlined,
    NOTHING_REPLACED,
    PRIMARY,
    primaryChoices,
    replacedBy,
    rowsOf,
    takeApart,
    variants,
    withFileKind,
    withKept,
    withName,
    withParts,
    withPrimary,
    withRow,
    withSwapped,
    withUnderline,
    type NameContext,
    type NameEntry,
    type NameKind,
    type NameRow,
    type NewNameKind,
    type Replaced,
  } from "./names";
  import type { NameOutcome } from "./projects";
  import { FORMAL_RANK, offersFor, rankChanges, titleKind } from "./titles";
  import WhenPart from "./WhenPart.svelte";
  import { panelIds } from "./panelIds";

  const id = panelIds();

  interface Props {
    form: EntryForm;
    /** The name of the file, as the user sees it. */
    file: string;
    names: readonly NameEntry[];
    disabled: boolean;
    /** Takes the names over. Returns whether that was possible. */
    onnames: (rows: readonly NameRow[]) => Promise<boolean>;
    /** Asks what becomes of the links before names change, if there are any, and does it. */
    onasks: (before: readonly NameRow[], next: readonly NameRow[]) => Promise<NameOutcome>;
    /** Gives the file another name, and the names that go with that. */
    onrename: (name: string, rows: readonly NameRow[]) => Promise<boolean>;
    /** Adds a kind of name to the project. Returns whether that was possible. */
    onkind: (kind: NewNameKind) => Promise<boolean>;
    moments: readonly string[];
    onmoment: (name: string) => Promise<boolean>;
  }

  let { form, file, names, disabled, onnames, onasks, onrename, onkind, moments, onmoment }: Props = $props();

  const isCharacter = $derived(form.entry === "character");
  const context: NameContext = $derived({ file, isCharacter, kinds: form.nameKinds, familyFirst: form.familyFirst });
  const rows = $derived(rowsOf(names));
  const isSame = (a: string | null, b: string): boolean => a?.toLowerCase() === b.toLowerCase();
  const kindCalled = (name: string | null): NameKind | undefined => form.nameKinds.find((k) => isSame(name, k.name));
  const capital = (text: string): string => text.charAt(0).toUpperCase() + text.slice(1);

  /** Whether a name of a kind that is not listed, or of none, is underlined in texts. */
  const isFound = $derived(form.entry !== "theme");
  const isKindFound = (kind: string | null): boolean => kindCalled(kind)?.found ?? isFound;

  /** The first of each of these has a field of its own that always shows. */
  const main = $derived(isCharacter ? MAIN_NAMES : []);
  const others = $derived.by(() => {
    const seen = new Set<string>();
    return rows
      .map((row, at) => ({ row, at }))
      .filter(({ row }) => {
        // The others are in the history, and the primary name is that of the file.
        if (!isCurrent(row) || isSame(row.kind, PRIMARY)) return false;
        const kind = main.find((k) => isSame(row.kind, k));
        if (kind === undefined || seen.has(kind)) return row.name !== null;
        seen.add(kind);
        return false;
      });
  });
  const fileKind = $derived(fileKindOf(rows));
  /** Whether the name of the file stands in one of the other fields too. */
  const isRepeated = $derived(main.some((k) => nameOf(rows, k, context) === file) || others.some(({ row }) => row.name === file));

  /** Kinds that others have but the project does not list, too. */
  const kinds = $derived([
    ...form.nameKinds,
    ...form.usedNameKinds
      .filter((name) => !kindCalled(name))
      .map((name): NameKind => ({ name, heading: null, usage: "alone", patterns: [], found: isFound })),
  ]);
  type Part = "prefix" | "suffix" | "name";
  const partOf = (usage: NameKind["usage"] | undefined): Part => (usage === "inFront" ? "prefix" : usage === "behind" ? "suffix" : "name");
  /** The kinds for a menu; what the file is called is chosen elsewhere. */
  const groupsIn = (part?: Part) =>
    kindGroups(kinds.filter((k) => !isSame(PRIMARY, k.name) && (part === undefined || partOf(k.usage) === part)));
  const groups = $derived(groupsIn());
  const sections = $derived(
    (
      [
        { part: "prefix", title: "Prefixes", add: "Add a prefix" },
        { part: "suffix", title: "Suffixes", add: "Add a suffix" },
        { part: "name", title: "Other names", add: "Add a name" },
      ] as const
    )
      .map((s) => ({ ...s, groups: groupsIn(s.part), rows: others.filter(({ row }) => partOf(kindCalled(row.kind)?.usage) === s.part) }))
      .filter((s) => s.part === "name" || s.groups.length > 0),
  );

  /** A row that was added, but has no text yet. */
  let added = $state.raw<{ readonly kind: string; readonly part: Part } | null>(null);
  let makes = $state(false);
  const focusAdder = (part: Part = "name"): void => document.getElementById(id(`add-${part}`))?.focus();

  const offers = (kind: string | null) => {
    if (kind === null) return [];
    const used = form.names.find(([k]) => isSame(k, kind))?.[1] ?? [];
    return offersFor(kind, form.ranks, used);
  };
  const listId = (kind: string | null): string | undefined => (kind === null ? undefined : id(`names-${kind.replaceAll(" ", "-")}`));
  const shownKinds = $derived(
    Array.from(new Set([...main.filter((k) => k !== FULL), ...others.map(({ row }) => row.kind), added?.kind ?? null].map((k) => k?.toLowerCase()))).filter(
      (k) => k !== undefined,
    ),
  );

  /** The names that the last change has replaced, until the user goes on. */
  let replaced: Replaced = $state.raw(NOTHING_REPLACED);
  const offered = $derived(replaced.old.filter((old) => !rows.some((r) => isCurrent(r) && isSame(r.kind, old.kind ?? "") && (r.name ?? file) === old.name)));
  /** The one for which it is to be said when it holds. */
  let timing: number | null = $state(null);

  async function change(next: readonly NameRow[]): Promise<boolean> {
    const old = replacedBy(rows, next, context);
    if (old.old.length > 0) {
      const outcome = await onasks(rows, next);
      if (typeof outcome === "object" && "until" in outcome) return onnames(withKept(next, old, outcome.until, context));
      if (outcome !== "unasked") return outcome === "done";
    }
    const done = await onnames(next);
    if (done) [replaced, timing] = [old, null];
    return done;
  }

  async function keep(until: string): Promise<void> {
    if (await onnames(withKept(rows, { ...replaced, old: offered }, until, context))) replaced = NOTHING_REPLACED;
  }

  /**
   * Takes a field over, and shows again what is so if nothing has changed. What the user has
   * typed there since stays.
   */
  async function take(field: HTMLInputElement, next: readonly NameRow[], now: () => string): Promise<void> {
    const taken = field.value;
    await change(next);
    await tick();
    if (field.isConnected && field.value === taken) field.value = now();
  }

  const setMain = (field: HTMLInputElement, kind: string): Promise<void> =>
    take(field, withName(rows, kind, field.value, context), () => nameOf(rows, kind, context));

  async function setOther(field: HTMLInputElement, at: number, kind: string | null): Promise<void> {
    const typed = field.value.trim();
    const old = rows[at]?.name ?? "";
    if (typed === "") {
      if (at < rows.length) await drop(at);
      else added = null;
      return;
    }
    if (typed === old) return;
    let next: NameRow[];
    if (isSame(kind, FORMAL_RANK)) {
      const [rank, ...rest] = rankChanges(rows, old, typed, form.ranks);
      next = withRow(rows, at, { name: rank?.name ?? typed, kind }, context);
      for (const change of rest) next = withName(next, change.kind ?? "", change.name ?? "", context);
    } else next = withRow(rows, at, { name: typed, kind }, context);
    added = null;
    await take(field, next, () => rows[at]?.name ?? "");
  }

  async function setKind(select: HTMLSelectElement, at: number | null): Promise<void> {
    const kind = select.value || null;
    const row = at === null ? undefined : rows[at];
    const next = at === null ? withFileKind(rows, kind) : withRow(rows, at, { name: row?.name ?? null, kind }, context);
    if (!(await onnames(next))) select.value = (at === null ? fileKind : (row?.kind ?? null)) ?? "";
  }

  async function drop(at: number): Promise<void> {
    const part = partOf(kindCalled(rows[at]?.kind ?? null)?.usage);
    await change(withRow(rows, at, null, context));
    focusAdder(part);
  }

  async function add(select: HTMLSelectElement): Promise<void> {
    const { value } = select;
    select.value = "";
    if (value === "new") {
      makes = true;
      await tick();
      document.getElementById(id("new-name-kind"))?.focus();
      return;
    }
    await addOf(kindCalled(value) ?? { name: value, heading: null, usage: "alone", patterns: [], found: isFound });
  }

  /** What a built name can be switched to: the next way to build it. */
  function another(kind: string | null, text: string): string | null {
    const all = variants(kindCalled(kind), rows, context);
    const next = all[(all.indexOf(text) + 1) % all.length];
    return next === undefined || next === text ? null : next;
  }

  /** Enter takes the value of a field over, as leaving it does. */
  function onEnter(e: KeyboardEvent & { currentTarget: HTMLInputElement }): void {
    if (isInputMethodKey(e) || e.key !== "Enter") return;
    e.preventDefault();
    takeNow(e.currentTarget);
  }

  // Taking a name apart

  /** The name whose parts the user does not want. */
  let declined: string | null = $state(null);
  const whole = $derived(nameOf(rows, FULL, context) || file);
  const parts = $derived.by(() => {
    const isApart = rows.some((r) => isCurrent(r) && (isSame(r.kind, GIVEN) || isSame(r.kind, FAMILY)));
    if (!isCharacter || isApart || declined === whole) return [];
    const inFront = form.names.filter(([kind]) => kindCalled(kind)?.usage === "inFront");
    const used = (title: string): string | null => inFront.find(([, all]) => all.some((t) => isSame(t, title)))?.[0] ?? null;
    return takeApart(whole, (title) => used(title) ?? titleKind(title), form.familyFirst);
  });

  // The name of the file

  const wanted = $derived(fileNameFor(rows, context));
  const choices = $derived(isCharacter ? primaryChoices(rows, context) : []);

  async function rename(name: string): Promise<void> {
    await onrename(name, afterRename(rows, file, name));
  }

  /** Calls the file by the chosen name. */
  async function setPrimary(select: HTMLSelectElement): Promise<void> {
    const name = select.value;
    if (!(await onrename(name, withPrimary(rows, name, context)))) select.value = file;
  }

  // A kind of the project's own

  let kindName = $state("");
  type Use = "alone" | "in front" | "behind" | "built";
  let kindUse = $state<Use>("alone");
  let pattern = $state("");
  const partKinds = $derived([
    ...(isCharacter ? [] : ["name"]),
    ...form.nameKinds.filter((k) => k.usage !== "built").map((k) => k.name),
  ]);
  const isComplete = $derived(kindName.trim() !== "" && (kindUse !== "built" || /\{[^{}]+\}/.test(pattern)));

  const kindUseOf = (usage: NewNameKind["usage"], pattern: string | null): NameKind["usage"] =>
    pattern !== null ? "built" : usage === "in front" ? "inFront" : usage === "behind" ? "behind" : "alone";

  async function make(): Promise<void> {
    if (!isComplete) return;
    const name = kindName.trim();
    const usage = kindUse === "in front" || kindUse === "behind" ? kindUse : null;
    const kind: NewNameKind = { name, usage, pattern: kindUse === "built" ? pattern.trim() : null };
    if (!(await onkind(kind))) return;
    [makes, kindName, kindUse, pattern] = [false, "", "alone", ""];
    // The project has it now, but the form does not know that yet.
    const used = kindUseOf(usage, kind.pattern);
    await addOf({ name, heading: null, usage: used, patterns: kind.pattern === null ? [] : [kind.pattern], found: isFound });
  }

  /** Adds a name of a kind: one that can be built at once, otherwise a row to type it in. */
  async function addOf(kind: NameKind): Promise<void> {
    const [built] = variants(kind, rows, context);
    if (built !== undefined && !rows.some((r) => isCurrent(r) && isSame(r.kind, kind.name))) {
      await onnames(withRow(rows, rows.length, { name: built, kind: kind.name }, context));
      return;
    }
    added = { kind: kind.name, part: partOf(kind.usage) };
    await tick();
    document.getElementById(id("new-name"))?.focus();
  }

  function onMakeKey(e: KeyboardEvent): void {
    if (isInputMethodKey(e) || (e.key !== "Enter" && e.key !== "Escape")) return;
    e.preventDefault();
    if (e.key === "Enter") void make();
    else {
      makes = false;
      void tick().then(() => focusAdder());
    }
  }
</script>

{#snippet kindSelect(name: string, kind: string | null, at: number | null)}
  <select
    class="kind"
    aria-label={`Kind of the name ${name}`}
    {disabled}
    value={kinds.find((k) => isSame(kind, k.name))?.name ?? kind ?? ""}
    onchange={(e) => void setKind(e.currentTarget, at)}
  >
    <option value="">No kind</option>
    {#if kind !== null && !groups.some((g) => g.kinds.some((k) => isSame(kind, k.name)))}<option value={kind}>{kind}</option>{/if}
    {@render kindOptions(groups)}
  </select>
{/snippet}

{#snippet kindOptions(groups: ReturnType<typeof kindGroups>)}
  {#each groups as { heading, kinds } (heading)}
    <optgroup label={heading}>
      {#each kinds as { name } (name)}<option value={name}>{capital(name)}</option>{/each}
    </optgroup>
  {/each}
{/snippet}

{#snippet underliner(name: string)}
  {const isOn = $derived(isUnderlined(rows, name, file, isKindFound))}
  <button
    type="button"
    class="drop underliner"
    aria-label={`Underline ${name} in texts`}
    title="Underline this name in texts"
    aria-pressed={isOn}
    {disabled}
    onclick={() => void onnames(withUnderline(rows, name, file, isKindFound, !isOn))}>U</button
  >
{/snippet}

{#snippet switcher(kind: string | null, text: string, use: (name: string) => void)}
  {const next = $derived(another(kind, text))}
  {#if next !== null}
    <button type="button" class="more use" {disabled} onclick={() => use(next)}>Use “{next}”</button>
  {/if}
{/snippet}

<div class="part names">
  <h3>Names</h3>
  {#if isCharacter}
    <div class="line">
      <label for={id("primary-name")} title="What the file is called">Primary name</label>
      <select id={id("primary-name")} {disabled} value={file} onchange={(e) => void setPrimary(e.currentTarget)}>
        {#each choices as name (name)}<option value={name}>{name}</option>{/each}
      </select>
      {#if !isRepeated}{@render underliner(file)}{/if}
    </div>
    {#if wanted !== null}
      <div class="offer">
        <p>The file is called “{file}”.</p>
        <button type="button" class="button" {disabled} onclick={() => void rename(wanted)}>Rename it to “{wanted}”</button>
        <button type="button" class="button" {disabled} onclick={() => void onnames(withPrimary(rows, file, context))}>Keep “{file}”</button>
      </div>
    {/if}
  {:else}
    <div class="line">
      <span class="name" title="The name of the file">{file}</span>
      {@render kindSelect(file, fileKind, null)}
      {@render underliner(file)}
    </div>
  {/if}
  {#each main as kind (kind)}
    {const text = $derived(nameOf(rows, kind, context))}
    <div class="line">
      <label for={listId(`main-${kind}`)}>{capital(kind)}</label>
      <input
        id={listId(`main-${kind}`)}
        type="text"
        autocomplete="off"
        spellcheck="false"
        list={kind === FULL ? undefined : listId(kind)}
        {disabled}
        value={text}
        onkeydown={onEnter}
        onchange={(e) => void setMain(e.currentTarget, kind)}
      />
      {#if text !== ""}{@render underliner(text)}{/if}
    </div>
    {#if kind === FULL && text !== ""}
      {#if [GIVEN, FAMILY].every((part) => nameOf(rows, part, context) !== "")}
        <button
          type="button"
          class="more use"
          title="If the family name stands first in the name of the file"
          {disabled}
          onclick={() => void onnames(withSwapped(rows, context))}>Swap given and family name</button
        >
      {/if}
    {/if}
  {/each}
  {#if parts.length > 0}
    <div class="offer">
      <p>{parts.map(({ name, kind }) => `${capital(kind ?? "")}: ${name}`).join(", ")}</p>
      <button type="button" class="button" {disabled} onclick={() => void onnames(withParts(rows, parts, context))}>
        Use these parts
      </button>
      <button type="button" class="button" onclick={() => (declined = whole)}>No</button>
    </div>
  {/if}
  {#each sections as section (section.part)}
    {#if section.part !== "name" || isCharacter}<h4>{section.title}</h4>{/if}
    <ul class="rows" aria-label={section.title}>
      {#each section.rows as { row, at } (at)}
        <li>
          {@render kindSelect(row.name ?? "", row.kind, at)}
          <input
            type="text"
            aria-label={`Name ${row.name}`}
            autocomplete="off"
            spellcheck="false"
            list={listId(row.kind?.toLowerCase() ?? null)}
            {disabled}
            value={row.name}
            onkeydown={onEnter}
            onchange={(e) => void setOther(e.currentTarget, at, row.kind)}
          />
          {@render underliner(row.name ?? "")}
          <button
            type="button"
            class="drop when"
            aria-label={`When the name ${row.name} holds`}
            title={timesText(row) || "When it holds"}
            aria-expanded={timing === at}
            onclick={() => (timing = timing === at ? null : at)}>◷</button
          >
          <button type="button" class="drop" aria-label={`Remove the name ${row.name}`} title="Remove" {disabled} onclick={() => void drop(at)}
            >×</button
          >
          {#if timing === at}
            <WhenPart
              of={row.name ?? file}
              times={{ after: row.after ?? null, until: row.until ?? null }}
              {moments}
              {disabled}
              {onmoment}
              ontimes={(times) => void onnames(rows.map((r, i) => (i === at ? { ...r, ...ALWAYS, ...times } : r))).then((done) => done && times.until !== null && (timing = null))}
            />
          {/if}
        </li>
        {@render switcher(row.kind, row.name ?? "", (name) => void change(withRow(rows, at, { name, kind: row.kind }, context)))}
      {/each}
      {#if added?.part === section.part}
        <li>
          <label for={id("new-name")}>{capital(added.kind)}</label>
          <input
            id={id("new-name")}
            type="text"
            autocomplete="off"
            spellcheck="false"
            list={listId(added.kind.toLowerCase())}
            {disabled}
            onkeydown={onEnter}
            onchange={(e) => {
              if (added !== null) void setOther(e.currentTarget, rows.length, added.kind);
            }}
          />
          <button type="button" class="drop" aria-label={`Do without the ${added.kind}`} title="Remove" onclick={() => (added = null)}>×</button>
        </li>
      {/if}
    </ul>
    {#if section.part !== "name"}
      <select id={id(`add-${section.part}`)} aria-label={section.add} {disabled} value="" onchange={(e) => void add(e.currentTarget)}>
        <option value="">{section.add}…</option>
        {@render kindOptions(section.groups)}
      </select>
    {/if}
  {/each}
  {#if offered.length > 0}
    {const old = $derived(offered.map((o) => o.name).join(", "))}
    {#key old}
      <KeepOffer {old} {moments} {disabled} {onmoment} taken={(m) => offered.some((o) => !holdsAt({ after: o.after }, m, moments))} onkeep={(until) => void keep(until)} ondismiss={() => (replaced = NOTHING_REPLACED)} />
    {/key}
  {/if}
  {#if makes}
    <div class="make">
      <input
        id={id("new-name-kind")}
        type="text"
        aria-label="New kind of name"
        placeholder="New kind, such as house name"
        autocomplete="off"
        bind:value={kindName}
        onkeydown={onMakeKey}
      />
      <select aria-label="How it is used" bind:value={kindUse}>
        <option value="alone">Stands alone, as a nickname does</option>
        <option value="in front">Stands in front of a name, as a title does</option>
        <option value="behind">Stands behind a name, as Jr. does</option>
        <option value="built">Is built from other names</option>
      </select>
      {#if kindUse === "built"}
        <input
          type="text"
          aria-label="What it is built from"
          placeholder={isCharacter ? "{given name} of House {family name}" : "The {name}"}
          autocomplete="off"
          spellcheck="false"
          bind:value={pattern}
          onkeydown={onMakeKey}
        />
        <select
          aria-label="Add a part"
          value=""
          onchange={(e) => {
            pattern = `${pattern}${pattern === "" || pattern.endsWith(" ") ? "" : " "}{${e.currentTarget.value}}`;
            e.currentTarget.value = "";
          }}
        >
          <option value="">Add a part…</option>
          {#each partKinds as name (name)}<option value={name}>{capital(name)}</option>{/each}
        </select>
        {#if pattern.trim() !== ""}<p class="note">For example: {example(pattern, rows, context)}</p>{/if}
      {/if}
      <button type="button" class="button" disabled={!isComplete} onclick={() => void make()}>Add this kind</button>
      <button type="button" class="button" onclick={() => (makes = false)}>Cancel</button>
    </div>
  {:else}
    <select id={id("add-name")} aria-label="Add a name" {disabled} value="" onchange={(e) => void add(e.currentTarget)}>
      <option value="">Add a name…</option>
      {@render kindOptions(groupsIn("name"))}
      <option value="new">New kind…</option>
    </select>
  {/if}
  {#each shownKinds as kind (kind)}
    <datalist id={listId(kind)}>
      {#each offers(kind) as { text, about } (text)}<option value={text} label={about || undefined}></option>{/each}
    </datalist>
  {/each}
</div>

<style>
  .line label,
  .rows label {
    flex: 0 0 38%;
    margin: 0;
    font-size: 0.85rem;
    font-weight: normal;
  }

  .line :is(input, select:not(.kind)) {
    flex: 1;
  }

  .rows li {
    flex-wrap: wrap;
  }

  .kind {
    flex: 0 0 38%;
  }

  /* In a narrow pane neither the kind nor the name could be read beside each other. */
  .rows {
    container-type: inline-size;
  }

  @container (max-width: 22rem) {
    .rows .kind {
      flex-basis: 100%;
    }
  }

  .use {
    display: block;
    margin: -0.1rem 0 0.4rem auto;
  }

  .offer {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
    margin-bottom: 0.5rem;
    font-size: 0.85rem;
  }

  .offer p,
  .make p {
    flex-basis: 100%;
    margin: 0;
    overflow-wrap: anywhere;
    color: var(--muted);
  }

  .underliner {
    text-decoration: none;
    opacity: 0.45;
  }

  .underliner[aria-pressed="true"] {
    text-decoration: underline dotted;
    opacity: 1;
  }
</style>
