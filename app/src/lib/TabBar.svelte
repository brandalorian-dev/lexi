<script lang="ts">
  // The row of tabs above the page (M3_PLAN section 3.3). The rules are in tabs.ts.
  import { CLOSE_TAB } from "./commands";
  import Menu from "./Menu.svelte";
  import type { TabState } from "./tabs";

  interface Props {
    tabs: readonly TabState[];
    active: TabState | null;
    /** What a file is called. */
    nameOf: (file: TabState["file"]) => string;
    onshow: (id: number) => void;
    onclose: (id: number) => void;
    /** Makes a temporary tab one that stays. */
    onkeep: (id: number) => void;
    onmove: (id: number, index: number) => void;
    /** Ends what an input method is writing, before the list takes the keys. */
    endInput: () => Promise<void>;
  }

  let { tabs, active, nameOf, onshow, onclose, onkeep, onmove, endInput }: Props = $props();

  /** The mouse must move this far before a press becomes a drag, in pixels. */
  const DRAG_AFTER = 5;

  let row: HTMLDivElement | undefined = $state();
  let width = $state(0);
  let overflows = $state(false);
  let list: Menu | undefined = $state();
  let listButton: HTMLButtonElement | undefined = $state();
  let listShown = $state(false);
  let dragged: { id: number; from: number; moving: boolean } | null = $state(null);

  $effect(() => {
    void tabs;
    void width;
    if (row) overflows = row.scrollWidth > row.clientWidth + 1;
  });

  const activeId = $derived(active?.id);
  $effect(() => {
    void overflows;
    const tab = row?.querySelector<HTMLElement>(`[data-tab="${activeId}"]`);
    if (!row || !tab) return;
    const [box, around] = [tab.getBoundingClientRect(), row.getBoundingClientRect()];
    if (box.left < around.left) row.scrollLeft -= around.left - box.left;
    else if (box.right > around.right) row.scrollLeft += box.right - around.right;
  });

  /** What is wrong with a file, in words. */
  function trouble({ file }: TabState): string {
    if (file.conflict === "changed") return "changed by another program, not being saved";
    if (file.conflict === "missing") return "moved or deleted, not being saved";
    return file.message ?? "";
  }

  function describe(tab: TabState): string {
    const more = trouble(tab) || (tab.file.dirty ? "unsaved changes" : "");
    return more ? `${nameOf(tab.file)}, ${more}` : nameOf(tab.file);
  }

  function tooltip(tab: TabState): string {
    return [tab.file.path ?? tab.file.name, trouble(tab)].filter(Boolean).join("\n");
  }

  /** The focus stays in the page, and the middle button does not start scrolling. */
  function keepFocus(e: MouseEvent): void {
    e.preventDefault();
  }

  function onPointerDown(e: PointerEvent, tab: TabState): void {
    if (e.button === 0) dragged = { id: tab.id, from: e.clientX, moving: false };
  }

  function onPointerMove(e: PointerEvent): void {
    if (!dragged || !row) return;
    // The button was let go outside the window.
    if (!(e.buttons & 1)) {
      dragged = null;
      return;
    }
    if (!dragged.moving && Math.abs(e.clientX - dragged.from) < DRAG_AFTER) return;
    dragged.moving = true;
    const { id } = dragged;
    // As many tabs go before it as have their middle left of the mouse.
    const others = Array.from(row.querySelectorAll<HTMLElement>("[data-tab]")).filter((t) => t.dataset.tab !== String(id));
    const index = others.filter((t) => {
      const box = t.getBoundingClientRect();
      return box.left + box.width / 2 < e.clientX;
    }).length;
    onmove(id, index);
  }

  function onKeyDown(e: KeyboardEvent): void {
    const step = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
    if (!step || e.ctrlKey || e.altKey || e.metaKey) return;
    const buttons = Array.from(row?.querySelectorAll<HTMLElement>("[role=tab]") ?? []);
    const at = buttons.indexOf(document.activeElement as HTMLElement);
    if (at < 0) return;
    e.preventDefault();
    buttons[(at + step + buttons.length) % buttons.length]?.focus();
  }

  /**
   * Lexi's own menu, not a `<select>`: that keeps the focus when it closes without a
   * choice, and the next letter typed would then switch to another file.
   */
  async function toggleList(): Promise<void> {
    if (listShown) {
      list?.close();
      return;
    }
    await endInput();
    const box = listButton?.getBoundingClientRect();
    if (!box) return;
    const items = tabs.map((tab) => ({
      name: `tab-${tab.id}`,
      label: describe(tab),
      checked: tab.id === activeId,
      run: () => onshow(tab.id),
    }));
    await list?.open([items], box.left, box.bottom);
  }

  function onWheel(e: WheelEvent): void {
    if (row && overflows && e.deltaX === 0) row.scrollLeft += e.deltaY;
  }
