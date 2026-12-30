<script lang="ts">
  // What was different about an entry until each moment (ADR-0019).
  import type { Snippet } from "svelte";
  import type { ProjectFile, RelationRow } from "./details";
  import { isInputMethodKey, takeNow } from "./details";
  import type { HistoryRow, Times } from "./moments";
  import type { NameRow } from "./names";
  import WhenPart from "./WhenPart.svelte";

  interface Props {
    rows: ReadonlyArray<HistoryRow<NameRow, RelationRow>>;
    /** The name of the file, for a name that is only there. */
    file: string;
    moments: readonly string[];
    disabled: boolean;
    name: Snippet<[ProjectFile]>;
    /** Shows the entry as it was at a moment. */
    onshow: (moment: string) => void;
    ondropfield: (until: string, field: string) => void;
    onnote: (until: string, note: string) => void;
    onname: (row: NameRow, times: Times | null) => void;
    onrelation: (row: RelationRow, times: Times | null) => void;
    onmoment: (name: string) => Promise<boolean>;
  }

  let { rows, file, moments, disabled, name, onshow, ondropfield, onnote, onname, onrelation, onmoment }: Props = $props();

  /** The name or relationship for which it is to be said when it held. */
  let timing: string | null = $state(null);

  function onKey(e: KeyboardEvent & { currentTarget: HTMLInputElement }): void {
    if (isInputMethodKey(e) || e.key !== "Enter") return;
    e.preventDefault();
    takeNow(e.currentTarget);
  }
</script>

{#snippet when(of: string, key: string)}
  <button
    type="button"
    class="drop"
    aria-label={`When ${of} held`}
    title="When it held"
    aria-expanded={timing === key}
    onclick={() => (timing = timing === key ? null : key)}>◷</button
  >
{/snippet}

{#snippet drop(what: string, run: () => void)}
  <button type="button" class="drop" aria-label={`Remove ${what} from the history`} title="Remove from the history" {disabled} onclick={run}
    >×</button
  >
{/snippet}

<div class="part history">
  <h3>History</h3>
  {#each rows as { until, listed, note, fields, names, relations } (until.toLowerCase())}
    <div role="group" aria-label={`Until ${until}`}>
      <h4>
        {#if listed}
          <button type="button" class="more" title="Show it as it was then" onclick={() => onshow(until)}>Until {until}</button>
        {:else}
          <span>Until {until}</span>
          <span class="note">not in the list of moments, so it does not count</span>
          <button type="button" class="button" onclick={() => void onmoment(until)}>Add to the list</button>
        {/if}
      </h4>
      <ul>
        {#each fields as field, i (i)}
          <li>
            <span class="what">
              {field.name}: <span class="text">{field.value === null ? "not plain text" : field.value || "nothing yet"}</span>
            </span>
            {#if field.value !== null}{@render drop(field.name, () => ondropfield(until, field.name))}{/if}
          </li>
        {/each}
        {#each names as row, i (i)}
          <li>
            <span class="what">{row.kind ?? "name"}: {row.name ?? file}</span>
            {@render when(row.name ?? file, `${until} name ${i}`)}
            {@render drop(row.name ?? file, () => onname(row, null))}
            {#if timing === `${until} name ${i}`}
              <WhenPart of={row.name ?? file} times={{ after: row.after ?? null, until: row.until ?? null }} {moments} {disabled} {onmoment} ontimes={(times) => ((timing = null), onname(row, times))} />
            {/if}
          </li>
        {/each}
        {#each relations as row, i (i)}
          <li>
            <span class="what">{row.label}: {@render name(row.file)}{#if row.note}<span class="note"> {row.note}</span>{/if}</span>
            {@render when(`${row.label} ${row.file.name}`, `${until} link ${i}`)}
            {@render drop(`${row.label} ${row.file.name}`, () => onrelation(row, null))}
            {#if timing === `${until} link ${i}`}
              <WhenPart of={`${row.label} ${row.file.name}`} times={row.times} {moments} {disabled} {onmoment} ontimes={(times) => ((timing = null), onrelation(row, times))} />
            {/if}
          </li>
        {/each}
      </ul>
      <input
        type="text"
        aria-label={`What happened: ${until}`}
        placeholder="What happened"
        autocomplete="off"
        {disabled}
        value={note ?? ""}
        onkeydown={onKey}
        onchange={(e) => onnote(until, e.currentTarget.value.trim())}
      />
    </div>
  {/each}
</div>

<style>
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0.2rem 0.4rem;
    margin-bottom: 0.25rem;
  }

  .what {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .text {
    white-space: pre-line;
  }

  h4 .more {
    font: inherit;
  }
</style>
