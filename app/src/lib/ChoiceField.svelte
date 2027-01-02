<script lang="ts">
  // A field with a list to choose from, in which something else can be written too.
  import { tick } from "svelte";
  import { isInputMethodKey, takeNow } from "./details";

  interface Props {
    id: string;
    name: string;
    text: string;
    choices: readonly string[];
    /** What others have in it. */
    values: readonly string[];
    disabled: boolean;
    /** Returns whether that was possible. */
    ontake: (text: string) => Promise<boolean>;
  }

  let { id, name, text, choices, values, disabled, ontake }: Props = $props();

  const OTHER = "\n";
  const is = (a: string) => (b: string): boolean => a.trim().toLowerCase() === b.toLowerCase();
  const choice = $derived(choices.find(is(text)));
  /** The user has chosen to write something, and has not done so yet. */
  let writes = $state(false);
  const isOther = $derived(writes || (text !== "" && choice === undefined));
  let field: HTMLInputElement | undefined = $state();

  async function choose(select: HTMLSelectElement): Promise<void> {
    const { value } = select;
    if (value === OTHER) {
      writes = true;
      await tick();
      field?.focus();
      return;
    }
    writes = false;
    if (!(await ontake(value))) select.value = choice ?? "";
  }

  async function write(input: HTMLInputElement): Promise<void> {
    const typed = input.value.trim();
    if (typed !== "" || choice === undefined) await ontake(typed);
    writes = false;
  }
</script>

<select {id} {disabled} value={isOther ? OTHER : (choice ?? "")} onchange={(e) => void choose(e.currentTarget)}>
  <option value="">Not specified</option>
  {#each choices as one (one)}<option value={one}>{one}</option>{/each}
  <option value={OTHER}>Other…</option>
</select>
{#if isOther}
  <input
    type="text"
    class="other"
    aria-label={`${name}, in your own words`}
    placeholder="In your own words"
    autocomplete="off"
    list={`${id}-values`}
    {disabled}
    value={choice === undefined ? text : ""}
    bind:this={field}
    onkeydown={(e) => {
      if (isInputMethodKey(e) || e.key !== "Enter") return;
      e.preventDefault();
      takeNow(e.currentTarget);
    }}
    onchange={(e) => void write(e.currentTarget)}
    onblur={(e) => {
      if (e.currentTarget.value.trim() === "") writes = false;
    }}
  />
  <datalist id={`${id}-values`}>
    {#each values.filter((v) => !choices.some(is(v))) as value (value)}<option {value}></option>{/each}
  </datalist>
{/if}

<style>
  .other {
    margin-top: 0.3rem;
  }
</style>
