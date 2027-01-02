<script lang="ts">
  // What the interface does about the links in the two pages (M4_PLAN section 3.7): the list
  // for a new one, the card over one, following one, and showing which lead nowhere. The words of
  // the Compendium lead to their entries in the same way (section 3.8). The pages
  // tell what happens in them through `PageLinks` (editor/linking.ts).
  import { tick, untrack } from "svelte";
  import { cardFor, cardForWord, type Card } from "./card";
  import { isShowable, type FoundEntry, type ProjectFile } from "./details";
  import type { PlaceOf } from "./editor/mentions";
  import type { Box, LinkQuery, LinkSpot, PageLinks } from "./editor/linking";
  import { NO_TROUBLES, type LinkTrouble } from "./editor/render";
  import type { EditorView, ViewStats } from "./editor/view";
  import type { Keywords, TextLink } from "./engine";
  import type { Ask } from "./files";
  import { keywordsOf } from "./keywords";
  import LinkCard from "./LinkCard.svelte";
  import LinkList from "./LinkList.svelte";
  import { folderToMake, foldersForNew, nameToMake, offersFor, placeIn, queryOf, withPlace, type LinkOffer } from "./links";
  import { momentOf } from "./moments";
  import { placeIn as placeInProject, type FolderQuestion, type ProjectData } from "./project";
  import type { Projects } from "./projects";
  import type { MentionChoice } from "./settings";
  import type { Half, TabsState } from "./tabs";

  interface Props {
    views: readonly [EditorView, EditorView] | undefined;
    stats: readonly [ViewStats, ViewStats];
    tabs: TabsState;
    project: ProjectData | null;
    projects: Projects | undefined;
    /** Goes up when something in the index has changed. */
    indexed: number;
    /** Which words of the Compendium are underlined, or null for none. */
    underlines: MentionChoice | null;
    ask: Ask;
    askFolder: (asked: FolderQuestion) => void;
    /** Another file is about to show next to the page. */
    onfollow: () => void;
    /** Shows the text of an entry in the place of its profile, in the tab with this id. */
    onnotes: (id: number) => Promise<void>;
    /** Shows the text that the tab with this id is about. */
    ontext: (id: number) => Promise<void>;
  }

  let { views, stats, tabs, project, projects, indexed, underlines, ask, askFolder, onfollow, onnotes, ontext }: Props = $props();

  const HALVES = [0, 1] as const;
  const LIST = "link-list";
  /** How long after a change the links in the text are looked at. */
  const LINKS_MS = 300;
  /** How long after a change in the project its words are read again. */
  const WORDS_MS = 200;

  /** Where the text in a half is in the project, or null if it is not in it. */
  function pathIn(half: Half): string | null {
    const { active } = tabs.halves[half];
    const path = active && !active.view ? active.file.path : null;
    return project && path !== null ? placeInProject(project.root, path) : null;
  }

  // The list

  /** The list that shows, for the page of a half. */
  let list = $state.raw<{ readonly half: Half; readonly box: Box; readonly typed: string | null } | null>(null);
  let query: Pick<LinkQuery, "name" | "place" | "words"> = $state.raw({ name: "", place: "", words: null });
  /** What was found last, and for what. */
  let found = $state.raw<{ readonly name: string; readonly entries: readonly FoundEntry[] } | null>(null);
  let current = $state(0);
  let searches = 0;
  /** What is searched for now, or was last. */
  let search: Promise<readonly FoundEntry[]> = Promise.resolve([]);
  /** The user has chosen what comes first in "Link to…" before it was found. */
  let picksFirst = false;
  const offers = $derived(list ? offersFor(query, found?.entries ?? [], pathIn(list.half)) : []);
  const settled = $derived(found?.name === query.name);

  function show(half: Half, box: Box, typed: string | null, next: typeof query): void {
    const isNew = !list || list.half !== half || (list.typed === null) !== (typed === null);
    if (isNew) found = null;
    const isSame = !isNew && query.name === next.name;
    list = { half, box, typed };
    query = next;
    hideCard();
    if (!isSame) void look(next.name, pathIn(half) !== null);
  }

  async function look(name: string, hasFiles: boolean): Promise<void> {
    const turn = ++searches;
    picksFirst = false;
    current = 0;
    const files = hasFiles ? projects?.findFiles(name) : undefined;
    search = (files ?? Promise.resolve([])).catch((error: unknown) => {
      console.error("lexi: the files could not be searched", error);
      return [];
    });
    const entries = await search;
    if (turn !== searches) return;
    found = { name, entries };
    current = 0;
    const [first] = offers;
    if (picksFirst && first) pick(first);
    picksFirst = false;
  }

  /**
   * Takes what is found first for the brackets in the page, once that is known. The user can
   * go on writing meanwhile.
   */
  async function pickFirst(half: Half): Promise<void> {
    const view = views?.[half];
    const spot = view?.linkSpot;
    const path = pathIn(half);
    if (!view || !spot) return;
    const { opened } = view;
    const wanted = query;
    const entries = await search;
    const [first] = offersFor(wanted, entries, path);
    // Another text shows by now.
    if (!first || view.opened !== opened) return;
    take(first, wanted, view, (to, words) => view.putLink(spot, to, words));
  }

  function closeList(): void {
    searches++;
    list = null;
    found = null;
  }

  function onKey(key: string): boolean {
    if (!list) return false;
    if (key === "Escape") {
      const { half, typed } = list;
      closeList();
      if (typed !== null) views?.[half].focus();
      return true;
    }
    if (key === "Enter" || key === "Tab") {
      const offer = offers[current];
      // What was found for other words is not what the user means.
      if (!settled) {
        if (list.typed === null) void pickFirst(list.half);
        else picksFirst = true;
      } else if (offer) pick(offer);
      else return list.typed !== null;
      return true;
    }
    if (offers.length === 0 || (key !== "ArrowDown" && key !== "ArrowUp")) return false;
    current = (current + (key === "ArrowDown" ? 1 : offers.length - 1)) % offers.length;
    return true;
  }

  function pick(offer: LinkOffer): void {
    const view = list && views?.[list.half];
    if (!list || !view) return;
    const isTyped = list.typed === null;
    // It is gone once a dialog has the focus.
    const spot: LinkSpot | null = isTyped ? view.linkSpot : null;
    closeList();
    if (!isTyped && offer.what !== "new") view.focus();
    take(offer, query, view, (to, words) => {
      if (!isTyped) view.linkTo(to, words);
      else if (spot) view.putLink(spot, to, words);
    });
  }

  /** Lets `put` make the link that was chosen for what was typed. */
  function take(offer: LinkOffer, typed: typeof query, view: EditorView, put: (to: string, words: string) => void): void {
    const { place, words } = typed;
    if (offer.what === "new") {
      const { name } = offer;
      askFolder({
        title: `New entry “${name}” in…`,
        button: "Create",
        folders: foldersForNew(project?.items ?? [], project?.compendium ?? "", false),
        run: async (folder) => {
          const made = await makeFile(folder, name);
          if (typeof made === "string") return made;
          put(withPlace(made.target, place), words || name);
          return null;
        },
        onclosed: () => view.focus(),
      });
      return;
    }
    if (offer.what === "web") put(offer.address, words || offer.address);
    else put(withPlace(offer.to, place), words || offer.words);
  }

  async function makeFile(folder: string, name: string): Promise<{ path: string; target: string } | string> {
    const made = (await projects?.makeFile(folder, name)) ?? "No project is open.";
    if (typeof made === "string") return made;
    const { path, target } = made;
    return target === null ? "The file was made, but its name has a character that links cannot have." : { path, target };
  }

  /** "Link to…" in the half that is used. */
  export function linkTo(): void {
    const { half } = tabs;
    const view = views?.[half];
    if (!view) return;
    const name = view.selectedName;
    show(half, view.selectionBox, name, { name, place: "", words: null });
  }

  $effect(() => {
    // The page has the focus, so it must say what is chosen in the list.
    const page = list && list.typed === null && offers.length > 0 ? views?.[list.half].element : undefined;
    page?.setAttribute("aria-controls", LIST);
    page?.setAttribute("aria-activedescendant", `${LIST}-${current}`);
    return () => {
      page?.removeAttribute("aria-controls");
      page?.removeAttribute("aria-activedescendant");
    };
  });

  // The card

  let card = $state.raw<{ readonly card: Card; readonly box: Box } | null>(null);
  let cards = 0;

  function hideCard(): void {
    cards++;
    card = null;
  }

  /** When the text in a half takes place, or null for now. */
  function momentIn(half: Half): string | null {
    const path = pathIn(half);
    return path === null ? null : momentOf(path, stats[half].metadata?.tags ?? [], project?.items ?? [], project?.moments ?? []);
  }

  async function showCard(half: Half, link: TextLink, box: Box): Promise<void> {
    if (list) return;
    const turn = ++cards;
    const path = pathIn(half);
    try {
      const look = link.link !== null && path !== null ? ((await projects?.lookAtLink(link.link)) ?? null) : null;
      if (turn !== cards) return;
      card = { card: cardFor(link, look, momentIn(half), project?.moments ?? []), box };
    } catch (error) {
      console.error("lexi: the link could not be looked up", error);
    }
  }

  // The words of the Compendium

  /** The entries, by the numbers that the words name them with. */
  let entries: readonly ProjectFile[] = $state.raw([]);
  let words: Keywords | null = $state.raw(null);
  /** What they were made from. */
  let wordsFrom = "null";
  let readings = 0;
  const root = $derived(project?.root ?? null);

  async function readWords(): Promise<void> {
    const turn = ++readings;
    const data = (await projects?.readKeywords()) ?? null;
    const from = JSON.stringify(data);
    if (turn !== readings || from === wordsFrom) return;
    wordsFrom = from;
    const old = words;
    entries = data?.entries ?? [];
    words = data && keywordsOf(data);
    // Once the pages have the others.
    await tick();
    old?.free();
  }

  $effect(() => {
    void [indexed, root, projects];
    // What the user has just done shows first.
    const timer = setTimeout(
      () => void readWords().catch((error: unknown) => console.error("lexi: the words could not be read", error)),
      WORDS_MS,
    );
    return () => clearTimeout(timer);
  });

  for (const half of HALVES) {
    const path = $derived(pathIn(half));
    $effect(() => {
      const at = entries.findIndex((e) => e.path === path);
      const own = at < 0 ? undefined : at;
      const wanted = words && underlines && path !== null ? { words, own, choice: underlines } : null;
      const view = views?.[half];
      untrack(() => view?.underline(wanted));
    });
  }

  async function showWord(half: Half, numbers: readonly number[], word: string, box: Box): Promise<void> {
    if (list) return;
    const turn = ++cards;
    const read = await projects?.readCards(numbers.flatMap((n) => entries[n]?.path ?? []));
    const shown = cardForWord(word, read ?? [], momentIn(half), project?.moments ?? []);
    if (turn === cards && shown) card = { card: shown, box };
  }

  async function followWord(half: Half, numbers: readonly number[], word: string): Promise<void> {
    const view = views?.[half];
    const from = pathIn(half);
    const files = numbers.flatMap((n) => entries[n] ?? []);
    if (!view || from === null) return;
    hideCard();
    let path = files[0]?.path ?? null;
    if (files.length > 1) {
      path = await ask({
        title: `Which entry is meant by “${word}”?`,
        text: "Several entries have this name or keyword.",
        choices: files.map((f) => ({ id: f.path, label: f.path.replace(/\.md$/i, "") })),
      });
    }
    if (path === null) view.focus();
    else await open(path, "", from, view);
  }

  // Following

  async function follow(half: Half, link: TextLink, box: Box): Promise<void> {
    const view = views?.[half];
    const from = pathIn(half);
    if (link.link === null || from === null || !view || !projects) return showCard(half, link, box);
    const { link: target } = link;
    const place = placeIn(target);
    const look = await projects.lookAtLink(target);
    if (!look) return;
    const { leads, file } = look.target;
    if (leads === "to") {
      if (isShowable(file)) await open(file.path, place, from, view);
      else await showCard(half, link, box);
    } else if (leads === "here") {
      hideCard();
      view.showHeading(place);
    } else if (leads === "unclear") {
      hideCard();
      const path = await ask({
        title: `Which file is meant by “${target}”?`,
        text: "Several files fit. The link will lead to the one you choose.",
        choices: look.fits.map((f) => ({ id: f.path, label: f.path.replace(/\.md$/i, "") })),
      });
      const to = path === null ? null : await projects.linkTargetFor(path);
      if (path === null) return view.focus();
      if (to !== null) view.setLinkTarget(link, to + place);
      if (/\.(md|markdown|txt)$/i.test(path)) await open(path, place, from, view);
    } else makeFor(link, target, place, view);
  }

  /** For a link that leads nowhere: asks where to make the file. */
  function makeFor(link: TextLink, target: string, place: string, view: EditorView): void {
    hideCard();
    const name = nameToMake(target);
    const folders = foldersForNew(project?.items ?? [], project?.compendium ?? "", true);
    let made: { path: string; target: string } | null = null;
    askFolder({
      title: `There is no file “${name}”. Make it in…`,
      button: "Create",
      folders,
      chosen: folderToMake(target, folders),
      run: async (folder) => {
        const result = await makeFile(folder, name);
        if (typeof result === "string") return result;
        made = result;
        // The file is there. If this fails, the link gets the target that surely leads to it.
        const leads = await projects?.whereLinksLead([target]).catch(() => null);
        if (leads?.[0]?.file?.path !== result.path) view.setLinkTarget(link, result.target + place);
        return null;
      },
      onclosed: () => {
        view.focus();
        if (!made) return;
        onfollow();
        void projects?.openAt(made.path, true);
      },
    });
  }

  async function open(path: string, place: string, from: string, view: EditorView): Promise<void> {
    hideCard();
    if (path === from) {
      view.showHeading(place);
      return;
    }
    onfollow();
    await projects?.openBeside(path);
    await showPlace(path, place);
  }

  /** Goes to a heading, such as `#Youth`, in a file that shows. */
  export async function showPlace(path: string, place: string): Promise<void> {
    if (place === "") return;
    // A heading is in the text, and an entry shows its profile.
    for (const { active } of tabs.halves) {
      if (project && active?.view === "profile" && active.file.path && placeInProject(project.root, active.file.path) === path) await onnotes(active.id);
    }
    for (const half of HALVES) if (pathIn(half) === path) views?.[half].showHeading(place);
  }

  /**
   * Goes to the next place in the text of the file at `path` that names the entry at `entry`,
   * and after the last one to the first again. `id` is a tab that is about the file.
   */
  export async function showMention(id: number, path: string, entry: string): Promise<PlaceOf | null> {
    const shows = (half: Half): boolean => pathIn(half) === path;
    const find = (): Half | undefined => [tabs.half, ...HALVES].find(shows);
    if (find() === undefined) {
      await ontext(id);
      await tick();
    }
    const half = find();
    const view = half === undefined ? undefined : views?.[half];
    const number = entries.findIndex((e) => e.path === entry);
    if (!view || !words || number < 0) return null;
    hideCard();
    const own = entries.findIndex((e) => e.path === path);
    const place = view.showMention({ words, own: own < 0 ? undefined : own }, number);
    // The selection shows only in a page with the focus.
    if (place) view.focus();
    return place;
  }

  // The pages

  /**
   * The page can tell of these inside an effect, such as that of the zoom, which must not run
   * again for what is read here.
   */
  function linksOf(half: Half): PageLinks {
    return {
      get hasFiles() {
        return untrack(() => pathIn(half) !== null);
      },
      queried: (next) =>
        untrack(() => {
          if (next) show(half, next.box, null, next);
          else if (list?.half === half && list.typed === null) closeList();
        }),
      key: (key) => list?.half === half && list.typed === null && onKey(key),
      follow: (link, box) =>
        void follow(half, link, box).catch((error: unknown) => console.error("lexi: the link could not be followed", error)),
      hovered: (link, box) => void showCard(half, link, box),
      followMention: ({ entries }, word) =>
        void followWord(half, entries, word).catch((error: unknown) => console.error("lexi: the entry could not be opened", error)),
      hoveredMention: ({ entries }, word, box) =>
        void showWord(half, entries, word, box).catch((error: unknown) => console.error("lexi: the entry could not be read", error)),
      left: () => untrack(hideCard),
    };
  }

  $effect(() => {
    const all = views;
    untrack(() => HALVES.forEach((half) => all && (all[half].links = linksOf(half))));
  });

  /** What the links said when they were looked at last. */
  const asked: [string, string] = ["", ""];

  async function lookAtLinks(half: Half, again: boolean): Promise<void> {
    const view = views?.[half];
    if (!view) return;
    const targets = pathIn(half) === null ? [] : view.linkTargets();
    const key = JSON.stringify(targets);
    if (!again && key === asked[half]) return;
    asked[half] = key;
    const { opened } = view;
    const leads = targets.length === 0 ? [] : await projects?.whereLinksLead(targets);
    // Changed or another file meanwhile: that has been asked for on its own.
    if (!leads || view.opened !== opened || key !== asked[half]) return;
    const troubles = targets.flatMap((target, i): Array<[string, LinkTrouble]> => {
      const { leads: to } = leads[i] ?? {};
      return to === "nowhere" || to === "unclear" ? [[target, to]] : [];
    });
    view.setLinkTroubles(troubles.length === 0 ? NO_TROUBLES : new Map(troubles));
  }

  const check = (half: Half, again: boolean): void =>
    void lookAtLinks(half, again).catch((error: unknown) => console.error("lexi: the links could not be looked up", error));

  const revisions = [() => stats[0].revision, () => stats[1].revision] as const;
  for (const half of HALVES) {
    const id = $derived(tabs.halves[half].active?.id);
    const path = $derived(pathIn(half));
    const revision = $derived(revisions[half]());
    $effect(() => {
      void [id, path, indexed, views];
      untrack(() => check(half, true));
    });
    $effect(() => {
      void revision;
      const timer = setTimeout(() => check(half, false), LINKS_MS);
      return () => clearTimeout(timer);
    });
  }
</script>

<!-- A key pressed elsewhere can write in the page too, which then does not hear of it. -->
<svelte:window onkeydowncapture={hideCard} />

{#if list}
  <LinkList
    id={LIST}
    box={list.box}
    typed={list.typed}
    {offers}
    {current}
    {settled}
    hasFiles={pathIn(list.half) !== null}
    onquery={(text) => {
      if (list) show(list.half, list.box, list.typed, queryOf(text));
    }}
    onkey={onKey}
    onpick={pick}
    onleave={closeList}
  />
{/if}
<div role="status">
  {#if card}<LinkCard card={card.card} box={card.box} />{/if}
</div>
