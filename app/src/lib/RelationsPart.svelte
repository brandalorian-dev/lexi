<script lang="ts">
  // The relationships of a file with others, each with a note if there is one.
  import type { Snippet } from "svelte";
  import { tick } from "svelte";
  import {
    isInputMethodKey,
    kindGroups,
    takeNow,
    type EntryType,
    type FoundEntry,
    type ProjectFile,
    type Relationship,
    type RelationRow,
  } from "./details";
  import EntryField from "./EntryField.svelte";
  import { timesText, type Times } from "./moments";
  import WhenPart from "./WhenPart.svelte";
  import { panelIds } from "./panelIds";
  import { settings } from "./settingsState.svelte";

  const id = panelIds();

  interface Props {
    rows: readonly RelationRow[];
    all: readonly Relationship[];
    entry: EntryType | null;
    path: string | null;
    disabled: boolean;
    /** Finds entries of these types, or of all if there are none. */
    find: (query: string, types: readonly EntryType[]) => Promise<FoundEntry[]>;
    /** Shows the name of a file, which opens it. */
    name: Snippet<[ProjectFile]>;
    /** Gives one another kind, or takes it away. */
    onrelate: (row: RelationRow, into: string | null) => Promise<void>;
    /** Says when it holds. */
    ontimes: (row: RelationRow, times: Times) => Promise<void>;
    onnote: (row: RelationRow, note: string) => Promise<void>;
    onadd: (entry: FoundEntry, kind: string) => void;
    /** Adds a kind to the project. Returns whether that was possible. */
    onkind: (name: string, other: string | null) => Promise<boolean>;
    /** Shows how it was, which cannot be changed. */
    past: boolean;
    moments: readonly string[];
    onmoment: (name: string) => Promise<boolean>;
  }

  let { rows, all, entry, path, disabled, find, name, onrelate, ontimes, onnote, onadd, onkind, past, moments, onmoment }: Props = $props();

  let field: EntryField | undefined = $state();
  const groups = $derived(kindGroups(all, entry));
  const kinds = $derived(groups.flatMap((g) => g.kinds));
  /** The kind of the next one. */
  let chosen = $state("");
  const kind = $derived(kinds.find((k) => k.name === chosen) ?? kinds[0]);
  let makes = $state(false);
  /** One is being added. */
  let adds = $state(false);
  let adder: HTMLButtonElement | undefined = $state();
  /** The user goes on with an entry for the kind just added. */
  let relatesNext = $state(false);
  let kindName = $state("");
  let kindOther = $state("");
  const keyOf = (row: Pick<RelationRow, "file" | "label" | "times">): string => JSON.stringify([row.file.path, row.label, row.times.after, row.times.until]);
  /** The one that gets a note. */
  let noting: string | null = $state(null);
  /** The one for which it is to be said when it holds. */
  let timing: string | null = $state(null);

  async function setTimes(row: RelationRow, times: Times): Promise<void> {
    // One that has ended goes to the history.
    timing = times.until === null ? keyOf({ ...row, times }) : null;
    await ontimes(row, times);
  }

  async function drop(row: RelationRow): Promise<void> {
    await onrelate(row, null);
    adder?.focus();
  }

  async function startAdding(): Promise<void> {
    adds = true;
    await tick();
    document.getElementById(id(kind ? "relation-kind" : "kind-name"))?.focus();
  }

  $effect(() => {
    // The next file has its own.
    void path;
    [adds, makes, relatesNext] = [false, false, false];
  });

  async function endAdding(): Promise<void> {
    [adds, makes] = [false, false];
    await tick();
    adder?.focus();
  }

  async function startNote(row: RelationRow, e: MouseEvent & { currentTarget: HTMLButtonElement }): Promise<void> {
    const item = e.currentTarget.closest("li");
    noting = keyOf(row);
    await tick();
    item?.querySelector<HTMLInputElement>("input.about")?.focus();
  }

  async function makeKind(): Promise<void> {
    const name = kindName.trim();
    if (name === "" || !(await onkind(name, kindOther.trim() || null))) return;
    [makes, kindName, kindOther] = [false, "", ""];
    chosen = name;
    relatesNext = true;
  }

  $effect(() => {
    // The field is there once the project has the kind.
    if (!relatesNext || !field || kind?.name !== chosen) return;
    relatesNext = false;
    field.focus();
  });

  async function onKindChosen(select: HTMLSelectElement): Promise<void> {
    if (select.value !== "") {
      chosen = select.value;
      return;
    }
    select.value = kind?.name ?? "";
    makes = true;
    await tick();
    document.getElementById(id("kind-name"))?.focus();
  }

  function onKindKey(e: KeyboardEvent): void {
    if (isInputMethodKey(e) || (e.key !== "Enter" && e.key !== "Escape")) return;
    e.preventDefault();
    if (e.key === "Enter") void makeKind();
    else if (!kind) void endAdding();
    else {
      makes = false;
      void tick().then(() => field?.focus());
    }
  }

  function onNoteKey(e: KeyboardEvent & { currentTarget: HTMLInputElement }): void {
    if (isInputMethodKey(e) || e.key !== "Enter") return;
    e.preventDefault();
    takeNow(e.currentTarget);
  }
