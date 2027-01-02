<script lang="ts">
  // The fields of an entry, in the sections of its form (forms.ts), and those that the form
  // does not have: the user's own, and for a minor character any of a major one.
  import { tick, untrack } from "svelte";
  import { isInputMethodKey, type EntryForm } from "./details";
  import type { FieldData, PastData } from "./engine";
  import ChoiceField from "./ChoiceField.svelte";
  import { groupPlaces, groupsCalled, isShort, moreFields, names, otherField, sectionsOf, type FormField, type FormGroups, type FormSection } from "./forms";
  import GrowingField from "./GrowingField.svelte";
  import KeepOffer from "./KeepOffer.svelte";
  import LinesField from "./LinesField.svelte";
  import { hasPast } from "./moments";
  import { RANK_FIELDS, RANKS, type RankChange } from "./renaming";
  import { loadFolded, saveFolded } from "./settings";
  import { panelIds } from "./panelIds";

  const id = panelIds();

  interface Props {
    form: EntryForm;
    fields: readonly FieldData[];
    /** Whether empty fields show an example. */
    prompts: boolean;
    disabled: boolean;
    /** Each returns whether it was possible. */
    onset: (name: string, text: string) => Promise<boolean>;
    onrename: (name: string, to: string) => Promise<boolean>;
    /** Fills in a field of the group `at`, or of a new one that comes there. */
    ongroup: (field: string, at: number, isNew: boolean, name: string, text: string) => Promise<boolean>;
    /** Asks about those who have a rank that changes. Null if there is nothing to ask, else whether it was changed. */
    onrank: (change: RankChange) => Promise<boolean | null>;
    ondropgroup: (field: string, at: number) => Promise<boolean>;
    /** Shows a message; none if it is empty. */
    onmessage: (text: string) => void;
    /** The moment as of which it shows, or null for now. Only the values can be changed then. */
    at: string | null;
    moments: readonly string[];
    history: readonly PastData[];
    /** Keeps the old text of a field in the history. */
    onkeep: (name: string, old: string, until: string) => Promise<boolean>;
    onmoment: (name: string) => Promise<boolean>;
  }

  let { form, fields, prompts, disabled, onset, onrename, ongroup, onrank, ondropgroup, onmessage, at: asOf, moments, history, onkeep, onmoment }: Props = $props();

  const values = $derived(new Map(fields.map((f) => [f.name, f])));
  const sections = $derived(sectionsOf(form.key));
  const inForm = $derived(new Set(names(sections)));
  const offered = $derived(new Map(form.values));

  /** Groups have no history (ADR-0019). */
  const groupsLocked = $derived(disabled || asOf !== null);

  /** The field changed last, with what it said before; gone when the user goes on. */
  let changed = $state.raw<{ name: string; old: string } | null>(null);
  const offer = $derived(asOf === null && changed && textOf(changed.name) !== changed.old ? changed : null);

  function textOf(name: string): string {
    return values.get(name)?.value ?? "";
  }

  /** While a text is typed it is set several times: `before` is what was there at first. */
  async function set(name: string, text: string, before = textOf(name)): Promise<boolean> {
    const old = offer?.name === name ? offer.old : before;
    const done = await onset(name, text);
    if (done) changed = old === "" || asOf !== null ? null : { name, old };
    return done;
  }

  async function keep(name: string, old: string, until: string): Promise<void> {
    if (await onkeep(name, old, until)) changed = null;
  }

  // Folding

  const folds = $state(untrack(() => loadFolded(form.key)));
  const isOpen = ({ name, open }: FormSection): boolean => folds[name] ?? open;

  function fold(section: FormSection): void {
    folds[section.name] = !isOpen(section);
    saveFolded(form.key, folds);
  }

  function isFilled(name: string): boolean {
    const field = values.get(name);
    return field !== undefined && (field.value !== "" || field.groups.length > 0);
  }

  /** How much of a section is filled in. */
  function filledIn({ fields, groups }: FormSection): string {
    if (groups) return String((values.get(groups.field)?.groups.length ?? 0) || "none");
    return `${fields.filter((f) => isFilled(f.name)).length} of ${fields.length}`;
  }

  /** One field that is called like its section needs no heading of its own. */
  const isPlain = ({ name, fields, groups }: FormSection): boolean => !groups && fields.length === 1 && fields[0]?.name === name;

  // The other fields

  /** Those that were added here, and those that were emptied: the file has only ones with text. */
  let added: readonly string[] = $state.raw([]);
  /** The field that gets another name. */
  let renaming: string | null = $state(null);
  let newField: HTMLInputElement | undefined = $state();
  /** All that showed so far. A field keeps its place while it is filled in or emptied. */
  const order: string[] = [];
  const others = $derived.by(() => {
    for (const name of [...values.keys(), ...added]) if (!order.includes(name)) order.push(name);
    return order.filter((name) => !inForm.has(name) && (values.has(name) || added.includes(name)));
  });
  const more = $derived(
    Array.from(new Set([...moreFields(form.key), ...form.fieldNames])).filter((name) => !inForm.has(name) && !others.includes(name)),
  );

  function setOther(name: string, text: string, before: string): Promise<boolean> {
    // It stays here if it is emptied.
    if (!added.includes(name)) added = [...added, name];
    return set(name, text, before);
  }

  const fieldId = (name: string): string => id(`field-${name}`);
  const groupId = (field: string, at: number, name: string): string => id(`group-${field}-${at}-${name}`);

  /** The field with this name, whatever its capitals; one that is there already goes first. */
  function fieldCalled(name: string): string | undefined {
    const all = [...inForm, ...others, ...more];
    return all.find((n) => n === name) ?? all.find((n) => n.toLowerCase() === name.toLowerCase());
  }

  async function addField(input: HTMLInputElement): Promise<void> {
    const typed = input.value.trim();
    input.value = "";
    if (typed === "") return;
    const known = fieldCalled(typed) ?? typed;
    if (inForm.has(known)) {
      // It is in the form already.
      const section = sections.find((s) => names([s]).includes(known));
      if (section && !isPlain(section) && !isOpen(section)) fold(section);
    } else if (!others.includes(known)) added = [...added, known];
    const groups = groupsCalled(known);
    if (groups && !isFilled(known) && values.get(known)?.value !== null && placesIn(known).length === 0) {
      await addGroup(groups);
      return;
    }
    await tick();
    document.getElementById(fieldId(known))?.focus();
  }

  async function dropField(name: string): Promise<void> {
    if (!(await onset(name, ""))) return;
    changed = null;
    added = added.filter((n) => n !== name);
    newField?.focus();
  }

  async function startRenaming(name: string): Promise<void> {
    renaming = name;
    await tick();
    const input = document.getElementById(id("rename")) as HTMLInputElement | null;
    input?.focus();
    input?.select();
  }

  async function endRenaming(typed: string | null): Promise<void> {
    const name = renaming;
    if (name === null) return;
    renaming = null;
    const to = typed?.trim() ?? "";
    if (to === "" || to === name) return;
    const same = fieldCalled(to);
    if (same !== undefined && same !== name && (values.has(same) || others.includes(same) || inForm.has(same))) {
      onmessage(`There is a field “${same}” already.`);
      return;
    }
    // Together with the document, or the old name would show for a moment too.
    const follow = (from: string, to: string): void => {
      const at = order.indexOf(from);
      if (at >= 0) order[at] = to;
      added = added.map((n) => (n === from ? to : n));
    };
    follow(name, to);
    if (!(await onrename(name, to))) follow(to, name);
  }

  function onRenameKey(e: KeyboardEvent & { currentTarget: HTMLInputElement }): void {
    if (isInputMethodKey(e) || (e.key !== "Enter" && e.key !== "Escape")) return;
    e.preventDefault();
    e.stopPropagation();
    const name = e.key === "Enter" ? e.currentTarget.value.trim() || renaming : renaming;
    void endRenaming(e.key === "Enter" ? e.currentTarget.value : null)
      .then(tick)
      .then(() => name !== null && document.getElementById(fieldId(name))?.focus());
  }

  // Groups

  /**
   * Where the fields have empty groups: new ones, and those that were emptied. They are not in
   * the file until they have text, but stay here, so that the others keep their numbers.
   */
  let empty: Readonly<Record<string, readonly number[]>> = $state.raw({});
  /** The groups that show their fields, as "Outfits 0". */
  let unfolded: ReadonlySet<string> = $state.raw(new Set<string>());
  const NO_GROUP: readonly FieldData[] = [];

  type Places = ReadonlyArray<number | null>;

  const placesIn = (field: string): Places => groupPlaces(values.get(field)?.groups.length ?? 0, empty[field] ?? []);

  const placesWith = (places: Places, at: number, place: number | null): Places => places.map((p, i) => (i === at ? place : p));

  function setPlaces(field: string, places: Places): void {
    empty = { ...empty, [field]: places.flatMap((place, at) => (place === null ? [at] : [])) };
  }

  function show(key: string, open: boolean): void {
    const next = new Set(unfolded);
    if (open) next.add(key);
    else next.delete(key);
    unfolded = next;
  }

  async function addGroup({ field, fields }: FormGroups): Promise<void> {
    const places = placesIn(field);
    const at = places.length;
    setPlaces(field, [...places, null]);
    show(`${field} ${at}`, true);
    await tick();
    document.getElementById(groupId(field, at, fields[0]?.name ?? ""))?.focus();
  }

  const isRankField = (field: string, name: string): boolean => field === RANKS && RANK_FIELDS.includes(name);

  async function setInGroup(field: string, at: number, name: string, text: string): Promise<boolean> {
    const places = placesIn(field);
    const place = places[at];
    if (place === undefined) return false;
    const isBlank = text.trim() === "";
    const group = place === null ? undefined : values.get(field)?.groups[place];
    const isEmptied = isBlank && group?.length === 1 && group[0]?.name === name;
    if (place === null && isBlank) return true;
    if (group && place !== null && !isBlank && isRankField(field, name)) {
      const rank = Object.fromEntries(group.map((f) => [f.name, f.value ?? ""]));
      const done = await onrank({ field, at: place, name, text, rank });
      if (done !== null) return done;
    }
    // Together with the document, or the user would be in the field of another group.
    const was = empty;
    if (place === null) setPlaces(field, placesWith(places, at, 0));
    else if (isEmptied) {
      setPlaces(field, placesWith(places, at, null));
      if (!inForm.has(field) && !added.includes(field)) added = [...added, field];
    }
    const before = places.slice(0, at).filter((p) => p !== null).length;
    const done = await ongroup(field, before, place === null, name, text);
    if (!done) empty = was;
    return done;
  }

  async function dropGroup(field: string, at: number): Promise<void> {
    const places = placesIn(field);
    const place = places[at] ?? null;
    if (place !== null && !(await ondropgroup(field, place))) return;
    setPlaces(field, places.filter((_, i) => i !== at));
    // Those after it have another number now.
    const shown = Array.from(unfolded, (key) => {
      const [, name = "", number = ""] = /^(.*) (\d+)$/.exec(key) ?? [];
      const i = Number(number);
      return name !== field || i < at ? key : i === at ? null : `${name} ${i - 1}`;
    });
    unfolded = new Set(shown.filter((key) => key !== null));
    await tick();
    document.getElementById(id(`add-${field}`))?.focus();
  }

  /** The fields of a group: those of the form, and what else it has. */
  function fieldsOf({ fields }: FormGroups, group: readonly FieldData[]): Array<FormField & { value: string | null }> {
    const known = fields.map((f) => {
      const there = group.find((g) => g.name === f.name);
      return { ...f, value: there ? there.value : "" };
    });
    const extra = group.filter((g) => !fields.some((f) => f.name === g.name));
    return [...known, ...extra.map(({ name, value }) => ({ name, hint: "", value }))];
  }
