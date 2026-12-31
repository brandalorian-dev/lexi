<script lang="ts">
  // The cards of a folder, or of everything below it in sections (M4_PLAN section 3.10). The rules are in cards.ts, and what is done with
  // the cards in projects.ts, as for the tree.
  import { onDestroy, onMount, tick, untrack } from "svelte";
  import AbstractField from "./AbstractField.svelte";
  import type { CardData } from "./card";
  import {
    aboutOf,
    cardDropAt,
    cardStep,
    crumbsOf,
    dropInto,
    endDropAt,
    everythingIn,
    fits,
    hasAbout,
    hasTag,
    headDropAt,
    isSameAbout,
    nearestTo,
    NO_ABOUT,
    showsInside,
    tagsOn,
    withSections,
    type About,
    type AboutChange,
    type CardDrop,
  } from "./cards";
  import { EDIT_ABSTRACT, type CommandContext } from "./commands";
  import { watchDrag } from "./drag";
  import { itemEntries, newEntries } from "./explorerMenu";
  import Menu from "./Menu.svelte";
  import NameField from "./NameField.svelte";
  import { canOpen, findItem, isIn, problemText, type MoveTo, type ProjectItem, type Selecting } from "./project";
  import type { ProjectsState } from "./projects";
  import type { OpenDocument } from "./editor/document";

  interface Props {
    projects: ProjectsState;
    context: CommandContext;
    /** The place of the folder in the project. */
    folder: string;
    /** They are in the half of the window that is used. What the user does there is only for these. */
    used: boolean;
    /** The file of the selected card, once it is open, and its document. */
    path: string | null;
    document: Pick<OpenDocument, "metadata" | "watch" | "setAbout"> | undefined;
    /** Goes up when something in the index has changed. */
    indexed: number;
    readCards: (paths: readonly string[]) => Promise<CardData[]>;
    onselect: (path: string, how: Selecting) => void;
    onopen: (item: ProjectItem) => void;
    /** Shows the cards of another folder in place of these. */
    onfolder: (path: string) => void;
    /** Shows everything below the folder, or only what is right in it. */
    onwhole: (whole: boolean) => void;
    /** Closes the section of a folder, or opens it. */
    onsection: (path: string) => void;
    onname: (name: string, away: boolean) => void;
    oncancelname: (away: boolean) => void;
    /** What has been typed of a name so far. */
    ontypedname: (name: string) => void;
    /** Returns why it could not, if so. */
    onabout: (path: string, change: AboutChange) => Promise<string | null>;
    onendabstract: (away: boolean) => void;
    /** It could not, and the cards are not there any more to say so. */
    onlost: (path: string, message: string) => void;
    /** An abstract that could not be saved is given up, or is saved in the open document. */
    ongiveup: (path: string) => void;
    /**
     * Only these cards of the folder show; no other one stays selected. `around`: the headings
     * among them that show only because of a card below them.
     */
    onhide: (folder: string, shown: ReadonlySet<string>, around: ReadonlySet<string>) => void;
    /** The user goes on in the cards. */
    onuse: () => void;
    onmenu: (open: boolean) => void;
    ondrag: (dragging: boolean) => void;
    ondrop: (to: MoveTo) => void;
  }

  let {
    projects,
    context,
    folder,
    used,
    path: openPath,
    document: opened,
    indexed,
    readCards,
    onselect,
    onopen,
    onfolder,
    onwhole,
    onsection,
    onname,
    oncancelname,
    ontypedname,
    onabout,
    onendabstract,
    onlost,
    ongiveup,
    onhide,
    onuse,
    onmenu,
    ondrag,
    ondrop,
  }: Props = $props();

  // Each on its own, so that a mere change of the selection leaves the cards alone.
  const tree = $derived(projects.project?.items);
  const here = $derived(tree ? findItem(tree, folder) : null);
  const crumbs = $derived(tree ? crumbsOf(tree, folder) : []);
  const inside = $derived(here?.items ?? []);
  const sections = $derived(projects.sections);
  const { whole, closed } = $derived(sections);
  /** All that can have a card here, also in closed sections. */
  const items = $derived(whole ? everythingIn(inside) : inside);
  const selected = $derived(projects.selection.items);
  const naming = $derived(used && projects.naming?.at === "cards" && showsInside(folder, projects.naming.place.folder, sections) ? projects.naming : null);
  const renamed = $derived(typeof naming?.what === "object" ? naming.what.path : null);
  const writing = $derived(used ? (projects.writing?.path ?? null) : null);

  // What the files say about themselves

  /** The index hears of a change a little later than the user makes it. */
  const AHEAD_MS = 3_000;
  /** Changes in the project come in one after the other. */
  const AGAIN_MS = 100;

  let cards: ReadonlyMap<string, CardData> = $state.raw(new Map());
  /** What was changed here, until the index says the same. */
  let ahead: ReadonlyMap<string, About> = $state.raw(new Map());
  /** Of the open document, as it is now. */
  let live: { path: string; about: About } | null = $state.raw(null);

  const files = $derived(JSON.stringify(items.flatMap((i) => (i.kind === "text" ? [i.path] : []))));
  let asked = 0;
  let askedFor = "";
  $effect(() => {
    void indexed;
    const wanted = files;
    const look = (): void => {
      const turn = ++asked;
      askedFor = wanted;
      readCards(JSON.parse(wanted) as string[])
        .then((read) => {
          if (turn !== asked) return;
          cards = new Map(read.map((card) => [card.file.path, card]));
          const isBehind = ([path, about]: readonly [string, About]): boolean => {
            const item = items.find((i) => i.path === path);
            return item !== undefined && !isSameAbout(aboutOf(item, cards), about);
          };
          if (ahead.size > 0) ahead = new Map([...ahead].filter(isBehind));
        })
        .catch((error: unknown) => console.error("lexi: the cards could not be read", error));
    };
    if (wanted !== askedFor) {
      look();
      return;
    }
    const timer = setTimeout(look, AGAIN_MS);
    return () => clearTimeout(timer);
  });

  function goAhead(path: string, about: About): void {
    ahead = new Map([...ahead, [path, about]]);
    setTimeout(() => {
      if (ahead.get(path) === about) ahead = new Map([...ahead].filter(([p]) => p !== path));
    }, AHEAD_MS);
  }

  $effect(() => {
    if (!opened || openPath === null) return;
    const [path, shown] = [openPath, opened];
    const look = (): void => {
      const { metadata } = shown;
      const about = { summary: metadata?.summary?.trim() ?? "", tags: metadata?.tags ?? [] };
      if (live?.path !== path || !isSameAbout(live.about, about)) live = { path, about };
    };
    untrack(look);
    // Only this card's field is about that document.
    const stop = shown.watch(look, { contains: (node) => cardAt(path)?.contains(node) ?? false });
    return () => {
      stop();
      // It is saved now, and the index has not read it yet.
      if (live) goAhead(live.path, live.about);
      live = null;
    };
  });

  const last = $derived(projects.last);
  $effect(() => {
    // Undone, for example: what the index says counts again.
    void last;
    ahead = new Map();
  });

  const abouts = $derived(new Map(items.map((item) => [item.path, ahead.get(item.path) ?? aboutOf(item, cards)])));
  const aboutFor = (path: string): About => (live?.path === path ? live.about : (abouts.get(path) ?? NO_ABOUT));

  // Tags

  let wanted: readonly string[] = $state.raw([]);
  const tags = $derived(tagsOn(items.map((i) => aboutFor(i.path))));
  /** The chosen ones that a card still has. */
  const chosen = $derived(wanted.filter((tag) => hasTag(tags.map((t) => t.tag), tag)));
  /** The items that have them; null for all. */
  const having = $derived(chosen.length === 0 ? null : new Set(items.filter((i) => fits(aboutFor(i.path), chosen)).map((i) => i.path)));
  /** With the sections they are in. */
  const fitting = $derived(having && withSections(having, folder));
  const aroundIn = (shown: Iterable<string>): Set<string> =>
    new Set(having && whole ? [...shown].filter((p) => !having.has(p) && items.some((i) => i.path === p && i.kind === "folder")) : []);
  /** With what the user selects or makes after choosing the tags: they must see what a command is about. */
  const visible = $derived.by(() => {
    if (!fitting) return null;
    const { current } = projects.selection;
    return withSections([...fitting, ...selected, ...(current === null ? [] : [current]), ...(naming ? [naming.place.folder] : [])], folder);
  });
  const shownIn = (inside: readonly ProjectItem[]): readonly ProjectItem[] => (visible ? inside.filter((i) => visible.has(i.path)) : inside);
  const isOpen = (item: ProjectItem): boolean => whole && item.kind === "folder" && !closed.has(item.path);
  /** From the first to the last. */
  const shown = $derived.by(() => {
    const add = (inside: readonly ProjectItem[]): ProjectItem[] =>
      shownIn(inside).flatMap((item) => (isOpen(item) ? [item, ...add(item.items)] : [item]));
    return add(inside);
  });
  const paths = $derived(shown.map((i) => i.path));
  /** The card that Tab goes to. */
  const current = $derived.by(() => {
    const at = projects.selection.current;
    return at !== null && paths.includes(at) ? at : (paths[0] ?? null);
  });

  $effect(() => {
    if (!used) return;
    const [place, all] = [folder, new Set(paths)];
    const around = aroundIn(all);
    untrack(() => onhide(place, all, around));
  });

  function choose(tag: string): void {
    wanted = hasTag(chosen, tag) ? chosen.filter((t) => !hasTag([tag], t)) : [...chosen, tag];
    const left = fitting ?? new Set(items.map((i) => i.path));
    onhide(folder, left, aroundIn(left));
  }

  // The focus

  let grid: HTMLDivElement | undefined = $state();
  let page: HTMLElement;

  const cardAt = (path: string | null): HTMLElement | null =>
    grid?.querySelector<HTMLElement>(`[data-card="${CSS.escape(path ?? "")}"]`) ?? null;

  function focusCard(): void {
    const card = cardAt(current);
    card?.focus({ preventScroll: true });
    card?.scrollIntoView({ block: "nearest" });
  }

  onMount(() => {
    const view = page.closest<HTMLElement>("[data-view]");
    // The keys are about a card.
    const onFocus = (e: FocusEvent): void => {
      if (e.target === view) focusCard();
    };
    view?.addEventListener("focus", onFocus);
    return () => view?.removeEventListener("focus", onFocus);
  });

  const focusAsked = $derived(projects.focus);
  /** The one before this view was there was for something else. */
  let focusDone: number | undefined;
  $effect(() => {
    const isNew = focusDone !== undefined && focusDone !== focusAsked;
    focusDone = focusAsked;
    if (isNew) void tick().then(() => used && projects.inCards && focusCard());
  });

  const goneTo = $derived(projects.selection.current);
  $effect(() => {
    cardAt(goneTo)?.scrollIntoView({ block: "nearest" });
  });

  // Walking and selecting. The keys of commands come from the command table.

  /** The cards that stand next to each other. The heading of a section has a line of its own. */
  function linesNow(): string[][] {
    const lines: string[][] = [];
    let last: number | null = null;
    for (const card of grid?.querySelectorAll<HTMLElement>("[data-card]") ?? []) {
      const { top } = card.getBoundingClientRect();
      if (last === null || Math.abs(top - last) > 1) lines.push([]);
      last = top;
      lines.at(-1)?.push(card.dataset.card ?? "");
    }
    return lines;
  }

  function open(item: ProjectItem): void {
    if (item.kind === "folder") onfolder(item.path);
    else onopen(item);
  }

  const itemAt = (path: string | undefined): ProjectItem | undefined => shown.find((i) => i.path === path);

  function onKeyDown(e: KeyboardEvent): void {
    if (e.altKey || e.metaKey || !(e.target instanceof HTMLElement)) return;
    const path = e.target.dataset.card;
    const item = itemAt(path);
    if (path === undefined || !item) return;
    if (e.ctrlKey && !e.shiftKey && (e.key === " " || e.code === "Space")) {
      e.preventDefault();
      if (!e.repeat) onselect(path, "toggle");
      return;
    }
    if (!e.ctrlKey && !e.shiftKey && (e.key === "Enter" || e.key === "Backspace")) {
      e.preventDefault();
      const above = crumbs.at(-2);
      if (e.repeat) return;
      if (e.key === "Enter") open(item);
      else if (above) onfolder(above.path);
      return;
    }
    if (whole && item.kind === "folder" && !e.ctrlKey && !e.shiftKey && e.key === " ") {
      e.preventDefault();
      if (!e.repeat) onsection(path);
      return;
    }
    const to = cardStep(linesNow(), path, e.key);
    if (to === null && !e.key.startsWith("Arrow")) return;
    e.preventDefault();
    if (to === null) return;
    onselect(to, e.shiftKey ? "range" : e.ctrlKey ? "go" : "alone");
    void tick().then(() => cardAt(to)?.focus());
  }

  /** With the mouse. The keys go on from the heading, not from its button. */
  function toggleSection(path: string): void {
    onsection(path);
    cardAt(path)?.focus({ preventScroll: true });
  }

  /** The button of the mouse that was pressed last. */
  let button = 0;

  const isField = (target: EventTarget | null): boolean =>
    target instanceof Element && target.closest("input, textarea, button") !== null;

  function onClick(e: MouseEvent, path: string): void {
    // WebKitGTK can end a right click with a plain one, which would undo the selection.
    if ((button !== 0 && e.detail > 0) || isField(e.target)) return;
    const tag = e.target instanceof HTMLElement ? e.target.closest<HTMLElement>("[data-tag]")?.dataset.tag : undefined;
    if (tag !== undefined) choose(tag);
    else onselect(path, e.shiftKey ? "range" : e.ctrlKey || e.metaKey ? "toggle" : "alone");
  }

  function onDoubleClick(e: MouseEvent, item: ProjectItem): void {
    const isOnTag = e.target instanceof Element && e.target.closest("[data-tag]") !== null;
    if (!isField(e.target) && !isOnTag && !e.shiftKey && !e.ctrlKey && !e.metaKey) open(item);
  }

  /** With Shift, the webview would select text from the page up to here. */
  function onCardMouseDown(e: MouseEvent & { currentTarget: HTMLElement }): void {
    if (!e.shiftKey || isField(e.target)) return;
    e.preventDefault();
    e.currentTarget.focus();
  }

  function writeOn(path: string): void {
    onselect(path, "alone");
    EDIT_ABSTRACT.run(context);
  }

  // The menu

  let menu: Menu;
  let menuShown = $state(false);
  $effect(() => {
    if (!menuShown) onmenu(false);
  });

  function onContextMenu(e: MouseEvent): void {
    if (e.target instanceof Element && e.target.closest("input, textarea")) return;
    const byMouse = button === 2;
    button = 0;
    const card = e.target instanceof Element ? e.target.closest<HTMLElement>("[data-card]") : null;
    const path = card?.dataset.card;
    e.preventDefault();
    onuse();
    if (!card || path === undefined) {
      if (byMouse) void menu.open([newEntries(context)], e.clientX, e.clientY);
      return;
    }
    onselect(path, selected.has(path) ? "go" : "alone");
    onmenu(true);
    card.focus();
    const box = card.getBoundingClientRect();
    void menu.open(itemEntries(context, "cards"), byMouse ? e.clientX : box.left + 16, byMouse ? e.clientY : box.top + 32);
  }

  // Dragging

  let dragged: readonly string[] | null = $state.raw(null);
  let drop: CardDrop | null = $state.raw(null);
  /** The cards there stand below each other, so a place is between an upper and a lower one. */
  let stacked = $state(false);
  let cancelDrag: (() => void) | undefined;
  $effect(() => () => cancelDrag?.());

  function onPointerDown(e: PointerEvent, item: ProjectItem): void {
    if (isField(e.target)) return;
    cancelDrag = watchDrag(e, {
      scroller: grid?.closest(".pane"),
      start() {
        if (item.fixed || e.ctrlKey || e.shiftKey || e.metaKey) return false;
        const together = selected.has(item.path);
        const moving = together ? shown.filter((i) => selected.has(i.path)) : [item];
        if (moving.some((i) => i.fixed)) return false;
        onselect(item.path, together ? "go" : "alone");
        // What is in a folder goes with it.
        const paths = moving.map((i) => i.path);
        dragged = paths.filter((p) => !paths.some((other) => other !== p && isIn(p, other)));
        ondrag(true);
        return true;
      },
      over(x, y) {
        drop = dropAt(x, y);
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

  function dropAt(x: number, y: number): CardDrop | null {
    const under = document.elementFromPoint(x, y);
    if (!grid || !tree || !dragged || !under || !page.closest(".pane")?.contains(under)) return null;
    const crumb = under.closest<HTMLElement>("[data-crumb]")?.dataset.crumb;
    if (crumb !== undefined) return dropInto(tree, dragged, crumb);
    if (y < grid.getBoundingClientRect().top) return null;
    // Between two cards, or behind the last one, it is the nearest.
    const all = Array.from(grid.querySelectorAll<HTMLElement>("[data-card], [data-end]"), (at) => ({ at, box: at.getBoundingClientRect() }));
    const nearest = nearestTo(all, x, y);
    if (!nearest) return null;
    const { at, box } = nearest;
    const { card: path, end } = at.dataset;
    if (end !== undefined) return endDropAt(tree, dragged, end);
    if (path === undefined) return null;
    const down = (y - box.top) / box.height;
    const item = findItem(tree, path);
    if (whole && item?.kind === "folder") return headDropAt(tree, dragged, path, down, isOpen(item));
    const beside = at.closest(".grid");
    stacked = beside !== null && !getComputedStyle(beside).gridTemplateColumns.includes(" ");
    return cardDropAt(tree, dragged, path, stacked ? down : (x - box.left) / box.width);
  }

  function dropClass(path: string): string {
    if (drop?.path !== path || drop.side === "end") return "";
    return `${drop.side ?? "into"}${stacked ? " stacked" : ""}`;
  }

  let message = $state("");
  let isGone = false;
  onDestroy(() => (isGone = true));

  async function takeAbstract(path: string, summary: string): Promise<boolean> {
    // At once, so that saving comes after it.
    if (path === openPath && opened?.setAbout({ summary }) === null) {
      message = "";
      ongiveup(path);
      return true;
    }
    const error = await onabout(path, { summary });
    message = error ?? "";
    if (error !== null && isGone) onlost(path, error);
    const isDone = error === null;
    // The tree knows about folders at once.
    if (isDone && live?.path !== path && cards.has(path)) goAhead(path, { ...aboutFor(path), summary: summary.trim() });
    return isDone;
  }

  function countText({ items }: ProjectItem): string {
    return items.length === 0 ? "Empty" : items.length === 1 ? "1 item" : `${items.length} items`;
  }
</script>

<svelte:window onmousedowncapture={(e) => (button = e.button)} />

{#snippet newCard()}
  {#if naming}
    <div class="card new"><NameField {naming} {onname} oncancel={oncancelname} ontyped={ontypedname} /></div>
  {/if}
{/snippet}

{#snippet contents(folder: string, inside: readonly ProjectItem[])}
  {const cards = $derived(shownIn(inside))}
  {const field = $derived(naming && renamed === null && naming.place.folder === folder ? naming.place : null)}
  {const isLast = $derived(field !== null && !cards.some((i) => i.path === field.after))}
  {#each cards as item (item.path)}
    {#if whole && item.kind === "folder"}
      <div class="section" role="group" aria-label={item.name}>
        {@render card(item)}
        {#if isOpen(item)}
          <div class="grid" role="presentation">
            {@render contents(item.path, item.items)}
          </div>
        {/if}
      </div>
    {:else}
      {@render card(item)}
    {/if}
    {#if field?.after === item.path}{@render newCard()}{/if}
  {/each}
  {#if isLast}{@render newCard()}{/if}
  {#if whole && cards.at(-1)?.kind === "folder"}
    <!-- Behind the last section, where there would be no card to drop another one beside. -->
    <div class={["end", { into: drop?.side === "end" && drop.path === folder }]} data-end={folder}></div>
  {/if}
{/snippet}

{#snippet card(item: ProjectItem)}
  <!-- Each on its own: a card is only touched when one of them is another for that card. -->
  {const isSelected = $derived(selected.has(item.path))}
  {const about = $derived(aboutFor(item.path))}
  {const dropping = $derived(dropClass(item.path))}
  {const isHead = $derived(whole && item.kind === "folder")}
  <div
    class={["card", item.kind, dropping, { head: isHead, selected: isSelected, closed: item.kind !== "folder" && !canOpen(item), dragged: dragged?.includes(item.path) }]}
    role="option"
    aria-selected={isSelected}
    tabindex={item.path === current ? 0 : -1}
    data-card={item.path}
    title={item.problems.length > 0 ? problemText(item.problems) : undefined}
    onmousedown={onCardMouseDown}
    onpointerdown={(e) => onPointerDown(e, item)}
    onclick={(e) => onClick(e, item.path)}
    ondblclick={(e) => onDoubleClick(e, item)}
    onkeydown={() => {}}
  >
    {#if naming && item.path === renamed}
      <NameField {naming} {onname} oncancel={oncancelname} ontyped={ontypedname} />
    {:else}
      <div class="title">
        {#if isHead}
          <button
            type="button"
            class="toggle"
            tabindex="-1"
            aria-expanded={isOpen(item)}
            aria-label={`Section ${item.name}`}
            title={`${isOpen(item) ? "Close" : "Open"} the section (Space)`}
            onclick={() => toggleSection(item.path)}
            ><svg viewBox="0 0 16 16" aria-hidden="true"><path d={isOpen(item) ? "M4 6l4 4 4-4" : "M6 4l4 4-4 4"} /></svg></button
          >
        {/if}
        <span class="name">{item.name}</span>
        {#if hasAbout(item) && writing !== item.path}
          <button
            type="button"
            class="write"
            tabindex="-1"
            aria-label={`${EDIT_ABSTRACT.label} of ${item.name}`}
            title={`${EDIT_ABSTRACT.label} (${EDIT_ABSTRACT.keys[0]})`}
            onclick={() => writeOn(item.path)}
            ><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 13l.7-3L11 2.7 13.3 5 6 12.3zM9.5 4.2l2.3 2.3" /></svg></button
          >
        {/if}
      </div>
    {/if}
    {#if item.kind === "folder"}<span class="count">{countText(item)}</span>{/if}
    {#if writing === item.path}
      <AbstractField
        label={`Abstract of ${item.name}`}
        text={about.summary}
        focuses
        ontake={(text) => takeAbstract(item.path, text)}
        ongiveup={() => ongiveup(item.path)}
        onend={onendabstract}
      />
    {:else if about.summary}
      <p class="abstract">{about.summary}</p>
    {/if}
    {#if about.tags.length > 0}
      <div class="tags">{#each about.tags as tag, i (i)}<span data-tag={tag}>{tag}</span>{/each}</div>
    {/if}
  </div>
{/snippet}

<div class="cards" bind:this={page} oncontextmenu={onContextMenu} onfocusin={onuse} role="presentation">
  {#if !here}
    <p class="none">This folder is not there any more.</p>
  {:else}
    <h2>
      {#each crumbs.slice(0, -1) as crumb (crumb.path)}
        <button
          type="button"
          class={["crumb", { into: drop?.path === crumb.path }]}
          data-crumb={crumb.path}
          title={`Show the cards of ${crumb.name}`}
          onclick={() => onfolder(crumb.path)}>{crumb.name}</button
        ><span class="between" aria-hidden="true">›</span>
      {/each}<span class="here">{here.name}</span>
    </h2>
    {#if here.summary?.trim()}<p class="about">{here.summary}</p>{/if}
    <p class="message" role="status">{message}</p>
    {#if tags.length > 0}
      <div class="filter" role="group" aria-label="Only cards with these tags">
        {#each tags as { tag, count } (tag.toLowerCase())}
          <button type="button" aria-pressed={hasTag(chosen, tag)} onclick={() => choose(tag)}>{tag} <span>{count}</span></button>
        {/each}
      </div>
    {/if}
    {#if inside.some((i) => i.kind === "folder")}
      <div class="switch" role="group" aria-label="What the cards show">
        <button type="button" aria-pressed={!whole} onclick={() => onwhole(false)}>This folder</button>
        <button type="button" aria-pressed={whole} onclick={() => onwhole(true)}>Everything in it</button>
      </div>
    {/if}
    <div
      class="grid"
      role="listbox"
      aria-label={`Cards of ${here.name}`}
      aria-multiselectable="true"
      tabindex="-1"
      data-explorer
      bind:this={grid}
      onkeydown={onKeyDown}
    >
      {@render contents(folder, inside)}
    </div>
    {#if items.length > 0 && shown.length === 0 && !naming}
      <p class="none">No card has all of these tags.</p>
    {/if}
    {#if items.length === 0 && !naming}
      <p class="none">Nothing is in this folder yet. <kbd>Ctrl+N</kbd> makes a file here.</p>
    {/if}
  {/if}
</div>
<Menu bind:this={menu} bind:shown={menuShown} label="Selected cards" />

<style>
  h2 {
    margin: 0 0 0.6rem;
    font-size: 1.3rem;
    overflow-wrap: anywhere;
  }

  .crumb {
    padding: 0 0.2rem;
    border: 0;
    border-radius: 4px;
    background: none;
    color: var(--muted);
    font: inherit;
    font-weight: normal;
    cursor: pointer;
  }

  .crumb:hover {
    color: var(--text);
    text-decoration: underline;
  }

  .crumb.into {
    background: color-mix(in srgb, var(--accent) 40%, transparent);
  }

  .between {
    margin: 0 0.3rem;
    color: var(--muted);
    font-weight: normal;
  }

  .about {
    margin: 0 0 0.8rem;
    color: var(--muted);
    white-space: pre-line;
  }

  .message {
    margin: 0;
    color: #d1242f;
  }

  .switch {
    display: inline-flex;
    margin-bottom: 0.8rem;
  }

  .switch button {
    padding: 0.15rem 0.7rem;
    border: 1px solid var(--border);
    background: var(--paper);
    color: var(--text);
    font: inherit;
    font-size: 0.8rem;
    cursor: pointer;
  }

  .switch button:first-child {
    border-radius: 4px 0 0 4px;
  }

  .switch button:last-child {
    margin-left: -1px;
    border-radius: 0 4px 4px 0;
  }

  .switch button[aria-pressed="true"] {
    position: relative;
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 22%, var(--paper));
  }

  .filter {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
    margin-bottom: 0.8rem;
  }

  .filter button {
    padding: 0.1rem 0.5rem;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--paper);
    color: var(--text);
    font: inherit;
    font-size: 0.8rem;
    cursor: pointer;
  }

  .filter button[aria-pressed="true"] {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 22%, transparent);
  }

  .filter span {
    color: var(--muted);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(13rem, 100%), 1fr));
    gap: 0.9rem;
    outline: none;
  }

  .card {
    position: relative;
    box-sizing: border-box;
    min-width: 0;
    min-height: 6.5rem;
    padding: 0.6rem 0.7rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--paper);
    font-size: 0.85rem;
    line-height: 1.4;
    cursor: pointer;
    user-select: none;
    -webkit-user-select: none;
  }

  /* A folder looks like one, with a tab. */
  .card.folder {
    border-top: 4px solid var(--muted);
  }

  /* A folder with its cards below it, and set in a little. */
  .section {
    grid-column: 1 / -1;
    min-width: 0;
  }

  .section > .grid {
    margin: 0.9rem 0 0 0.4rem;
    padding-left: 0.9rem;
    border-left: 2px solid var(--border);
  }

  .section > .grid:empty {
    margin-top: 0;
  }

  .card.head {
    min-height: 0;
  }

  .card.head .name {
    flex: 1;
    font-size: 1.05rem;
  }

  .end {
    grid-column: 1 / -1;
    height: 0.6rem;
    margin-top: -0.4rem;
    border-radius: 3px;
  }

  .end.into {
    background: var(--accent);
  }

  .card:hover {
    border-color: var(--muted);
  }

  .card.selected {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 14%, var(--paper));
  }

  .card:focus {
    outline: 2px solid var(--accent);
    outline-offset: -1px;
  }

  .card.dragged {
    opacity: 0.5;
  }

  .card.into {
    background: color-mix(in srgb, var(--accent) 40%, var(--paper));
  }

  /* Where dragged cards land: in the middle of the gap. */
  .card.before::after,
  .card.after::after {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 3px;
    border-radius: 2px;
    background: var(--accent);
    content: "";
    pointer-events: none;
  }

  .card.before::after {
    left: calc(-0.45rem - 3px);
  }

  .card.after::after {
    right: calc(-0.45rem - 3px);
  }

  .card:is(.stacked, .head):is(.before, .after)::after {
    inset: auto 0;
    width: auto;
    height: 3px;
  }

  .card:is(.stacked, .head).before::after {
    top: calc(-0.45rem - 3px);
  }

  .card:is(.stacked, .head).after::after {
    bottom: calc(-0.45rem - 3px);
  }

  .title {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 0.4rem;
  }

  .name {
    min-width: 0;
    font-size: 0.95rem;
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .closed .name,
  .count {
    color: var(--muted);
  }

  .toggle {
    flex: none;
    padding: 0.1rem;
    border: 0;
    background: none;
    color: var(--muted);
    cursor: pointer;
  }

  .write {
    flex: none;
    padding: 0.1rem;
    border: 0;
    border-radius: 4px;
    background: none;
    color: var(--muted);
    cursor: pointer;
    visibility: hidden;
  }

  .card:is(:hover, :focus, .selected) .write {
    visibility: visible;
  }

  .write:hover {
    color: var(--text);
  }

  :is(.write, .toggle) svg {
    display: block;
    width: 1rem;
    height: 1rem;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.2;
  }

  .abstract {
    display: -webkit-box;
    margin: 0.35rem 0 0;
    overflow: hidden;
    overflow-wrap: anywhere;
    white-space: pre-line;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 8;
    line-clamp: 8;
  }

  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem;
    margin-top: 0.5rem;
  }

  .tags span {
    max-width: 100%;
    padding: 0 0.4rem;
    border: 1px solid var(--border);
    border-radius: 999px;
    color: var(--muted);
    font-size: 0.75rem;
    overflow-wrap: anywhere;
  }

  .tags span:hover {
    border-color: var(--accent);
    color: var(--text);
  }

  .none {
    color: var(--muted);
  }
</style>
