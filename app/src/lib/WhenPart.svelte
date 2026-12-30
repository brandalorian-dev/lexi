<script lang="ts">
  // When a name or a relationship holds.
  import MomentPick from "./MomentPick.svelte";
  import type { Times } from "./moments";

  interface Props {
    /** What it is about. */
    of: string;
    times: Times;
    moments: readonly string[];
    disabled: boolean;
    ontimes: (times: Times) => void;
    onmoment: (name: string) => Promise<boolean>;
  }

  let { of, times, moments, disabled, ontimes, onmoment }: Props = $props();
</script>

<div class="when" role="group" aria-label={`When ${of} holds`}>
  <span class="note">After</span>
  <MomentPick
    label={`${of}: after`}
    value={times.after}
    none="the start"
    {moments}
    {disabled}
    {onmoment}
    onpick={(after) => ontimes({ ...times, after })}
  />
  <span class="note">until</span>
  <MomentPick
    label={`${of}: until`}
    value={times.until}
    none="now"
    {moments}
    {disabled}
    {onmoment}
    onpick={(until) => ontimes({ ...times, until })}
  />
</div>

<style>
  .when {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    order: 2;
    flex-basis: 100%;
  }
</style>
