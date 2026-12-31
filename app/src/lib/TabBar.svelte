<script lang="ts" module>
  /** Where a tab goes in a row of tabs: as many go before it as have their middle left of the mouse. */
  export function indexAt(row: Element, id: number, x: number): number {
    const others = Array.from(row.querySelectorAll<HTMLElement>("[data-tab]")).filter((t) => t.dataset.tab !== String(id));
    return others.filter((t) => {
      const box = t.getBoundingClientRect();
      return box.left + box.width / 2 < x;
    }).length;
  }
</script>

<script lang="ts">
  // The row of tabs above the page of a half (M3_PLAN sections 3.3 and 3.9). The rules are in
  // tabs.ts.
  import { CLOSE_TAB, MOVE_ACROSS } from "./commands";
  import { watchDrag } from "./drag";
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
    /** The half is the one that is used. */
    current: boolean;
    canMoveAcross: (id: number) => boolean;
    onmoveacross: (id: number) => void;
    /** A tab is dragged over this point. True if it would go to the other half there. */
    ondrag: (id: number, x: number, y: number) => boolean;
    /** It was let go there, or the drag was cancelled. True if it goes to the other half. */
    ondragend: (id: number, at: { x: number; y: number } | null) => boolean;
    /** Ends what an input method is writing, before the list takes the keys. */
    endInput: () => Promise<void>;
  }

  let {
    tabs,
    active,
    nameOf,
    onshow,
    onclose,
    onkeep,
    onmove,
    current,
    canMoveAcross,
    onmoveacross,
    ondrag,
    ondragend,
    endInput,
  }: Props = $props();

  let row: HTMLDivElement | undefined = $state();
  let width = $state(0);
  let overflows = $state(false);
  let list: Menu | undefined = $state();
  let listButton: HTMLButtonElement | undefined = $state();
  let listShown = $state(false);
  let dragged: number | null = $state(null);
  let tabMenu: Menu | undefined = $state();
  let cancelDrag: (() => void) | undefined;
  /** The button of the mouse that was pressed last. */
  let pressed = 0;
  $effect(() => () => cancelDrag?.());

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

  /** What a tab is called: a view after its file. */
  function labelOf({ file, view }: TabState): string {
    return view ? `${nameOf(file)} · Details` : nameOf(file);
  }

  /** What is wrong with a file, in words. */
  function trouble({ file }: TabState): string {
    if (file.conflict === "changed") return "changed by another program, not being saved";
    if (file.conflict === "missing") return "moved or deleted, not being saved";
    return file.message ?? "";
  }

  function describe(tab: TabState): string {
    const more = trouble(tab) || (tab.file.dirty ? "unsaved changes" : "");
    return more ? `${labelOf(tab)}, ${more}` : labelOf(tab);
  }

  function tooltip(tab: TabState): string {
    return [tab.file.path ?? tab.file.name, trouble(tab)].filter(Boolean).join("\n");
  }

  /** The focus stays in the page, and the middle button does not start scrolling. */
  function keepFocus(e: MouseEvent): void {
    e.preventDefault();
  }

  function onPointerDown(e: PointerEvent, tab: TabState): void {
    const { id } = tab;
    let at = { x: e.clientX, y: e.clientY };
    let dropped = false;
    cancelDrag = watchDrag(e, {
      touch: true,
      start() {
        dragged = id;
        return true;
      },
      over(x, y) {
        at = { x, y };
        if (!ondrag(id, x, y) && row) onmove(id, indexAt(row, id, x));
      },
      drop: () => (dropped = true),
      end() {
        dragged = null;
        if (!ondragend(id, dropped ? at : null) && dropped) onshow(id);
      },
    });
  }

  /**
   * WebKitGTK can end a right click with a plain one, which must not switch or close a tab
   * behind the menu. A screen reader clicks without pressing a button.
   */
  function onClick(e: MouseEvent, run: () => void): void {
    if (pressed === 0 || e.detail === 0) run();
  }

  async function openMenu(e: MouseEvent & { currentTarget: HTMLElement }, { id }: TabState): Promise<void> {
    const box = e.currentTarget.getBoundingClientRect();
    await endInput();
    const items = [
      {
        name: MOVE_ACROSS.name,
        label: MOVE_ACROSS.label,
        // The key is for the tab that shows.
        keys: id === activeId ? MOVE_ACROSS.keys[0] : undefined,
        disabled: !canMoveAcross(id),
        run: () => onmoveacross(id),
      },
      {
        name: CLOSE_TAB.name,
        label: CLOSE_TAB.label,
        keys: id === activeId ? CLOSE_TAB.keys[0] : undefined,
        run: () => onclose(id),
      },
    ];
    await tabMenu?.open([items], box.left, box.bottom);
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

{#if tabs.length > 0}
  <div class="bar">
    <div
      class="row"
      role="tablist"
      aria-label="Open files"
      data-tab-row
      tabindex="-1"
      bind:this={row}
      bind:clientWidth={width}
      onpointerdowncapture={(e) => (pressed = e.button)}
      onkeydown={onKeyDown}
      onwheel={onWheel}
    >
      {#each tabs as tab (tab.id)}
        <div
          class={["tab", { active: tab.id === activeId, current, dragged: dragged === tab.id }]}
          role="presentation"
          data-tab={tab.id}
          title={tooltip(tab)}
          onpointerdown={(e) => onPointerDown(e, tab)}
          onmousedown={keepFocus}
          oncontextmenu={(e) => openMenu(e, tab)}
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
            onclick={(e) => onClick(e, () => onshow(tab.id))}
          >
            <span class={["mark", { trouble: trouble(tab) !== "" }]} aria-hidden="true"
              >{trouble(tab) ? "!" : tab.file.dirty ? "●" : ""}</span
            >{labelOf(tab)}</button
          >
          <button
            type="button"
            class="close"
            aria-label={`Close ${labelOf(tab)}`}
            title={`${CLOSE_TAB.label} (${CLOSE_TAB.keys[0]})`}
            tabindex="-1"
            onpointerdown={(e) => {
              if (e.button === 0) e.stopPropagation();
            }}
            onclick={(e) => onClick(e, () => onclose(tab.id))}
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
    <Menu bind:this={tabMenu} label="Tab" />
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
    box-shadow: inset 0 2px 0 var(--border);
  }

  .tab.active.current {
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
