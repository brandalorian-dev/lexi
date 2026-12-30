<script lang="ts">
  // Chooses a moment of the project, or a new one, which comes after all others in its list.
  import { tick } from "svelte";
  import { isInputMethodKey, takeNow } from "./details";
  import { EARLIER, placeOf, sameMoment } from "./moments";

  interface Props {
    id?: string;
    label: string;
    moments: readonly string[];
    value: string | null;
    /** What it is called when there is none; if null, one has to be chosen. */
    none?: string | null;
    disabled?: boolean;
    /** Those that cannot be chosen. */
    taken?: (moment: string) => boolean;
    onpick: (moment: string | null) => void;
    /** Adds one to the list. Returns whether that was possible. */
    onmoment: (name: string) => Promise<boolean>;
  }

  let { id, label, moments, value, none = null, disabled = false, taken = () => false, onpick, onmoment }: Props = $props();

  /** No moment can be called so: the space goes. */
  const NEW = " new";
  const shown = $derived([EARLIER, ...moments]);
  const current = $derived(value === null ? "" : (shown.find((m) => sameMoment(m, value)) ?? value));
  let select: HTMLSelectElement | undefined = $state();
  let field: HTMLInputElement | undefined = $state();
  let makes = $state(false);

  export function focus(): void {
    select?.focus();
  }

  async function choose(e: Event & { currentTarget: HTMLSelectElement }): Promise<void> {
    const chosen = e.currentTarget.value;
    if (chosen === NEW) {
      makes = true;
      await tick();
      field?.focus();
      return;
    }
    // Until it is so.
    e.currentTarget.value = current;
    onpick(chosen === "" ? null : chosen);
  }

  async function make(name: string): Promise<void> {
    if (!makes) return;
    makes = false;
    if (name === "") return;
    const known = shown.find((m) => sameMoment(m, name));
    if (known !== undefined ? !taken(known) : await onmoment(name)) onpick(known ?? name);
  }

  function onKey(e: KeyboardEvent & { currentTarget: HTMLInputElement }): void {
    if (isInputMethodKey(e) || (e.key !== "Enter" && e.key !== "Escape")) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Enter") takeNow(e.currentTarget);
    else {
      makes = false;
      void tick().then(() => select?.focus());
    }
  }
</script>

{#if makes}
  <input
    type="text"
    class="moment"
    aria-label="New moment"
    placeholder="New moment, such as Book 1"
    autocomplete="off"
    bind:this={field}
    onkeydown={onKey}
    onchange={(e) => void make(e.currentTarget.value.trim())}
    onblur={(e) => e.currentTarget.value.trim() === "" && (makes = false)}
  />
{:else}
  <select {id} class="moment" aria-label={label} {disabled} value={current} bind:this={select} onchange={(e) => void choose(e)}>
    <option value="" disabled={none === null}>{none ?? "Choose a moment…"}</option>
    {#if value !== null && placeOf(value, moments) === null}<option value={current}>{value} (not in the list)</option>{/if}
    {#each shown as moment (moment)}<option value={moment} disabled={taken(moment)}>{moment}</option>{/each}
    <option value={NEW}>New moment…</option>
  </select>
{/if}