</script>

<svelte:window onpointermove={onPointerMove} onpointerup={() => (dragged = null)} />

{#if tabs.length > 0}
  <div class="bar">
    <div
      class="row"
      role="tablist"
      aria-label="Open files"
      tabindex="-1"
      bind:this={row}
      bind:clientWidth={width}
      onkeydown={onKeyDown}
      onwheel={onWheel}
    >
      {#each tabs as tab (tab.id)}
        <div
          class={["tab", { active: tab.id === activeId, dragged: dragged?.moving && dragged.id === tab.id }]}
          role="presentation"
          data-tab={tab.id}
          title={tooltip(tab)}
          onpointerdown={(e) => onPointerDown(e, tab)}
          onmousedown={keepFocus}
          onauxclick={(e) => {
            if (e.button === 1) onclose(tab.id);
          }}
          ondblclick={() => onkeep(tab.id)}
        >
          <button
            type="button"
            role="tab"
            class={["name", { temporary: tab.temporary }]}
            aria-selected={tab.id === activeId}
            aria-label={describe(tab)}
            tabindex={tab.id === activeId ? 0 : -1}
            onclick={() => onshow(tab.id)}
          >
            <span class={["mark", { trouble: trouble(tab) !== "" }]} aria-hidden="true"
              >{trouble(tab) ? "!" : tab.file.dirty ? "●" : ""}</span
            >{nameOf(tab.file)}</button
          >
          <button
            type="button"
            class="close"
            aria-label={`Close ${nameOf(tab.file)}`}
            title={`${CLOSE_TAB.label} (${CLOSE_TAB.keys[0]})`}
            tabindex="-1"
            onpointerdown={(e) => {
              if (e.button === 0) e.stopPropagation();
            }}
            onclick={() => onclose(tab.id)}
            ondblclick={(e) => e.stopPropagation()}>✕</button
          >
        </div>
      {/each}
    </div>
    {#if overflows}
      <button
        type="button"
        class="list"
        aria-label="All open files"
        title="All open files"
        aria-haspopup="menu"
        aria-expanded={listShown}
        bind:this={listButton}
        onmousedown={keepFocus}
        onclick={toggleList}>▾</button
      >
    {/if}
    <Menu bind:this={list} bind:shown={listShown} label="All open files" opener={listButton} />
  </div>
{/if}

<style>
  .bar {
    display: flex;
    flex-shrink: 0;
    background: var(--chrome);
    border-bottom: 1px solid var(--border);
  }

  .row {
    display: flex;
    flex: 1;
    min-width: 0;
    overflow-x: auto;
    scrollbar-width: none;
  }

  .row::-webkit-scrollbar {
    display: none;
  }

  .tab {
    display: flex;
    flex-shrink: 0;
    align-items: center;
    max-width: 16rem;
    border-right: 1px solid var(--border);
    color: var(--muted);
    user-select: none;
    -webkit-user-select: none;
    touch-action: none;
  }

  .tab.active {
    background: var(--desk);
    color: var(--text);
    box-shadow: inset 0 2px 0 var(--accent);
  }

  .tab.dragged {
    opacity: 0.6;
  }

  .tab button {
    font: inherit;
    border: none;
    background: transparent;
    color: inherit;
    cursor: pointer;
  }

  .name {
    min-width: 0;
    padding: 0.4rem 0 0.4rem 0.4rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .name.temporary {
    font-style: italic;
  }

  .mark {
    display: inline-block;
    width: 1em;
    margin-right: 0.3em;
    font-size: 0.7em;
    font-style: normal;
    text-align: center;
  }

  .mark.trouble {
    color: #d1242f;
    font-size: 1em;
    font-weight: bold;
    width: 0.7em;
  }

  .close {
    padding: 0.2rem 0.45rem;
    font-size: 0.75rem;
    opacity: 0.6;
  }

  .close:hover {
    opacity: 1;
  }

  .list {
    width: 1.8rem;
    border: none;
    background: var(--chrome);
    color: var(--text);
    font: inherit;
    cursor: pointer;
  }
</style>