</script>

{#snippet text({ name, hint, choices, one, long }: FormField, id: string, value: string | null, values: readonly string[], take: (text: string, before: string) => Promise<boolean>, locked = disabled, waits = false)}
  {#if value === null}
    <p class="none">This is not plain text, so Lexi cannot change it. It stays as it is.</p>
  {:else if choices}
    <ChoiceField {id} {name} text={value} {choices} {values} disabled={locked} ontake={(text) => take(text, value)} />
  {:else if one !== undefined}
    <LinesField {id} text={value} {one} hint={prompts ? hint : ""} disabled={locked} ontake={take} />
  {:else}
    <GrowingField {id} rows={long ? 3 : 1} text={value} hint={prompts ? hint : ""} {values} disabled={locked} {waits} ontake={take} />
  {/if}
{/snippet}

{#snippet keepOffer(name: string)}
  {#if offer?.name === name}
    {const old = $derived(offer.old)}
    {#key old}
      <KeepOffer
        {old}
        {moments}
        {disabled}
        {onmoment}
        taken={(moment) => hasPast(history, moment, name)}
        onkeep={(until) => void keep(name, old, until)}
        ondismiss={() => (changed = null)}
      />
    {/key}
  {/if}
{/snippet}

{#snippet label(name: string, one: string | undefined)}
  <!-- Of a field with lines each one has a name of its own. -->
  {#if one !== undefined}<span class="label">{name}</span>{:else}<label for={fieldId(name)}>{name}</label>{/if}
{/snippet}

{#snippet field(form: FormField)}
  {const name = $derived(form.name)}
  <div class="field">
    {@render label(name, form.one)}
    {@render text(form, fieldId(name), values.get(name)?.value ?? (values.has(name) ? null : ""), offered.get(name) ?? [], (t, before) =>
      set(name, t, before),
    )}
    {@render keepOffer(name)}
  </div>
{/snippet}

{#snippet groupList(groups: FormGroups)}
  {const there = $derived(values.get(groups.field))}
  {const places = $derived(placesIn(groups.field))}
  {#if there && there.groups.length === 0 && there.value !== ""}
    <!-- Another program has put something else there. -->
    {@render text({ name: groups.field, hint: "" }, fieldId(groups.field), there.value, [], (t) => onset(groups.field, t), groupsLocked)}
  {:else}
    <ul class="groups" aria-label={groups.field}>
      {#each places as place, at (at)}
        {const group = $derived((place === null ? undefined : there?.groups[place]) ?? NO_GROUP)}
        {const key = $derived(`${groups.field} ${at}`)}
        {const all = $derived(fieldsOf(groups, group))}
        {const title = $derived(all[0]?.value || `${groups.one} ${at + 1}`)}
        <li>
          <div class="head">
            <button type="button" class="fold" aria-expanded={unfolded.has(key)} onclick={() => show(key, !unfolded.has(key))}>{title}</button>
            <button type="button" class="drop" aria-label={`Remove ${title}`} title="Remove" disabled={groupsLocked} onclick={() => void dropGroup(groups.field, at)}
              >×</button
            >
          </div>
          {#if unfolded.has(key)}
            {#each all as { name, hint, value } (name)}
              <div class="field">
                <label for={groupId(groups.field, at, name)}>{name}</label>
                {@render text({ name, hint }, groupId(groups.field, at, name), value, [], (t) => setInGroup(groups.field, at, name, t), groupsLocked, isRankField(groups.field, name))}
              </div>
            {/each}
          {/if}
        </li>
      {/each}
    </ul>
    {#if places.length === 0 || places.at(-1) !== null}
      <button type="button" class="more" id={id(`add-${groups.field}`)} disabled={groupsLocked} onclick={() => void addGroup(groups)}>
        + {groups.one}
      </button>
    {/if}
  {/if}
{/snippet}

{#each sections as section (section.name)}
  {#if isPlain(section)}
    <div class="part">{@render field(section.fields[0] ?? { name: section.name, hint: "" })}</div>
  {:else}
    <div class={["part", { inner: section.inner }]} role="group" aria-label={section.name}>
      <h3>
        <button type="button" class="fold" aria-expanded={isOpen(section)} onclick={() => fold(section)}>
          <span>{section.name}</span>
          {#if !isOpen(section)}<span class="note">{filledIn(section)}</span>{/if}
        </button>
      </h3>
      {#if isOpen(section)}
        {#each section.fields as one (one.name)}{@render field(one)}{/each}
        {#if section.groups}{@render groupList(section.groups)}{/if}
      {/if}
    </div>
  {/if}
{/each}

<div class="part" role="group" aria-label="Other fields">
  {#each others as name (name)}
    {const groups = $derived(groupsCalled(name))}
    {const there = $derived(values.get(name))}
    {const other = $derived(otherField(form.key, name))}
    <div class="field own">
      <div class="head">
        {#if renaming === name}
          <input
            id={id("rename")}
            type="text"
            aria-label={`Another name for the field ${name}`}
            autocomplete="off"
            value={name}
            onkeydown={onRenameKey}
            onchange={(e) => void endRenaming(e.currentTarget.value)}
            onblur={(e) => void endRenaming(e.currentTarget.value)}
          />
        {:else}
          {@render label(name, other.one)}
          {#if !groups && there?.value !== null && asOf === null}
            <button type="button" class="more" aria-label={`Rename the field ${name}`} {disabled} onclick={() => void startRenaming(name)}
              >Rename</button
            >
            <button
              type="button"
              class="drop"
              aria-label={`Remove the field ${name}`}
              title="Remove the field and its text"
              {disabled}
              onclick={() => void dropField(name)}>×</button
            >
          {/if}
        {/if}
      </div>
      {#if groups}
        {@render groupList(groups)}
      {:else}
        {@render text(other, fieldId(name), there ? there.value : "", offered.get(name) ?? [], (t, before) => setOther(name, t, before))}
        {@render keepOffer(name)}
      {/if}
    </div>
  {/each}
  <input
    id={id("new-field")}
    type="text"
    aria-label="Add a field"
    placeholder={isShort(form.key) ? "Add a field, such as Age" : "Add a field of your own"}
    list={id("field-names")}
    autocomplete="off"
    {disabled}
    bind:this={newField}
    onkeydown={(e) => {
      if (isInputMethodKey(e) || e.key !== "Enter") return;
      e.preventDefault();
      void addField(e.currentTarget);
    }}
    onchange={(e) => void addField(e.currentTarget)}
  />
  <datalist id={id("field-names")}>
    {#each more as name (name)}<option value={name}></option>{/each}
  </datalist>
</div>

<style>
  .field {
    margin-bottom: 0.5rem;
  }

  /* The headings stand out; the names of the fields under them do not. */
  [role="group"] .field :is(label, .label) {
    display: block;
    font-size: 0.8rem;
    font-weight: normal;
    color: var(--muted);
    margin-bottom: 0.15rem;
  }

  .inner {
    margin-left: 0.75rem;
  }

  .fold {
    display: flex;
    align-items: baseline;
    gap: 0.4rem;
    flex: 1;
    min-width: 0;
    width: 100%;
    text-align: left;
    overflow-wrap: anywhere;
  }

  .fold::before {
    content: "";
    flex: none;
    align-self: center;
    border: 0.25rem solid transparent;
    border-left-color: var(--muted);
    margin-right: -0.15rem;
  }

  .fold[aria-expanded="true"]::before {
    transform: rotate(90deg) translateX(0.12rem);
  }

  .fold .note {
    font-weight: normal;
    margin-left: auto;
  }

  .head {
    display: flex;
    align-items: baseline;
    gap: 0.4rem;
  }

  .head :is(label, .label) {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .head input {
    margin-bottom: 0.3rem;
  }

  .groups li {
    padding: 0.3rem 0.4rem;
    margin-bottom: 0.35rem;
    border: 1px solid var(--border);
    border-radius: 6px;
  }

  .groups .field:first-of-type {
    margin-top: 0.3rem;
  }
</style>
