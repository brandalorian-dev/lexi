<script lang="ts">
  // After a change: offers to keep in the history what was there, and asks until when.
  import { tick } from "svelte";
  import MomentPick from "./MomentPick.svelte";

  interface Props {
    /** What was there. */
    old: string;
    moments: readonly string[];
    /** The moments for which the history has something else already. */
    taken?: (moment: string) => boolean;
    disabled: boolean;
    onkeep: (until: string) => void;
    ondismiss: () => void;
    onmoment: (name: string) => Promise<boolean>;
  }

  let { old, moments, taken, disabled, onkeep, ondismiss, onmoment }: Props = $props();

  const LONGEST = 40;
  const short = $derived(old.length > LONGEST ? `${old.slice(0, LONGEST).trimEnd()}…` : old);
  let asks = $state(false);
  let pick: MomentPick | undefined = $state();

  async function ask(): Promise<void> {
    asks = true;
    await tick();
    pick?.focus();
  }
</script>

<div class="line keep">
  {#if asks}
    <span class="note">“{short}” until</span>
    <MomentPick
      bind:this={pick}
      label={`Keep “${short}” until`}
      value={null}
      {moments}
      {taken}
      {disabled}
      {onmoment}
      onpick={(until) => until !== null && onkeep(until)}
    />
  {:else}
    <button type="button" class="more" {disabled} onclick={() => void ask()}>Keep “{short}” in the history</button>
  {/if}
  <button type="button" class="drop" aria-label={`Do not keep “${short}”`} title="Do not keep it" onclick={ondismiss}>×</button>
</div>

<style>
  .keep .more,
  .keep .note {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
</style>
