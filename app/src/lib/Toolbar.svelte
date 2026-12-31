<script lang="ts">
  // The toolbar above the page (M2_PLAN section 3.4). Everything in it comes from the
  // command table. It is one stop for the Tab key, with the arrow keys inside it; F10
  // goes to it and Escape back to the page.
  import {
    ALIGN_COMMANDS,
    FIND,
    HISTORY_COMMANDS,
    INSERT_COMMANDS,
    isAvailable,
    LINK_TO,
    MARK_COMMANDS,
    STYLE_COMMANDS,
    type Command,
    type CommandContext,
  } from "./commands";

  let { context }: { context: CommandContext } = $props();

  /** The style list's place among the controls. */
  const STYLE_LIST = "style";
  const GROUPS = [MARK_COMMANDS, ALIGN_COMMANDS, [...INSERT_COMMANDS, LINK_TO], [FIND]];
  const BUTTONS = [...HISTORY_COMMANDS, ...GROUPS.flat()];

  /** Pictures for the buttons that have no letter, as lines on a 16 by 16 grid. */
  const ICONS: Record<string, string> = {
    undo: "M6 3 3 6l3 3M3 6h6.5a3.5 3.5 0 0 1 0 7H6",
    redo: "M10 3l3 3-3 3M13 6H6.5a3.5 3.5 0 0 0 0 7H10",
    alignLeft: "M2 3.5h12M2 6.5h7M2 9.5h12M2 12.5h7",
    alignCenter: "M2 3.5h12M4.5 6.5h7M2 9.5h12M4.5 12.5h7",
    alignRight: "M2 3.5h12M7 6.5h7M2 9.5h12M7 12.5h7",
    justify: "M2 3.5h12M2 6.5h12M2 9.5h12M2 12.5h12",
    find: "M7 2.5a4.5 4.5 0 1 0 0 9a4.5 4.5 0 1 0 0-9M10.3 10.3 14 14",
    linkTo: "M7 9.5a2.8 2.8 0 0 0 4 0l2-2a2.8 2.8 0 0 0-4-4l-1 1M9 6.5a2.8 2.8 0 0 0-4 0l-2 2a2.8 2.8 0 0 0 4 4l1-1",
    sceneBreak: "M2 3h12M2 13h12M4 8h.01M8 8h.01M12 8h.01",
  };
  const LETTERS: Record<string, string> = { bold: "B", italic: "I", underline: "U", strikethrough: "S" };

  let element: HTMLDivElement;
  /** The control that had the focus last: the one the Tab key stops at. */
  let last = $state(STYLE_LIST);

  const styleUsable = $derived(STYLE_COMMANDS.some((c) => isAvailable(c, context)));
  /** The style of the whole selection, or "" when it has several or none. */
  const style = $derived(STYLE_COMMANDS.find((c) => c.coverage?.(context) === "all")?.name ?? "");
  /** A control that is off cannot be the stop. */
  const stop = $derived.by(() => {
    const usable = (name: string): boolean =>
      name === STYLE_LIST ? styleUsable : BUTTONS.some((c) => c.name === name && isAvailable(c, context));
    return usable(last) ? last : (BUTTONS.find((c) => isAvailable(c, context))?.name ?? "");
  });

  export function focus(): void {
    element.querySelector<HTMLElement>('[tabindex="0"]')?.focus();
  }

  /** Runs a command on the page and goes back to it, as the next key is for the text. */
  async function choose(command: Command): Promise<void> {
    const view = context.view;
    if (!view) {
      // What shows in its place takes the focus itself.
      if (context.viewed && isAvailable(command, context)) command.run(context);
      return;
    }
    if (view.composing) await view.finishComposition();
    if (isAvailable(command, context)) command.run(context);
    if (!command.movesFocus) view.focus();
  }

  async function chooseStyle(list: HTMLSelectElement): Promise<void> {
    const command = STYLE_COMMANDS.find((c) => c.name === list.value);
    if (command) await choose(command);
    // The list shows the page's state, also if the command could not run.
    list.value = style;
  }

  /**
   * A key is being handled in the style list. A key that changes the closed list (an
   * arrow, a letter) only moves through the styles, and Enter applies the one shown:
   * otherwise the first style on the way would be applied.
   */
  let listKey = false;

  function onListKey(e: KeyboardEvent): void {
    const list = e.currentTarget as HTMLSelectElement;
    if (e.key === "Enter") {
      e.preventDefault();
      if (e.type === "keydown" && !e.repeat) void chooseStyle(list);
      return;
    }
    // The list changes before the next task. A choice from its open menu comes later.
    listKey = true;
    setTimeout(() => (listKey = false), 0);
  }

  function onListChange(list: HTMLSelectElement): void {
    if (!listKey) void chooseStyle(list);
  }

  /** Pressing the mouse in the toolbar must not take the focus from the page. */
  function onMouseDown(e: MouseEvent): void {
    if (!(e.target instanceof Element && e.target.closest("select"))) e.preventDefault();
  }

  function onKeyDown(e: KeyboardEvent): void {
    if (e.ctrlKey || e.metaKey || e.altKey || e.shiftKey) return;
    if (e.key === "Escape") {
      e.preventDefault();
      (context.view ?? context.viewed)?.focus();
      return;
    }
    const controls = Array.from(element.querySelectorAll<HTMLElement>("button:enabled, select:enabled"));
    const at = controls.indexOf(document.activeElement as HTMLElement);
    const count = controls.length;
    const next = { ArrowLeft: (at - 1 + count) % count, ArrowRight: (at + 1) % count, Home: 0, End: count - 1 }[e.key];
    if (at < 0 || next === undefined) return;
    e.preventDefault();
    controls[next]?.focus();
  }

  function tooltip(command: Command): string {
    return `${command.label} (${command.keys.join(" or ")})`;
  }

  /** The keys as assistive technology expects them. */
  function ariaKeys(command: Command): string {
    return command.keys.map((k) => k.replace("Ctrl", "Control")).join(" ");
  }

  function pressed(command: Command): boolean | "mixed" | undefined {
    const coverage = command.coverage?.(context);
    return coverage && (coverage === "some" ? "mixed" : coverage === "all");
  }
