<script lang="ts">
  // The right-click menu of the page (M2_PLAN section 3.7), from the command table. The
  // arrow keys move in it, Enter chooses and Escape closes it.
  //
  // The focus stays in the page: WebKitGTK would no longer show the selection, and
  // copying needs it there. The menu takes the keys from the window instead.
  import { tick } from "svelte";
  import { CLIPBOARD_COMMANDS, isAvailable, SELECT_ALL, type Command, type CommandContext } from "./commands";

  let { context }: { context: CommandContext } = $props();

  const GROUPS = [CLIPBOARD_COMMANDS, [SELECT_ALL]];
  const itemId = (command: Command): string => `menu-${command.name}`;

  let menu: HTMLDivElement | undefined = $state();
  let shown = $state(false);
  let place = $state({ x: 0, y: 0 });
  /** The commands that can run, as the page was when the menu opened. */
  let usable: readonly Command[] = $state.raw([]);
  let active: Command | null = $state.raw(null);
  /** The key that closed the menu, until it is let go: its repeats are not for the page. */
  let heldKey: string | null = null;

  /** Opens the menu with its corner at a point of the window, or as near as it fits. */
  export async function open(x: number, y: number): Promise<void> {
    usable = GROUPS.flat().filter((c) => isAvailable(c, context));
    active = null;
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
  }

  function close(): void {
    shown = false;
  }

  // Tells assistive technology which item is active, as the focus does not move.
  $effect(() => {
    const page = context.view?.element;
    if (!page || !shown || !active) return;
    page.setAttribute("aria-activedescendant", itemId(active));
    return () => page.removeAttribute("aria-activedescendant");
  });

  function choose(command: Command): void {
    if (!usable.includes(command)) return;
    close();
    command.run(context);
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
    if (next !== undefined) active = usable[next] ?? null;
    else if (e.key === "Escape" || e.key === "Tab") close();
    else if ((e.key === "Enter" || e.key === " ") && active && !e.repeat) choose(active);
    if (!shown) heldKey = e.key;
  }

  function onBlur(): void {
    close();
    heldKey = null;
  }

  function onOutside(e: Event): void {
    if (shown && !(e.target instanceof Node && menu?.contains(e.target))) close();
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
    aria-label="Edit"
    tabindex="-1"
    bind:this={menu}
    style:left="{place.x}px"
    style:top="{place.y}px"
    onmousedown={(e) => e.preventDefault()}
    oncontextmenu={(e) => e.preventDefault()}
  >
    {#each GROUPS as group, i (i)}
      {#if i > 0}<hr />{/if}
      {#each group as command (command.name)}
        <button
          type="button"
          role="menuitem"
          id={itemId(command)}
          class={{ active: command === active }}
          tabindex="-1"
          disabled={!usable.includes(command)}
          onclick={() => choose(command)}
          onpointermove={() => (active = command)}
        >
          <span>{command.label}</span>
          <span class="keys">{command.keys[0]}</span>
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
    min-width: 14rem;
    padding: 0.25rem;
    color: var(--text);
    background: var(--paper);
    border: 1px solid var(--border);
    border-radius: 6px;
    box-shadow: 0 4px 16px var(--shadow);
  }

  button {
    display: flex;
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
