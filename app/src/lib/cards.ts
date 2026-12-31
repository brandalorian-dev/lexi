// The cards of a folder (M4_PLAN section 3.10): what is in it, in its order, with the abstract
// and the tags of each. Or everything below it, with a section for each folder. They are the same items as in the tree of the Explorer, and share its
// selection and its operations (projects.ts). Pure functions.

import type { CardData } from "./card";
import {
  findItem,
  fixedFolder,
  foldersAbove,
  isIn,
  moveInFront,
  movableIn,
  parentOf,
  type MoveTo,
  type ProjectItem,
} from "./project";

/** What a card can change of a file or folder (`AboutData` in app/src-tauri). */
export type AboutChange = { readonly summary: string } | { readonly tags: readonly string[] };

/** What a file or folder says about itself on its card. */
export interface About {
  readonly summary: string;
  readonly tags: readonly string[];
}

export const NO_ABOUT: About = { summary: "", tags: [] };

/** Of a folder, from the tree; of a file, from the index, which knows it a little later. */
export function aboutOf(item: ProjectItem, cards: ReadonlyMap<string, CardData>): About {
  const { summary, tags } = item.kind === "folder" ? item : (cards.get(item.path) ?? { summary: null, tags: [] });
  return { summary: summary?.trim() ?? "", tags };
}

export const isSameAbout = (a: About, b: About): boolean =>
  a.summary === b.summary && a.tags.length === b.tags.length && a.tags.every((t, i) => t === b.tags[i]);

/** Whether an item can have an abstract: a folder, or a file with a header. */
export const hasAbout = ({ kind }: ProjectItem): boolean => kind === "folder" || kind === "text";

/** A folder with those around it, the outermost first. */
export function crumbsOf(items: readonly ProjectItem[], folder: string): ProjectItem[] {
  return [...foldersAbove(folder), folder].flatMap((path) => findItem(items, path) ?? []);
}

// Sections

/** What shows of a folder besides what is right in it. The same for the whole project. */
export interface Sections {
  /** Everything below the folder shows, and the folders in it are sections. */
  readonly whole: boolean;
  /** The folders whose sections are closed. */
  readonly closed: ReadonlySet<string>;
}

/** Whether an item has a card among those of a folder, unless tags hide it. */
export function isCardOf(folder: string, path: string, { whole, closed }: Sections): boolean {
  if (!whole) return parentOf(path) === folder;
  return path !== folder && isIn(path, folder) && !foldersAbove(path).some((f) => f !== folder && isIn(f, folder) && closed.has(f));
}

/** Whether what is right in `inner` has cards among those of `folder`. */
export const showsInside = (folder: string, inner: string, sections: Sections): boolean =>
  inner === folder || (sections.whole && !sections.closed.has(inner) && isCardOf(folder, inner, sections));

/** The folders in it whose sections are open, for `rowsOf`. */
export function openSections(items: readonly ProjectItem[], { whole, closed }: Sections): Set<string> {
  const open = new Set<string>();
  const add = (inside: readonly ProjectItem[]): void => {
    for (const { kind, path, items } of inside) {
      if (kind !== "folder" || closed.has(path)) continue;
      open.add(path);
      add(items);
    }
  };
  if (whole) add(items);
  return open;
}

/** All items, each folder in front of what is in it. */
export const everythingIn = (items: readonly ProjectItem[]): ProjectItem[] => items.flatMap((i) => [i, ...everythingIn(i.items)]);

/** These items with the folders around them, which are below `folder`. */
export function withSections(paths: Iterable<string>, folder: string): Set<string> {
  const all = new Set<string>();
  for (const path of paths) {
    for (const above of foldersAbove(path)) if (above !== folder && isIn(above, folder)) all.add(above);
    all.add(path);
  }
  return all;
}

// Tags

const sameTag = (a: string, b: string): boolean => a.toLowerCase() === b.toLowerCase();

export const hasTag = (tags: readonly string[], tag: string): boolean => tags.some((t) => sameTag(t, tag));

/** The tags on these cards by name, each with how many have it. */
export function tagsOn(abouts: readonly About[]): Array<{ readonly tag: string; readonly count: number }> {
  const found = new Map<string, { tag: string; count: number }>();
  for (const { tags } of abouts) {
    for (const key of new Set(tags.map((t) => t.toLowerCase()))) {
      const tag = found.get(key) ?? { tag: tags.find((t) => t.toLowerCase() === key) ?? key, count: 0 };
      tag.count++;
      found.set(key, tag);
    }
  }
  return [...found.values()].sort((a, b) => a.tag.localeCompare(b.tag));
}

/** Whether a card shows while these tags are chosen: it must have them all. */
export const fits = ({ tags }: About, wanted: readonly string[]): boolean => wanted.every((tag) => hasTag(tags, tag));

// Walking