</script>

{#snippet button(command: Command)}
  <button
    type="button"
    class={command.name}
    aria-label={command.label}
    aria-keyshortcuts={ariaKeys(command)}
    aria-pressed={pressed(command)}
    title={tooltip(command)}
    tabindex={stop === command.name ? 0 : -1}
    disabled={!isAvailable(command, context)}
    onfocus={() => (last = command.name)}
    onclick={() => choose(command)}
  >
    {#if LETTERS[command.name]}
      <span aria-hidden="true">{LETTERS[command.name]}</span>
    {:else}
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d={ICONS[command.name]} /></svg>
    {/if}
  </button>
{/snippet}

<!-- The keys are for the controls inside; the toolbar itself never has the focus. -->
<!-- svelte-ignore a11y_interactive_supports_focus -->
<div
  class="toolbar"
  role="toolbar"
  aria-label="Formatting"
  bind:this={element}
  onkeydown={onKeyDown}
  onmousedown={onMouseDown}
>
  <div class="group">
    {#each HISTORY_COMMANDS as command (command.name)}{@render button(command)}{/each}
  </div>
  <div class="group">
    <select
      aria-label="Paragraph style"
      title="Paragraph style"
      tabindex={stop === STYLE_LIST ? 0 : -1}
      disabled={!styleUsable}
      value={style}
      onfocus={() => (last = STYLE_LIST)}
      onkeydown={onListKey}
      onkeypress={onListKey}
      onchange={(e) => onListChange(e.currentTarget)}
      onblur={(e) => (e.currentTarget.value = style)}
    >
      <option value="" hidden>{styleUsable ? "Several styles" : "No style"}</option>
      {#each STYLE_COMMANDS as command (command.name)}
        <option value={command.name} title={tooltip(command)}>{command.label}</option>
      {/each}
    </select>
  </div>
  {#each GROUPS as group, i (i)}
    <div class="group">
      {#each group as command (command.name)}{@render button(command)}{/each}
    </div>
  {/each}
</div>

<style>
  .toolbar {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 0.25rem 0.75rem;
    padding: 0.3rem 0.75rem;
    background: var(--chrome);
    border-bottom: 1px solid var(--border);
  }

  .group {
    display: flex;
    gap: 0.15rem;
  }

  button,
  select {
    font: inherit;
    height: 1.9rem;
    box-sizing: border-box;
    border: 1px solid transparent;
    border-radius: 6px;
    background: transparent;
    color: var(--text);
    cursor: pointer;
  }

  button {
    display: grid;
    place-items: center;
    width: 2rem;
    padding: 0;
  }

  select {
    min-width: 9rem;
    padding: 0 0.4rem;
    border-color: var(--border);
    background: var(--paper);
  }

  button:hover:enabled {
    border-color: var(--border);
    background: var(--paper);
  }

  button[aria-pressed="true"] {
    background: var(--accent);
    color: var(--accent-text);
  }

  button[aria-pressed="true"]:hover {
    background: var(--accent);
  }

  /* On in part of the selection. */
  button[aria-pressed="mixed"] {
    border: 1px dashed var(--accent);
  }

  /* Not :focus-visible: WebKit does not count focus that F10 or an arrow key moved.
     The mouse never gives a button the focus. */
  button:focus,
  select:focus {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  button:disabled,
  select:disabled {
    opacity: 0.4;
    /* The toolbar gets the mouse instead; a disabled control would take the focus
       from the page without an event. */
    pointer-events: none;
  }

  svg {
    width: 16px;
    height: 16px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .sceneBreak svg {
    stroke-width: 1.8;
  }

  .bold {
    font-weight: 700;
  }

  .italic {
    font-style: italic;
    font-family: Georgia, Gelasio, serif;
  }

  .underline {
    text-decoration: underline;
  }

  .strikethrough {
    text-decoration: line-through;
  }
</style>
