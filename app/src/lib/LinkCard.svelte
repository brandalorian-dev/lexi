<script lang="ts">
  // The card over a link (M4_PLAN section 3.7). The mouse goes through it.
  import type { Card } from "./card";
  import type { Box } from "./editor/linking";
  import { placeNear } from "./links";

  let { card, box }: { card: Card; box: Box } = $props();

  let element: HTMLElement;

  $effect(() => {
    void card;
    const { left, top } = placeNear(box, element.getBoundingClientRect(), { width: innerWidth, height: innerHeight });
    element.style.left = `${left}px`;
    element.style.top = `${top}px`;
  });
</script>

<div class="card" role="tooltip" bind:this={element}>
  <p class="title">{card.title}</p>
  {#if card.name}<p>{card.name}</p>{/if}
  {#if card.type}<p class="note">{card.type}</p>{/if}
  {#each card.notes as note, at (at)}<p class="note">{note}</p>{/each}
  {#if card.summary}<p class="summary">{card.summary}</p>{/if}
  {#if card.fields.length > 0}
    <dl>
      {#each card.fields as [name, value] (name)}
        <dt>{name}</dt>
        <dd>{value}</dd>
      {/each}
    </dl>
  {/if}
</div>

<style>
  .card {
    position: fixed;
    z-index: 3;
    box-sizing: border-box;
    width: max-content;
    max-width: min(24rem, calc(100vw - 8px));
    max-height: calc(100vh - 8px);
    overflow: hidden;
    padding: 0.5rem 0.75rem;
    pointer-events: none;
    font-size: 0.85rem;
    color: var(--text);
    background: var(--paper);
    border: 1px solid var(--border);
    border-radius: 6px;
    box-shadow: 0 4px 12px var(--shadow);
  }

  p {
    margin: 0;
    overflow-wrap: anywhere;
  }

  .title {
    font-weight: 600;
  }

  .note {
    color: var(--muted);
  }

  .summary,
  dd {
    display: -webkit-box;
    overflow: hidden;
    white-space: pre-line;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }

  .summary {
    margin-top: 0.4rem;
    -webkit-line-clamp: 6;
    line-clamp: 6;
  }

  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 0.15rem 0.6rem;
    margin: 0.4rem 0 0;
  }

  dt {
    color: var(--muted);
  }

  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
</style>
