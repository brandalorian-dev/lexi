<script lang="ts">
  // The project's tree, left of the page (M3_PLAN sections 3.4 and 3.5). The rules are in
  // project.ts and projects.ts.
  import { tick, untrack } from "svelte";
  import {
    ARCHIVE,
    CLOSE_PROJECT,
    SETTINGS,
    DELETE,
    isAvailable,
    MOVE_TO,
    NEW_FILE,
    NEW_FOLDER,
    NEW_PROJECT,
    OPEN_ACROSS,
    OPEN_PROJECT,
    RENAME,
    RESTORE,
    SORT,
    type Command,
    type CommandContext,
  } from "./commands";
  import { watchDrag } from "./drag";
  import type { MenuItem } from "./menu";
  import Menu from "./Menu.svelte";
  import {
    canOpen,
    chosenItems,
    dropAt,
    isIn,
    keepRows,
    partsOf,
    problemText,
    rowsOf,
    treeStep,
    type Drop,
    type ItemRow,
    type MoveTo,
    type ProjectItem,
    type Row,
    type Selecting,
  } from "./project";
  import type { ProjectsState } from "./projects";

  interface Props {
    projects: ProjectsState;
    context: CommandContext;
    onselect: (path: string, how: Selecting) => void;
    ontoggle: (path: string) => void;
    /** `stays`: not in the temporary tab. */
    onopen: (item: ProjectItem, stays: boolean) => void;
    /** `away`: the user clicked somewhere else, which keeps the focus. */
    onname: (name: string, away: boolean) => void;
    oncancelname: (away: boolean) => void;
    /** The menu about the selected items opens or closes. */
    onmenu: (open: boolean) => void;
    /** The selected items are being dragged, or no longer. */
    ondrag: (dragging: boolean) => void;
    /** The selected items were dropped there. */
    ondrop: (to: MoveTo) => void;
  }

  let { projects, context, onselect, ontoggle, onopen, onname, oncancelname, onmenu, ondrag, ondrop }: Props = $props();

  const project = $derived(projects.project);
  // Each on its own, so that a mere change of the selection leaves the rows alone.
  const items = $derived(project?.items);
  const open = $derived(projects.open);
  const namingWhat = $derived(projects.naming?.what);
  /** The item that gets another name: the field is in its row. */
  const renamed = $derived(typeof namingWhat === "object" ? namingWhat.path : null);
  const namingAt = $derived(renamed === null ? projects.naming?.place : null);
  let lastRows: Row[] = [];
  const rows = $derived.by(() => (lastRows = keepRows(lastRows, items ? rowsOf(items, open, namingAt) : [])));
  const selected = $derived(projects.selection.items);
  /** The row that Tab goes to. */
  const current = $derived.by(() => {
    const at = projects.selection.current;
    return rows.some((r) => r.item?.path === at) ? at : (rows[0]?.item?.path ?? null);
  });

  let tree: HTMLDivElement | undefined = $state();

  // Only the rows near what shows are in the page, with empty room for the others. With the
  // 2,000 rows of a large project all there, each thing the webview did took longer: opening
  // a file twice as long, closing a dialog five times.
  /** So many rows above and below what shows are there already. */
  const SPARE = 30;
  /** The rows in the page change in steps of so many, not with each one that is scrolled. */
  const STEP = 10;
  /** How high every row is, in rem: the empty room must be as high as the rows it stands for. */
  const ROW_REM = 1.3;
  /** The same in pixels. */
  let rowHeight = $state(ROW_REM * 16);
  /** How far the top of the tree is above that of its pane, and how high the pane is. */
  let above = $state(0);
  let paneHeight = $state(0);
  const from = $derived(Math.floor((above / rowHeight - SPARE) / STEP) * STEP);
  const to = $derived(Math.ceil(((above + paneHeight) / rowHeight + SPARE) / STEP) * STEP);
  /** Rows that stay wherever they are: the one that has or gets the focus, and the field for a name. */
  const kept = $derived(
    rows.flatMap((r, at) => (!r.item || r.item.path === current || r.item.path === renamed ? [at] : [])),
  );
  const parts = $derived(partsOf(rows, from, to, kept));

  const remInPixels = (): number => parseFloat(getComputedStyle(document.documentElement).fontSize);

  function measure(): void {
    const pane = tree?.closest(".pane");
    // Hidden, as in focus mode: what showed last shows again later.
    if (!tree || !pane || pane.clientHeight === 0) return;
    rowHeight = ROW_REM * remInPixels();
    above = pane.getBoundingClientRect().top - tree.getBoundingClientRect().top;
    paneHeight = pane.clientHeight;
  }
  $effect(() => {
    const pane = tree?.closest(".pane");
    if (!pane) return;
    pane.addEventListener("scroll", measure, { passive: true });
    const resized = new ResizeObserver(measure);
    resized.observe(pane);
    return () => {
      pane.removeEventListener("scroll", measure);
      resized.disconnect();
    };
  });
  // What is above the tree may have changed with the rows.
  $effect(() => {
    void rows;
    measure();
  });

  let menu: Menu;
  let menuShown = $state(false);
  let menuButton: HTMLButtonElement | undefined = $state();
  let itemMenu: Menu;
  let itemMenuShown = $state(false);
  $effect(() => {
    if (!itemMenuShown) onmenu(false);
  });

  const rowOf = (path: string | null): HTMLElement | null =>
    tree?.querySelector<HTMLElement>(`[data-path="${CSS.escape(path ?? "")}"]`) ?? null;

  // Each derived, so that any other change of the project does nothing here.
  const goneTo = $derived(projects.selection.current);
  $effect(() => {
    rowOf(goneTo)?.scrollIntoView({ block: "nearest" });
  });

  const focusAsked = $derived(projects.focus);
  $effect(() => {
    if (focusAsked === 0) return;
    void tick().then(() => {
      const row = rowOf(current);
      row?.focus();
      // It may have had the focus already and be somewhere else now.
      row?.scrollIntoView({ block: "nearest" });
    });
  });

  const entry = (command: Command, label = command.label): MenuItem => ({
    name: command.name,
    label,
    keys: command.keys[0],
    disabled: !isAvailable(command, context),
    run: () => command.run(context),
  });
  const newEntries = (): MenuItem[] => [entry(NEW_FILE, "New file…"), entry(NEW_FOLDER)];

  function toggleMenu(): void {
    if (menuShown) {
      menu.close();
      return;
    }
    const groups = [[NEW_PROJECT, OPEN_PROJECT, CLOSE_PROJECT].map((command) => entry(command)), [entry(SETTINGS)]];
    if (project) groups.unshift(newEntries());
    const box = menuButton?.getBoundingClientRect();
    if (box) void menu.open(groups, box.left, box.bottom);
  }

  /** The right-click menu, about the selected items. */
  function onContextMenu(e: MouseEvent): void {
    const byMouse = rightPressed;
    rightPressed = false;
    const row = e.target instanceof Element ? e.target.closest<HTMLElement>("[data-path]") : null;
    const path = row?.dataset.path;
    if (!row || path === undefined) return;
    e.preventDefault();
    // New items go next to this one, also if others are selected with it.
    onselect(path, selected.has(path) ? "go" : "alone");
    onmenu(true);
    row.focus();
    const box = row.getBoundingClientRect();
    const groups = [
      newEntries(),
      [entry(OPEN_ACROSS)],
      [entry(RENAME), entry(MOVE_TO), entry(isAvailable(RESTORE, context) ? RESTORE : ARCHIVE)],
      [entry(DELETE)],
      [entry(SORT)],
    ];
    void itemMenu.open(groups, byMouse ? e.clientX : box.left + 16, byMouse ? e.clientY : box.bottom);
  }

  /** With Shift, the webview would select text from the page up to here. */
  function onRowMouseDown(e: MouseEvent & { currentTarget: HTMLElement }): void {
    if (!e.shiftKey) return;
    e.preventDefault();
    e.currentTarget.focus();
  }

  // Dragging

  /** How long the mouse rests on a closed folder until that opens. */
  const OPENS_AFTER_MS = 700;
  /** The places of the dragged items. */
  let dragged: readonly string[] | null = $state.raw(null);
  let drop: Drop | null = $state.raw(null);
  let cancelDrag: (() => void) | undefined;
  $effect(() => () => cancelDrag?.());

  function onPointerDown(e: PointerEvent, item: ProjectItem): void {
    /** The closed folder under the mouse, and since when. */
    let resting = { path: "", since: 0 };
    cancelDrag = watchDrag(e, {
      scroller: tree?.closest(".pane"),
      start() {
        if (item.fixed || e.ctrlKey || e.shiftKey || e.metaKey) return false;
        // The items of the selection go together, any other one goes alone.
        // Either way it is the current one now: it has the focus, and must stay in the page.
        onselect(item.path, selected.has(item.path) ? "go" : "alone");
        const chosen = chosenItems(rows, projects.selection);
        if (chosen.length === 0 || chosen.some((i) => i.fixed)) return false;
        dragged = chosen.map((i) => i.path);
        ondrag(true);
        return true;
      },
      over(x, y) {
        const at = pointAt(x, y);
        drop = at && items && dragged ? dropAt(items, rows, dragged, at) : null;
        const folder = rows.find((r) => r.item?.path === at?.path);
        const closed = folder?.item && "open" in folder && folder.open === false ? folder.item.path : "";
        const isDragged = dragged?.some((d) => isIn(closed, d)) ?? false;
        if (closed === "" || isDragged || drop?.line) resting = { path: "", since: 0 };
        else if (closed !== resting.path) resting = { path: closed, since: performance.now() };
        else if (performance.now() - resting.since > OPENS_AFTER_MS) {
          resting = { path: "", since: 0 };
          ontoggle(closed);
        }
      },
      drop() {
        const to = drop?.to;
        ondrag(false);
        if (to) ondrop(to);
      },
      end() {
        ondrag(false);
        dragged = null;
        drop = null;
      },
    });
  }

  /** The row at a point of the window; below the tree it is the last one. */
  function pointAt(x: number, y: number): { path: string; part: number; level: number } | null {
    const pane = tree?.closest(".pane")?.getBoundingClientRect();
    if (!tree || !pane || x < pane.left || x > pane.right || y < pane.top || y > pane.bottom) return null;
    const shown = tree.querySelectorAll<HTMLElement>("[data-path]");
    const last = shown[shown.length - 1];
    const under = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-path]");
    const row = under ?? (last && y >= last.getBoundingClientRect().bottom ? last : null);
    if (row?.dataset.path === undefined) return null;
    const box = row.getBoundingClientRect();
    const rem = remInPixels();
    // As the rows are indented below.
    const level = 1 + Math.floor((x - box.left - 0.25 * rem) / (0.9 * rem));
    return { path: row.dataset.path, part: Math.min(1, (y - box.top) / box.height), level };
  }

  /** The classes of a row while something is dragged. A text, which is the same until they change. */
  function dropClasses(path: string): string {
    const at = drop?.path === path ? drop : null;
    const classes = [
      dragged?.includes(path) && "dragged",
      at !== null && at.line === null && "into",
      at?.line?.edge === "above" && "above",
      at?.line?.edge === "below" && "below",
    ];
    return classes.filter(Boolean).join(" ");
  }

  function onClick(e: MouseEvent, item: ProjectItem): void {
    // WebKitGTK can end a right click with a plain one, which would undo the selection.
    // A screen reader clicks without pressing a button.
    if (button !== 0 && e.detail > 0) return;
    // Of a double click with Ctrl or Shift, too, each click counts.
    if (e.shiftKey || e.ctrlKey || e.metaKey) {
      onselect(item.path, e.shiftKey ? "range" : "toggle");
      return;
    }
    onselect(item.path, "alone");
    if (item.kind === "folder") ontoggle(item.path);
    else onopen(item, false);
  }

  function onDoubleClick(e: MouseEvent, item: ProjectItem): void {
    if (item.kind !== "folder" && !e.shiftKey && !e.ctrlKey && !e.metaKey) onopen(item, true);
  }

  // Walking and selecting. The keys of commands come from the command table.
  function onKeyDown(e: KeyboardEvent): void {
    if (e.altKey || e.metaKey || !(e.target instanceof HTMLElement)) return;
    const path = e.target.dataset.path;
    if (path === undefined) return;
    if (e.ctrlKey && !e.shiftKey && (e.key === " " || e.code === "Space")) {
      e.preventDefault();
      if (!e.repeat) onselect(path, "toggle");
      return;
    }
    if (e.ctrlKey || e.shiftKey) {
      if (!["ArrowUp", "ArrowDown", "Home", "End"].includes(e.key)) return;
    } else if (e.key === "Enter") {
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
      onselect(step.go, e.shiftKey ? "range" : e.ctrlKey ? "go" : "alone");
      void tick().then(() => rowOf(step.go)?.focus());
    }
  }

  function onNameKey(e: KeyboardEvent & { currentTarget: HTMLInputElement }): void {
    // Enter and Escape may belong to an input method.
    if (e.isComposing || e.keyCode === 229) return;
    if (e.key === "Enter") {
      e.preventDefault();
      if (!e.repeat) onname(e.currentTarget.value, false);
    } else if (e.key === "Escape") {
      e.preventDefault();
      const isFile = namingWhat === "file";
      oncancelname(false);
      if (isFile) context.view?.focus();
    }
  }

  /** The mouse was pressed just now, which is about to take the focus from a field. */
  let pressed = false;
  /** The button that was pressed last. */
  let button = 0;
  /** It was the right one just now, so the menu comes from the mouse and not from a key. */
  let rightPressed = false;

  function onMouseDown(e: MouseEvent): void {
    button = e.button;
    rightPressed = button === 2;
    pressed = true;
    setTimeout(() => (pressed = false), 0);
  }

  /**
   * A click elsewhere finishes the name, or gives it up if it was refused already. Any other
   * way to lose the focus (a shortcut, another program) leaves the field as it is.
   */
  function onNameBlur(e: FocusEvent & { currentTarget: HTMLInputElement }): void {
    if (!pressed) return;
    if (projects.naming?.error) oncancelname(true);
    else onname(e.currentTarget.value, true);
  }

  let nameField: HTMLInputElement | undefined = $state();
  const asked = $derived(projects.naming?.asked);
  /** The field that has its name in it already. */
  let filled: HTMLInputElement | undefined;
  $effect(() => {
    if (!asked || !nameField) return;
    nameField.focus();
    nameField.scrollIntoView({ block: "nearest" });
    // The item is another object each time the tree is read. That must not take the focus.
    const what = untrack(() => namingWhat);
    if (typeof what !== "object" || filled === nameField) return;
    filled = nameField;
    const { name, kind } = what;
    nameField.value = name;
    // The ending of a picture stays unless the user changes it.
    const dot = kind === "other" ? name.lastIndexOf(".") : 0;
    nameField.setSelectionRange(0, dot > 0 ? dot : name.length);
  });

  const nameLabel = $derived(
    typeof namingWhat === "object" ? `New name of ${namingWhat.name}` : `Name of the new ${namingWhat ?? "file"}`,
  );

  function tooltip(item: ProjectItem): string | undefined {
    if (item.problems.length > 0) return problemText(item.problems);
    if (item.kind === "folderLink") return "A link to another folder. Lexi does not look into it.";
    return item.kind === "folder" || canOpen(item) ? undefined : "Lexi cannot open this kind of file yet.";
  }
