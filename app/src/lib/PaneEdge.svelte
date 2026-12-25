<script lang="ts">
  // The edge between a pane and the page, or between the two halves (M3_PLAN sections 3.8
  // and 3.9): the mouse drags it, and the arrow keys move it.
  import { watchDrag } from "./drag";
  import { PANE_MIN } from "./settings";

  interface Props {
    label: string;
    /** The pane's width now, and the least and the most it can have. */
    width: number;
    min?: number;
    max: number;
    /** Where it is in the grid of the window. */
    area?: string;
    /** Which side of the edge the pane is on. */
    pane: "left" | "right";
    /** `done`: false while the mouse still drags. */
    onresize: (width: number, done: boolean) => void;
  }

  let { label, width, min = PANE_MIN, max, area, pane, onresize }: Props = $props();

  const KEY_STEP = 16;
  const direction = $derived(pane === "left" ? 1 : -1);

  let cancelDrag: (() => void) | undefined;
  $effect(() => () => cancelDrag?.());

  function onPointerDown(e: PointerEvent): void {
    const before = width;
    let wanted = before;
    let dropped = false;
    cancelDrag = watchDrag(e, {
      start() {
        document.documentElement.classList.add("resizing");
        return true;
      },
      over(x) {
        const now = before + (x - e.clientX) * direction;
        if (now === wanted) return;
        wanted = now;
        onresize(wanted, false);
      },
      drop: () => (dropped = true),
      end() {
        document.documentElement.classList.remove("resizing");
        onresize(dropped ? wanted : before, true);
      },
    });
  }

  function onKeyDown(e: KeyboardEvent): void {
    if (e.ctrlKey || e.altKey || e.shiftKey || e.metaKey) return;
    const wanted = {
      ArrowLeft: width - KEY_STEP * direction,
      ArrowRight: width + KEY_STEP * direction,
      Home: min,
      End: max,
    }[e.key];
    if (wanted === undefined) return;
    e.preventDefault();
    onresize(wanted, true);
  }
</script>

<!-- A separator that can take the focus is a control: it has a value that the keys change. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class="edge"
  style:grid-area={area}
  role="separator"
  aria-orientation="vertical"
  aria-label={label}
  aria-valuenow={width}
  aria-valuemin={min}
  aria-valuemax={max}
  tabindex="0"
  onpointerdown={onPointerDown}
  onmousedown={(e) => e.preventDefault()}
  onkeydown={onKeyDown}
></div>

<style>
  .edge {
    flex: none;
    width: 5px;
    background: linear-gradient(var(--border), var(--border)) center / 1px 100% no-repeat var(--chrome);
    cursor: col-resize;
    touch-action: none;
  }

  /* Not the cursor for moving things. */
  :global(html.dragging.resizing *) {
    cursor: col-resize !important;
  }

  .edge:hover,
  .edge:focus-visible {
    background: var(--accent);
    outline: none;
  }
</style>
