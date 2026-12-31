<script lang="ts" module>
  /** Where each view was scrolled to when another tab took its place, by what it shows. */
  const places = new Map<string, number>();
</script>

<script lang="ts">
  // The page of a tab that shows something else than a text (M4_PLAN section 3.9), such as the
  // details of a file. It takes the focus itself, so that no key changes a field by chance.
  import { onMount, type Snippet } from "svelte";

  interface Props {
    /** What it shows, in which tab. */
    id: string;
    label: string;
    /** It takes all the room there is. */
    wide?: boolean;
    children: Snippet;
  }

  let { id, label, wide = false, children }: Props = $props();

  let page: HTMLElement;

  /** How long what is in the view may take to be as long as it was. */
  const COMING_BACK_MS = 2000;

  onMount(() => {
    const desk = page.closest<HTMLElement>(".desk");
    if (!desk) return;
    const place = id;
    let wanted = places.get(place) ?? 0;
    const settle = (): void => {
      wanted = -1;
    };
    // What the index says comes in later, and only then is the view long enough.
    const comeBack = (): void => {
      if (wanted < 0) return;
      desk.scrollTop = wanted;
      if (desk.scrollTop >= wanted - 1 && wanted > 0) settle();
      // What has the focus shows, wherever that place is.
      const focused = document.activeElement;
      if (focused !== page && page.contains(focused)) focused?.scrollIntoView({ block: "nearest" });
    };
    const onScroll = (): void => {
      if (wanted < 0 && page.isConnected) places.set(place, desk.scrollTop);
    };
    comeBack();
    const grown = new ResizeObserver(comeBack);
    grown.observe(page);
    const timer = setTimeout(settle, COMING_BACK_MS);
    const uses = ["wheel", "pointerdown", "keydown"] as const;
    for (const use of uses) desk.addEventListener(use, settle, { passive: true, capture: true });
    desk.addEventListener("scroll", onScroll, { passive: true });
    return () => {
      clearTimeout(timer);
      grown.disconnect();
      for (const use of uses) desk.removeEventListener(use, settle, { capture: true });
      desk.removeEventListener("scroll", onScroll);
    };
  });
</script>

<div class={["view", { wide }]} role="region" aria-label={label} tabindex="-1" data-view data-file-panel bind:this={page}>
  {@render children()}
</div>

<style>
  .view {
    box-sizing: border-box;
    width: 100%;
    max-width: 8.5in;
    min-height: 60vh;
    margin: 0 auto;
    padding: 1.5rem 2rem;
    background: var(--paper);
    border: 1px solid var(--border);
    outline: none;
  }

  .wide {
    max-width: none;
  }
</style>