</script>

<svelte:window onmousedowncapture={onMouseDown} />

{#snippet itemRow(row: ItemRow, item: ProjectItem)}
  <!-- Each on its own: a row is only touched when one of them is another for that row. With
       2,000 rows, selecting one took 17 ms as long as all of them looked at the selection. -->
  {const isSelected = $derived(selected.has(item.path))}
  {const isCurrent = $derived(item.path === current)}
  {const dropping = $derived(dropClasses(item.path))}
  {const lineLevel = $derived(drop?.path === item.path ? drop.line?.level : undefined)}
  <div
    class={["row", item.kind, { selected: isSelected, closed: !canOpen(item) }, dropping]}
    role="treeitem"
    aria-level={row.level}
    aria-posinset={row.position}
    aria-setsize={row.count}
    aria-expanded={row.open ?? undefined}
    aria-selected={isSelected}
    tabindex={isCurrent ? 0 : -1}
    data-path={item.path}
    title={tooltip(item)}
    style:--level={row.level}
    style:--line-level={lineLevel}
    onmousedown={onRowMouseDown}
    onpointerdown={(e) => onPointerDown(e, item)}
    onclick={(e) => onClick(e, item)}
    ondblclick={(e) => onDoubleClick(e, item)}
    onkeydown={() => {}}
  >
    <span class="arrow" aria-hidden="true">{row.open === null ? "" : row.open ? "▾" : "▸"}</span>
    <span class="name">{item.name}</span>
    {#if item.problems.length > 0}<span class="mark" aria-hidden="true">!</span>{/if}
  </div>
{/snippet}

{#snippet nameRow(level: number)}
  <div class="naming" style:--level={level} role="none" data-keeps-focus>
    <input
      aria-label={nameLabel}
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
<Menu bind:this={itemMenu} bind:shown={itemMenuShown} label="Selected items" />

{#if !project}
  <p class="muted">No project is open.</p>
{:else}
  {#if !project.readable}
    <p class="problem">The project's lexi.yaml cannot be read, so Lexi does not change that file.</p>
  {/if}
  {#if project.problems.length > 0}
    <p class="problem">{problemText(project.problems)}</p>
  {/if}
  <div
    class="tree"
    role="tree"
    aria-label="Files of the project"
    aria-multiselectable="true"
    tabindex="-1"
    data-explorer
    style:--row-height="{ROW_REM}rem"
    bind:this={tree}
    onkeydown={onKeyDown}
    oncontextmenu={onContextMenu}
  >
    {#each parts as part (part.row ? (part.row.item?.path ?? "") : part.key)}
      {#if !part.row}
        <div role="none" style:height="{part.rows * ROW_REM}rem"></div>
      {:else if part.row.item && part.row.item.path !== renamed}
        {@render itemRow(part.row, part.row.item)}
      {:else}
        {@render nameRow(part.row.level)}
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

  /* All of the same height, also those with a name in another script. */
  .row {
    position: relative;
    display: flex;
    align-items: center;
    box-sizing: border-box;
    height: var(--row-height);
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

  .row.dragged {
    opacity: 0.5;
  }

  .row.into {
    background: color-mix(in srgb, var(--accent) 40%, transparent);
  }

  /* Where dragged items land. */
  .row.above::after,
  .row.below::after {
    position: absolute;
    right: 0.5rem;
    left: calc(0.25rem + (var(--line-level) - 1) * 0.9rem);
    height: 2px;
    background: var(--accent);
    content: "";
    pointer-events: none;
  }

  .row.above::after {
    top: -1px;
  }

  .row.below::after {
    bottom: -1px;
  }

  :global(html.dragging *) {
    cursor: grabbing !important;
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
