<script lang="ts">
  // One half of the window (M3_PLAN section 3.9): a row of tabs and the page. The left one is
  // always there, and has all the room while the right one has no tabs.
  import type { Snippet } from "svelte";
  import Editor from "./editor/Editor.svelte";
  import { NO_STATS, type EditorView, type ViewStats } from "./editor/view";
  import TabBar from "./TabBar.svelte";
  import type { Half, HalfState } from "./tabs";
  import type { ComponentProps } from "svelte";

  interface Message {
    from: string;
    text: string | null | undefined;
    dismiss: () => void;
  }

  interface Props {
    half: Half;
    state: HalfState;
    /** It is the one that is used. */
    current: boolean;
    /** Both halves show. */
    split: boolean;
    /** Only the page of the used half shows. */
    focusMode: boolean;
    /** How much of the room for both it has, in percent. */
    share: number;
    messages: readonly Message[];
    bar: Omit<ComponentProps<typeof TabBar>, "tabs" | "active" | "current">;
    onuse: (half: Half) => void;
    onresolve: () => void;
    onready: (half: Half, view: EditorView) => void;
    stats?: ViewStats;
    /** What is above the page. */
    children: Snippet;
  }

  let {
    half,
    state,
    current,
    split,
    focusMode,
    share,
    messages,
    bar,
    onuse,
    onresolve,
    onready,
    stats = $bindable(NO_STATS),
    children,
  }: Props = $props();

  const file = $derived(state.active?.file ?? null);
  const side = $derived(half === 0 ? "left" : "right");
  const isHidden = $derived(half === 1 && !split);

  function use(e: Event): void {
    // The debug panel is about the used half, wherever it stands.
    if (e.target instanceof Element && e.target.closest("[data-debug]")) return;
    onuse(half);
  }
</script>

<!-- Only notes which half the user goes on in; everything inside works by itself. -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class={["half", { current, hidden: isHidden, aside: focusMode && !current }]}
  role="group"
  aria-label={split ? `The ${side} half` : undefined}
  data-half={half}
  style:flex-grow={split && !focusMode ? share : 1}
  onfocusin={use}
>
  {#if !focusMode}
    <TabBar {...bar} tabs={state.tabs} active={state.active} {current} />
  {/if}
  <!-- Not a press on the tabs, which leaves the focus where it is: they go to the half they
       are in once something is chosen. -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="pane desk" onpointerdowncapture={use}>
    <div class="document">
      {#if file?.conflict}
        <div class="notice" role="alert">
          <span>
            {file.name}
            {file.conflict === "changed" ? "was changed by another program." : "was moved or deleted."}
            Your changes are not being saved.
          </span>
          <button type="button" onclick={onresolve}>Choose what to do…</button>
        </div>
      {/if}
      {#each messages as { from, text, dismiss } (from)}
        <div class="notice" role="alert">
          <span>{text}</span>
          <button type="button" onclick={dismiss}>Close</button>
        </div>
      {/each}
      {@render children()}
      <Editor
        onready={(view) => onready(half, view)}
        bind:stats
        label={split ? `Document in the ${side} half` : "Document"}
      />
    </div>
  </div>
</div>

<style>
  .half {
    display: flex;
    flex: 1 1 0;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  .half.hidden {
    display: none;
  }

  /* In focus mode the other half keeps its size and its place, but does not show. */
  .half.aside {
    position: absolute;
    visibility: hidden;
    width: 50%;
    height: 100%;
  }

  .half.aside.hidden {
    display: none;
  }

  .desk {
    flex: 1;
    box-sizing: border-box;
    overflow: auto;
    padding: 2rem 1rem;
    background: var(--desk);
  }

  .document {
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
  }

  .notice {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    box-sizing: border-box;
    width: 100%;
    max-width: 8.5in;
    margin: 0 auto;
    padding: 0.4rem 0.75rem;
    background: var(--paper);
    border: 1px solid #b3261e;
    border-radius: 6px;
  }

  .notice button {
    flex-shrink: 0;
    font: inherit;
    font-size: 0.85rem;
    padding: 0.2rem 0.6rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--paper);
    color: var(--text);
    cursor: pointer;
  }
</style>