</script>

{#snippet options(groups: ReturnType<typeof kindGroups>, without: string | null)}
  {#each groups as { heading, kinds } (heading)}
    <optgroup label={heading}>
      {#each kinds as kind (kind.name)}{#if kind.name !== without}<option value={kind.name}>{kind.name}</option>{/if}{/each}
    </optgroup>
  {/each}
{/snippet}

<div class="part">
  <h3>Relationships</h3>
  <ul class="rows" aria-label="Relationships">
    {#each rows as row (keyOf(row))}
      {const isLocked = $derived(past || (disabled && row.own.length > 0))}
      {const fitting = $derived(kindGroups(all, entry, row.file.entry))}
      {const isListed = $derived(!row.isUnknown && fitting.some((g) => g.kinds.some((k) => k.name === row.label)))}
      <li>
        <select
          aria-label={`Relationship with ${row.file.name}`}
          disabled={isLocked}
          value={row.label}
          onchange={(e) => {
            const into = e.currentTarget.value;
            e.currentTarget.value = row.label;
            void onrelate(row, into);
          }}
        >
          {#if !isListed}<option value={row.label}>{row.label}</option>{/if}
          {@render options(fitting, isListed ? null : row.label)}
        </select>
        {@render name(row.file)}
        {#if row.note === "" && noting !== keyOf(row) && !past}
          <button
            type="button"
            class="more"
            aria-label={`Add a note about ${row.file.name}`}
            disabled={isLocked}
            onclick={(e) => void startNote(row, e)}>Note</button
          >
        {/if}
        {#if !past}
          <button
            type="button"
            class="drop"
            aria-label={`When the relationship with ${row.file.name} holds`}
            title={timesText(row.times) || "When it holds"}
            aria-expanded={timing === keyOf(row)}
            onclick={() => (timing = timing === keyOf(row) ? null : keyOf(row))}>◷</button
          >
        {/if}
        <button
          type="button"
          class="drop"
          aria-label={`Remove the relationship with ${row.file.name}`}
          title="Remove the relationship"
          disabled={isLocked}
          onclick={() => void drop(row)}>×</button
        >
        {#if row.isUnknown && row.own.length === 0}<span class="note">as it says there</span>{/if}
        {#if row.note !== "" || noting === keyOf(row)}
          <input
            type="text"
            class="about"
            aria-label={`Note about ${row.file.name}`}
            placeholder={settings.prompts ? "Such as: met at the harbor" : undefined}
            autocomplete="off"
            disabled={isLocked}
            value={row.note}
            onkeydown={onNoteKey}
            onchange={(e) => {
              if (e.currentTarget.value.trim() !== row.note) void onnote(row, e.currentTarget.value.trim());
            }}
            onblur={() => (noting = null)}
          />
        {/if}
        {#if timing === keyOf(row) && !past}
          <WhenPart of={`${row.label} ${row.file.name}`} times={row.times} {moments} disabled={isLocked} {onmoment} ontimes={(times) => void setTimes(row, times)} />
        {/if}
      </li>
    {/each}
  </ul>
  {#if past}
    {#if rows.length === 0}<p class="none">None then.</p>{/if}
  {:else if !adds}
    <button type="button" class="more" {disabled} bind:this={adder} onclick={() => void startAdding()}>+ Relationship</button>
  {:else if makes || !kind}
    <div class="make">
      <input
        id={id("kind-name")}
        type="text"
        aria-label="New kind of relationship"
        placeholder="New kind, such as sworn to"
        autocomplete="off"
        bind:value={kindName}
        onkeydown={onKindKey}
      />
      <input
        type="text"
        aria-label="Its name for the other side"
        placeholder="From the other side, such as has the oath of"
        autocomplete="off"
        bind:value={kindOther}
        onkeydown={onKindKey}
      />
      <button type="button" class="button" disabled={kindName.trim() === ""} onclick={() => void makeKind()}>Add this kind</button>
      <button type="button" class="button" onclick={() => (kind ? (makes = false) : void endAdding())}>Cancel</button>
    </div>
  {:else}
    <div class="line add">
      <select id={id("relation-kind")} aria-label="Kind of the new relationship" {disabled} value={kind.name} onchange={(e) => void onKindChosen(e.currentTarget)}>
        {@render options(groups, null)}
        <option value="">New kind…</option>
      </select>
      <EntryField
        bind:this={field}
        id={id("related")}
        label="Entry to relate this one to"
        hint="Add an entry"
        {disabled}
        {path}
        find={(query) => find(query, kind.with)}
        onpick={(entry) => {
          onadd(entry, kind.name);
          void endAdding();
        }}
      />
      <button type="button" class="drop" aria-label="Do not add a relationship" title="Cancel" onclick={() => void endAdding()}>×</button>
    </div>
  {/if}
</div>

<style>
  li {
    flex-wrap: wrap;
  }

  li select,
  .add select {
    flex: 0 1 42%;
  }

  /* On a line of their own, or they would leave no room for the name. */
  li .note,
  li .about {
    order: 1;
    flex-basis: 100%;
  }
</style>
