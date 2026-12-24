<script lang="ts">
  // The project's tree, left of the page (M3_PLAN sections 3.4 and 3.5). The rules are in
  // project.ts and projects.ts.
  import { tick } from "svelte";
  import { CLOSE_PROJECT, isAvailable, NEW_PROJECT, OPEN_PROJECT, type CommandContext } from "./commands";
  import Menu from "./Menu.svelte";
  import { canOpen, problemText, rowsOf, treeStep, type ItemRow, type ProjectItem } from "./project";
  import type { ProjectsState } from "./projects";

  interface Props {
    projects: ProjectsState;
    context: CommandContext;
    onselect: (path: string) => void;
    ontoggle: (path: string) => void;
    /** `stays`: not in the temporary tab. */
    onopen: (item: ProjectItem, stays: boolean) => void;
    onname: (name: string) => void;
    oncancelname: () => void;
  }

  let { projects, context, onselect, ontoggle, onopen, onname, oncancelname }: Props = $props();

  const project = $derived(projects.project);
  // Each on its own, so that a mere change of the selection leaves the rows alone.
  const items = $derived(project?.items);
  const open = $derived(projects.open);
  const namingAt = $derived(projects.naming?.place);
  const rows = $derived(items ? rowsOf(items, open, namingAt) : []);
  /** The row that Tab goes to. */
  const current = $derived(
    rows.some((r) => r.item?.path === projects.selected) ? projects.selected : (rows[0]?.item?.path ?? null),
  );

  let tree: HTMLDivElement | undefined = $state();
  let menu: Menu;
  let menuShown = $state(false);
  let menuButton: HTMLButtonElement | undefined = $state();

  const rowOf = (path: string | null): HTMLElement | null =>
    tree?.querySelector<HTMLElement>(`[data-path="${CSS.escape(path ?? "")}"]`) ?? null;

  $effect(() => {
    rowOf(projects.selected)?.scrollIntoView({ block: "nearest" });
  });

  function toggleMenu(): void {
    if (menuShown) {
      menu.close();
      return;
    }
    const items = [NEW_PROJECT, OPEN_PROJECT, CLOSE_PROJECT].map((command) => ({
      name: command.name,
      label: command.label,
      keys: command.keys[0],
      disabled: !isAvailable(command, context),
      run: () => command.run(context),
    }));
    const box = menuButton?.getBoundingClientRect();
    if (box) void menu.open([items], box.left, box.bottom);
  }

  function onClick(item: ProjectItem): void {
    onselect(item.path);
    if (item.kind === "folder") ontoggle(item.path);
    else onopen(item, false);
  }

  function onKeyDown(e: KeyboardEvent): void {
    if (e.ctrlKey || e.altKey || e.metaKey || e.shiftKey || !(e.target instanceof HTMLElement)) return;
    const path = e.target.dataset.path;
    if (path === undefined) return;
    if (e.key === "Enter") {
      const item = rows.find((r) => r.item?.path === path)?.item;
      e.preventDefault();
      if (item?.kind === "folder") ontoggle(path);
      else if (item && !e.repeat) onopen(item, true);
      return;
    }
    const step = treeStep(rows, path, e.key);
    if (!step && !e.key.startsWith("Arrow")) return;
    e.preventDefault();
    if (!step) return;
    if ("toggle" in step) ontoggle(step.toggle);
    else {
      onselect(step.go);
      void tick().then(() => rowOf(step.go)?.focus());
    }
  }

  function onNameKey(e: KeyboardEvent & { currentTarget: HTMLInputElement }): void {
    // Enter and Escape may belong to an input method.
    if (e.isComposing || e.keyCode === 229) return;
    if (e.key === "Enter") {
      e.preventDefault();
      if (!e.repeat) onname(e.currentTarget.value);
    } else if (e.key === "Escape") {
      e.preventDefault();
      oncancelname();
      context.view?.focus();
    }
  }

  /** The mouse was pressed just now, which is about to take the focus from a field. */
  let pressed = false;

  function onMouseDown(): void {
    pressed = true;
    setTimeout(() => (pressed = false), 0);
  }

  /**
   * A click elsewhere finishes the name, or gives it up if it was refused already. Any other
   * way to lose the focus (a shortcut, another program) leaves the field as it is.
   */
  function onNameBlur(e: FocusEvent & { currentTarget: HTMLInputElement }): void {
    if (!pressed) return;
    if (projects.naming?.error) oncancelname();
    else onname(e.currentTarget.value);
  }

  let nameField: HTMLInputElement | undefined = $state();
  const asked = $derived(projects.naming?.asked);
  $effect(() => {
    if (!asked || !nameField) return;
    nameField.focus();
    nameField.scrollIntoView({ block: "nearest" });
  });

  function tooltip(item: ProjectItem): string | undefined {
    if (item.problems.length > 0) return problemText(item.problems);
    if (item.kind === "folderLink") return "A link to another folder. Lexi does not look into it.";
    return item.kind === "folder" || canOpen(item) ? undefined : "Lexi cannot open this kind of file yet.";
  }
