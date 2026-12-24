<script lang="ts">
  // A menu that opens at a point of the window: the right-click menu of the page and the
  // list of all open files. The arrow keys move in it, Enter chooses and Escape closes it.
  //
  // The focus stays where it was, mostly in the page: WebKitGTK would no longer show the
  // selection, and copying needs it there. The menu takes the keys from the window instead.
  import { tick } from "svelte";
  import type { MenuGroups, MenuItem } from "./menu";

  interface Props {
    label: string;
    /** The button that opens and closes the menu, if there is one. */
    opener?: HTMLElement | undefined;
    shown?: boolean;
  }

  let { label, opener, shown = $bindable(false) }: Props = $props();

  const itemId = (item: MenuItem): string => `menu-${item.name}`;

  let menu: HTMLDivElement | undefined = $state();
  let place = $state({ x: 0, y: 0 });
  /** The items as they were when the menu opened. */
  let groups: MenuGroups = $state.raw([]);
  const usable = $derived(groups.flat().filter((item) => !item.disabled));
  let active: MenuItem | null = $state.raw(null);
  /** What has the focus while the menu is open. */
  let focused: Element | null = $state.raw(null);
  /** The key that closed the menu, until it is let go: its repeats are not for the page. */
  let heldKey: string | null = null;

  /**
   * Opens the menu with its corner at a point of the window, or as near as it fits. It
   * starts at the item that is checked, if there is one.
   */
  export async function open(items: MenuGroups, x: number, y: number): Promise<void> {
    groups = items;
    active = usable.find((item) => item.checked) ?? null;
    focused = document.activeElement;
    place = { x, y };
    shown = true;
    await tick();
    if (!menu) return;
    const { width, height } = menu.getBoundingClientRect();
    place = {
      x: Math.max(0, Math.min(x, window.innerWidth - width)),
      // The caret, where the menu key opens it, can be scrolled out of the window.
      y: Math.max(0, Math.min(y + height > window.innerHeight ? y - height : y, window.innerHeight - height)),
    };
    showActive();
  }

  export function close(): void {
    shown = false;
  }

  function showActive(): void {
    if (active) document.getElementById(itemId(active))?.scrollIntoView({ block: "nearest" });
  }

  // Tells assistive technology which item is active, as the focus does not move.
  $effect(() => {
    const owner = focused;
    if (!owner || !shown || !active) return;
    owner.setAttribute("aria-activedescendant", itemId(active));
    return () => owner.removeAttribute("aria-activedescendant");
  });

  function choose(item: MenuItem): void {
    close();
    item.run();
  }

  function onKeyDown(e: KeyboardEvent): void {
    if (!shown) {
      if (e.key === heldKey) {
        e.preventDefault();
        e.stopPropagation();
      } else heldKey = null;
      return;
    }
    // The page and its shortcuts wait until the menu is closed.
    e.preventDefault();
    e.stopPropagation();
    const at = active ? usable.indexOf(active) : -1;
    const count = usable.length;
    const next = {
      ArrowDown: (at + 1) % count,
      ArrowUp: at < 0 ? count - 1 : (at - 1 + count) % count,
      Home: 0,
      End: count - 1,
    }[e.key];
    if (next !== undefined) {
      active = usable[next] ?? null;
      showActive();
    } else if (e.key === "Escape" || e.key === "Tab") close();
    else if ((e.key === "Enter" || e.key === " ") && active && !e.repeat) choose(active);
    if (!shown) heldKey = e.key;
  }

  function onBlur(): void {
    close();
    heldKey = null;
  }

  function onOutside(e: Event): void {
    if (!shown || !(e.target instanceof Node)) return;
    if (!menu?.contains(e.target) && !opener?.contains(e.target)) close();
  }
</script>

<svelte:window
  onblur={onBlur}
  onresize={close}
  onkeydowncapture={onKeyDown}
  onkeyupcapture={() => (heldKey = null)}
  onmousedowncapture={onOutside}
  onwheelcapture={onOutside}
/>

{#if shown}
  <div
    class="menu"
    role="menu"
    aria-label={label}
    tabindex="-1"
    bind:this={menu}
    style:left="{place.x}px"
    style:top="{place.y}px"
    onmousedown={(e) => e.preventDefault()}
    oncontextmenu={(e) => e.preventDefault()}
  >
    {#each groups as group, i (i)}
      {#if i > 0}<hr />{/if}
      {#each group as item (item.name)}
        <button
          type="button"
          role={item.checked === undefined ? "menuitem" : "menuitemradio"}
          aria-checked={item.checked}
          id={itemId(item)}
          class={{ active: item === active }}
          tabindex="-1"
          disabled={item.disabled}
          onclick={() => choose(item)}
          onpointermove={() => (active = item)}
        >
          <span class={["label", { checked: item.checked }]}>{item.label}</span>
          {#if item.keys}<span class="keys">{item.keys}</span>{/if}
        </button>
      {/each}
    {/each}
  </div>
{/if}

<style>
  .menu {
    position: fixed;
    z-index: 10;
    display: flex;
    flex-direction: column;
    box-sizing: border-box;
    min-width: 14rem;
    max-width: 32rem;
    max-height: 100vh;
    overflow-y: auto;
    padding: 0.25rem;
    color: var(--text);
    background: var(--paper);
    border: 1px solid var(--border);
    border-radius: 6px;
    box-shadow: 0 4px 16px var(--shadow);
  }

  button {
    display: flex;
    flex-shrink: 0;
    justify-content: space-between;
    gap: 2rem;
    padding: 0.3rem 0.6rem;
    font: inherit;
    font-size: 0.85rem;
    color: inherit;
    text-align: left;
    background: transparent;
    border: none;
    border-radius: 4px;
  }

  button.active {
    color: var(--accent-text);
    background: var(--accent);
  }

  button:disabled {
    opacity: 0.45;
  }

  .label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .label.checked {
    font-weight: 600;
  }

  .keys {
    opacity: 0.7;
  }

  hr {
    width: 100%;
    margin: 0.25rem 0;
    border: none;
    border-top: 1px solid var(--border);
  }
</style>