/** The card that a key leads to, if one does. `lines` are the cards as they stand next to each other. */
export function cardStep(lines: ReadonlyArray<readonly string[]>, at: string | null, key: string): string | null {
  const paths = lines.flat();
  const from = at === null ? -1 : paths.indexOf(at);
  const line = lines.findIndex((l) => at !== null && l.includes(at));
  const column = lines[line]?.indexOf(at ?? "") ?? 0;
  /** In a shorter line the last one. */
  const inLine = (to: number): number | undefined => {
    const next = lines[to];
    return next && paths.indexOf(next[Math.min(column, next.length - 1)] ?? "");
  };
  const last = paths.length - 1;
  const to = ((): number | undefined => {
    switch (key) {
      case "ArrowRight":
        return from + 1;
      case "ArrowLeft":
        return from - 1;
      case "ArrowDown":
        return from < 0 ? 0 : inLine(line + 1);
      case "ArrowUp":
        return inLine(line - 1);
      case "Home":
        return 0;
      case "End":
        return last;
      default:
        return undefined;
    }
  })();
  return to === undefined ? null : (paths[to] ?? null);
}

// Dragging

export interface Box {
  readonly left: number;
  readonly right: number;
  readonly top: number;
  readonly bottom: number;
}

/** What is nearest to the mouse. What stands beside it comes before what is above or below, however far away. */
export function nearestTo<T extends { readonly box: Box }>(all: readonly T[], x: number, y: number): T | null {
  const away = (at: number, from: number, to: number): number => Math.max(from - at, 0, at - to);
  const beside = all.filter(({ box }) => box.top <= y && y <= box.bottom);
  const far = ({ box }: T): number => away(x, box.left, box.right) + 10 * away(y, box.top, box.bottom);
  let nearest: T | null = null;
  for (const one of beside.length > 0 ? beside : all) if (!nearest || far(one) < far(nearest)) nearest = one;
  return nearest;
}

/** Where dragged cards would land. */
export interface CardDrop {
  readonly to: MoveTo;
  /** The card or folder that shows it. */
  readonly path: string;
  /** The side of the card where they go, or the end of the section; null if they go into the folder. */
  readonly side: "before" | "after" | "end" | null;
}

/**
 * Into a folder: one of those on the cards, or one of the path above them. Not into one that is
 * archived, as in the tree: Lexi would forget where the items came from.
 */
export function dropInto(items: readonly ProjectItem[], moved: readonly string[], folder: string): CardDrop | null {
  const archive = fixedFolder(items, "Archive");
  if (archive && folder !== archive.path && isIn(folder, archive.path)) return null;
  const isMoved = moved.some((m) => isIn(folder, m));
  if (isMoved || moved.every((m) => parentOf(m) === folder)) return null;
  return { to: { folder, place: null }, path: folder, side: null };
}

/** The Archive has no order, and nothing goes into itself. */
function hasNoPlaces(items: readonly ProjectItem[], moved: readonly string[], folder: string): boolean {
  const archive = fixedFolder(items, "Archive");
  return (archive !== undefined && isIn(folder, archive.path)) || moved.some((m) => isIn(folder, m));
}

/**
 * Where cards land that are dropped on the heading of a section: in front of the folder, or
 * right below the heading. `part` counts from its top.
 */
export function headDropAt(items: readonly ProjectItem[], moved: readonly string[], path: string, part: number, isOpen: boolean): CardDrop | null {
  const item = findItem(items, path);
  if (!item) return null;
  const folder = parentOf(path);
  if (part < 0.35 && !item.fixed) {
    if (hasNoPlaces(items, moved, folder)) return null;
    const to = moveInFront(items, moved, folder, movableIn(items, folder).indexOf(path));
    return to && { to, path, side: "before" };
  }
  if (!isOpen || item.items.length === 0 || hasNoPlaces(items, moved, path)) return dropInto(items, moved, path);
  const to = moveInFront(items, moved, path, 0);
  return to && { to, path, side: null };
}

/** Where cards land that are dropped at the end of a section, behind the sections in it. */
export function endDropAt(items: readonly ProjectItem[], moved: readonly string[], folder: string): CardDrop | null {
  if (hasNoPlaces(items, moved, folder)) return null;
  const to = moveInFront(items, moved, folder, movableIn(items, folder).length);
  return to && { to, path: folder, side: "end" };
}

/**
 * Where cards land that are dropped on another: in front of it or behind it, or in it if it is
 * a folder. `part` says how far along the card the mouse is, from 0 to 1. Null if nothing would
 * change. The Archive has no order of its own.
 */
export function cardDropAt(items: readonly ProjectItem[], moved: readonly string[], path: string, part: number): CardDrop | null {
  const item = findItem(items, path);
  if (!item) return null;
  if (hasNoPlaces(items, moved, parentOf(path))) return null;
  const isMiddle = part >= 0.25 && part <= 0.75;
  if (item.fixed || (item.kind === "folder" && isMiddle)) return item.kind === "folder" ? dropInto(items, moved, path) : null;
  const folder = parentOf(path);
  const side = part < 0.5 ? "before" : "after";
  const to = moveInFront(items, moved, folder, movableIn(items, folder).indexOf(path) + (side === "after" ? 1 : 0));
  return to && { to, path, side };
}