</script>

<svelte:window onmousedowncapture={onMouseDown} />

{#snippet itemRow(row: ItemRow, item: ProjectItem)}
  <div
    class={["row", item.kind, { selected: item.path === projects.selected, closed: !canOpen(item) }]}
    role="treeitem"
    aria-level={row.level}
    aria-posinset={row.position}
    aria-setsize={row.count}
    aria-expanded={row.open ?? undefined}
    aria-selected={item.path === projects.selected}
    tabindex={item.path === current ? 0 : -1}
    data-path={item.path}
    title={tooltip(item)}
    style:--level={row.level}
    onclick={() => onClick(item)}
    ondblclick={() => item.kind !== "folder" && onopen(item, true)}
    onkeydown={() => {}}
  >
    <span class="arrow" aria-hidden="true">{row.open === null ? "" : row.open ? "▾" : "▸"}</span>
    <span class="name">{item.name}</span>
    {#if item.problems.length > 0}<span class="mark" aria-hidden="true">!</span>{/if}
  </div>
{/snippet}

<div class="head">
  <h2 title={project?.root}>{project?.name ?? "Project"}</h2>
  <button
    type="button"
    aria-label="Project menu"
    title="Project menu"
    aria-haspopup="menu"
    aria-expanded={menuShown}
    bind:this={menuButton}
    onmousedown={(e) => e.preventDefault()}
    onclick={toggleMenu}>⋯</button
  >
</div>
<Menu bind:this={menu} bind:shown={menuShown} label="Project" opener={menuButton} />

{#if !project}
  <p class="muted">No project is open.</p>
{:else}
  {#if !project.readable}
    <p class="problem">The project's lexi.yaml cannot be read, so Lexi does not change that file.</p>
  {/if}
  {#if project.problems.length > 0}
    <p class="problem">{problemText(project.problems)}</p>
  {/if}
  <div class="tree" role="tree" aria-label="Files of the project" tabindex="-1" bind:this={tree} onkeydown={onKeyDown}>
    {#each rows as row (row.item?.path ?? "")}
      {#if row.item}
        {@render itemRow(row, row.item)}
      {:else}
        <div class="naming" style:--level={row.level} role="none" data-keeps-focus>
          <input
            aria-label="Name of the new file"
            aria-invalid={projects.naming?.error != null}
            aria-describedby="naming-error"
            placeholder="Name"
            spellcheck="false"
            bind:this={nameField}
            onkeydown={onNameKey}
            onblur={onNameBlur}
          />
          <p id="naming-error" class="problem" role="alert">{projects.naming?.error ?? ""}</p>
        </div>
      {/if}
    {/each}
  </div>
{/if}

<style>
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    margin-bottom: 0.5rem;
  }

  h2 {
    margin: 0;
    overflow: hidden;
    font-size: 0.95rem;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .head button {
    flex-shrink: 0;
    font: inherit;
    padding: 0 0.4rem;
    color: inherit;
    background: transparent;
    border: 1px solid transparent;
    border-radius: 4px;
    cursor: pointer;
  }

  .head button:hover,
  .head button[aria-expanded="true"] {
    border-color: var(--border);
  }

  .tree {
    margin: 0 -0.75rem;
    outline: none;
  }

  .row,
  .naming {
    padding: 0.15rem 0.5rem 0.15rem calc(0.25rem + (var(--level) - 1) * 0.9rem);
  }

  .row {
    display: flex;
    align-items: center;
    cursor: pointer;
    user-select: none;
    -webkit-user-select: none;
  }

  .row:hover {
    background: color-mix(in srgb, var(--text) 7%, transparent);
  }

  .row.selected {
    background: color-mix(in srgb, var(--accent) 22%, transparent);
  }

  .row:focus {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }

  .row.closed:not(.folder) .name {
    color: var(--muted);
  }

  .arrow {
    flex-shrink: 0;
    width: 1.1rem;
    color: var(--muted);
    text-align: center;
  }

  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: pre;
  }

  .mark {
    margin-left: 0.4rem;
    color: #d1242f;
    font-weight: bold;
  }

  .naming input {
    box-sizing: border-box;
    width: calc(100% - 1.1rem);
    margin-left: 1.1rem;
    font: inherit;
    color: var(--text);
    background: var(--paper);
    border: 1px solid var(--accent);
    border-radius: 4px;
  }

  .problem {
    margin: 0.2rem 0 0.4rem 0;
    font-size: 0.85rem;
    color: #d1242f;
  }

  .naming .problem {
    margin: 0 0 0 1.1rem;
  }

  .muted {
    color: var(--muted);
  }
</style>
