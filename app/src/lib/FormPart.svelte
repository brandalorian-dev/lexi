<script lang="ts">
  // The fields of an entry, in the sections of its form (forms.ts), and those that the form
  // does not have: the user's own, and for a minor character any of a major one.
  import { tick, untrack } from "svelte";
  import { isInputMethodKey, type EntryForm } from "./details";
  import type { FieldData } from "./engine";
  import { groupsCalled, hintFor, moreFields, names, sectionsOf, type FormField, type FormGroups, type FormSection } from "./forms";
  import GrowingField from "./GrowingField.svelte";
  import { loadFolded, saveFolded } from "./settings";

  interface Props {
    form: EntryForm;
    fields: readonly FieldData[];
    disabled: boolean;
    /** Each returns whether it was possible. */
    onset: (name: string, text: string) => Promise<boolean>;
    onrename: (name: string, to: string) => Promise<boolean>;
    ongroup: (field: string, at: number, name: string, text: string) => Promise<boolean>;
    ondropgroup: (field: string, at: number) => Promise<boolean>;
    /** Shows a message; none if it is empty. */
    onmessage: (text: string) => void;
  }

  let { form, fields, disabled, onset, onrename, ongroup, ondropgroup, onmessage }: Props = $props();

  const values = $derived(new Map(fields.map((f) => [f.name, f])));
  const sections = $derived(sectionsOf(form.key));
  const inForm = $derived(new Set(names(sections)));
  const offered = $derived(new Map(form.values));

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

  function setOther(name: string, text: string): Promise<boolean> {
    // It stays here if it is emptied.
    if (!added.includes(name)) added = [...added, name];
    return onset(name, text);
  }

  const fieldId = (name: string): string => `details-field-${name}`;
  const groupId = (field: string, at: number, name: string): string => `details-group-${field}-${at}-${name}`;

  async function addField(input: HTMLInputElement): Promise<void> {
    const typed = input.value.trim();
    input.value = "";
    if (typed === "") return;
    const known = [...inForm, ...more].find((n) => n.toLowerCase() === typed.toLowerCase()) ?? typed;
    if (inForm.has(known)) {
      // It is in the form already.
      const section = sections.find((s) => names([s]).includes(known));
      if (section && !isPlain(section) && !isOpen(section)) fold(section);
    } else if (!added.includes(known)) added = [...added, known];
    const groups = groupsCalled(known);
    if (groups && !values.has(known)) {
      await addGroup(groups);
      return;
    }
    await tick();
    document.getElementById(fieldId(known))?.focus();
  }

  async function dropField(name: string): Promise<void> {
    if (!(await onset(name, ""))) return;
    added = added.filter((n) => n !== name);
    newField?.focus();
  }

  async function startRenaming(name: string): Promise<void> {
    renaming = name;
    await tick();
    const input = document.getElementById("details-rename") as HTMLInputElement | null;
    input?.focus();
    input?.select();
  }

  async function endRenaming(typed: string | null): Promise<void> {
    const name = renaming;
    if (name === null) return;
    renaming = null;
    const to = typed?.trim() ?? "";
    if (to === "" || to === name) return;
    if (values.has(to) || others.includes(to) || inForm.has(to)) {
      onmessage(`There is a field “${to}” already.`);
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

  /** The fields that have a new group, which is not in the file until it has text. */
  let starts: ReadonlySet<string> = $state.raw(new Set<string>());
  /** The groups that show their fields, as "Outfits 0". */
  let unfolded: ReadonlySet<string> = $state.raw(new Set<string>());
  const NO_GROUP: readonly FieldData[] = [];

  function groupsIn(field: string): ReadonlyArray<readonly FieldData[]> {
    const there = values.get(field)?.groups ?? [];
    return starts.has(field) ? [...there, NO_GROUP] : there;
  }

  function show(key: string, open: boolean): void {
    const next = new Set(unfolded);
    if (open) next.add(key);
    else next.delete(key);
    unfolded = next;
  }

  function setStart(field: string, is: boolean): void {
    const next = new Set(starts);
    if (is) next.add(field);
    else next.delete(field);
    starts = next;
  }

  async function addGroup({ field, fields }: FormGroups): Promise<void> {
    const at = values.get(field)?.groups.length ?? 0;
    setStart(field, true);
    show(`${field} ${at}`, true);
    await tick();
    document.getElementById(groupId(field, at, fields[0]?.name ?? ""))?.focus();
  }

  async function setInGroup(field: string, at: number, name: string, text: string): Promise<boolean> {
    const count = values.get(field)?.groups.length ?? 0;
    const group = values.get(field)?.groups[at];
    const isEmptied = text.trim() === "" && group?.length === 1 && group[0]?.name === name;
    // The last one stays here if it is emptied. Together with the document, or its fields
    // would be made again while the user is in one.
    const was = starts;
    if (at === count) setStart(field, false);
    else if (isEmptied && at === count - 1) setStart(field, true);
    const done = await ongroup(field, at, name, text);
    if (!done) starts = was;
    return done;
  }

  async function dropGroup(field: string, at: number): Promise<void> {
    if (at < (values.get(field)?.groups.length ?? 0)) {
      if (!(await ondropgroup(field, at))) return;
    } else setStart(field, false);
    // Those after it have another number now.
    const shown = Array.from(unfolded, (key) => {
      const [, name = "", number = ""] = /^(.*) (\d+)$/.exec(key) ?? [];
      const i = Number(number);
      return name !== field || i < at ? key : i === at ? null : `${name} ${i - 1}`;
    });
    unfolded = new Set(shown.filter((key) => key !== null));
    await tick();
    document.getElementById(`details-add-${field}`)?.focus();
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

{#snippet text(name: string, hint: string, id: string, value: string | null, values: readonly string[], take: (text: string) => Promise<boolean>)}
  {#if value === null}
    <p class="none">This is not plain text, so Lexi cannot change it. It stays as it is.</p>
  {:else}
    <GrowingField {id} rows={1} text={value} {hint} {values} {disabled} ontake={take} />
  {/if}
{/snippet}

{#snippet field({ name, hint }: FormField)}
  <div class="field">
    <label for={fieldId(name)}>{name}</label>
    {@render text(name, hint, fieldId(name), values.get(name)?.value ?? (values.has(name) ? null : ""), offered.get(name) ?? [], (t) =>
      onset(name, t),
    )}
  </div>
{/snippet}

{#snippet groupList(groups: FormGroups)}
  {const there = $derived(values.get(groups.field))}
  {#if there && there.groups.length === 0}
    <!-- Another program has put something else there. -->
    {@render text(groups.field, "", fieldId(groups.field), there.value, [], (t) => onset(groups.field, t))}
  {:else}
    <ul class="groups" aria-label={groups.field}>
      {#each groupsIn(groups.field) as group, at (at)}
        {const key = $derived(`${groups.field} ${at}`)}
        {const all = $derived(fieldsOf(groups, group))}
        {const title = $derived(all[0]?.value || `${groups.one} ${at + 1}`)}
        <li>
          <div class="head">
            <button type="button" class="fold" aria-expanded={unfolded.has(key)} onclick={() => show(key, !unfolded.has(key))}>{title}</button>
            <button type="button" class="drop" aria-label={`Remove ${title}`} title="Remove" {disabled} onclick={() => void dropGroup(groups.field, at)}
              >×</button
            >
          </div>
          {#if unfolded.has(key)}
            {#each all as { name, hint, value } (name)}
              <div class="field">
                <label for={groupId(groups.field, at, name)}>{name}</label>
                {@render text(name, hint, groupId(groups.field, at, name), value, [], (t) => setInGroup(groups.field, at, name, t))}
              </div>
            {/each}
          {/if}
        </li>
      {/each}
    </ul>
    {#if !starts.has(groups.field)}
      <button type="button" class="more" id={`details-add-${groups.field}`} {disabled} onclick={() => void addGroup(groups)}>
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
    <div class="field own">
      <div class="head">
        {#if renaming === name}
          <input
            id="details-rename"
            type="text"
            aria-label={`Another name for the field ${name}`}
            autocomplete="off"
            value={name}
            onkeydown={onRenameKey}
            onchange={(e) => void endRenaming(e.currentTarget.value)}
            onblur={(e) => void endRenaming(e.currentTarget.value)}
          />
        {:else}
          <label for={fieldId(name)}>{name}</label>
          {#if !groups && there?.value !== null}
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
        {@render text(name, hintFor(form.key, name), fieldId(name), there ? there.value : "", offered.get(name) ?? [], (t) => setOther(name, t))}
      {/if}
    </div>
  {/each}
  <input
    id="details-new-field"
    type="text"
    aria-label="Add a field"
    placeholder={form.key === "minor" ? "Add a field, such as Age" : "Add a field of your own"}
    list="details-field-names"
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
  <datalist id="details-field-names">
    {#each more as name (name)}<option value={name}></option>{/each}
  </datalist>
</div>

<style>
  .field {
    margin-bottom: 0.5rem;
  }

  /* The headings stand out; the names of the fields under them do not. */
  [role="group"] .field label {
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

  .head label {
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
