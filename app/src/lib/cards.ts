// The cards of a folder (M4_PLAN section 3.10): what is in it, in its order, with the abstract
// and the tags of each. They are the same items as in the tree of the Explorer, and share its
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

/** The card that a key leads to, if one does. The cards stand in rows of so many columns. */
export function cardStep(paths: readonly string[], at: string | null, key: string, columns: number): string | null {
  const from = at === null ? -1 : paths.indexOf(at);
  const last = paths.length - 1;
  const to = ((): number | undefined => {
    switch (key) {
      case "ArrowRight":
        return from + 1;
      case "ArrowLeft":
        return from - 1;
      case "ArrowDown":
        // Into the last row also where that is shorter.
        if (from < 0) return 0;
        return Math.floor(from / columns) < Math.floor(last / columns) ? Math.min(from + columns, last) : undefined;
      case "ArrowUp":
        return from - columns;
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

/** Where dragged cards would land. */
export interface CardDrop {
  readonly to: MoveTo;
  /** The card or folder that shows it. */
  readonly path: string;
  /** The side of the card where they go; null if they go into the folder. */
  readonly side: "before" | "after" | null;
}

/** Into a folder: one of those on the cards, or one of the path above them. */
export function dropInto(moved: readonly string[], folder: string): CardDrop | null {
  const isMoved = moved.some((m) => isIn(folder, m));
  if (isMoved || moved.every((m) => parentOf(m) === folder)) return null;
  return { to: { folder, place: null }, path: folder, side: null };
}

/**
 * Where cards land that are dropped on another: in front of it or behind it, or in it if it is
 * a folder. `part` says how far along the card the mouse is, from 0 to 1. Null if nothing would
 * change. The Archive has no order of its own.
 */
export function cardDropAt(items: readonly ProjectItem[], moved: readonly string[], path: string, part: number): CardDrop | null {
  const item = findItem(items, path);
  if (!item) return null;
  const archive = fixedFolder(items, "Archive");
  if (archive && isIn(path, archive.path)) return null;
  const isMiddle = part >= 0.25 && part <= 0.75;
  if (item.fixed || (item.kind === "folder" && isMiddle)) return item.kind === "folder" ? dropInto(moved, path) : null;
  const folder = parentOf(path);
  const side = part < 0.5 ? "before" : "after";
  const to = moveInFront(items, moved, folder, movableIn(items, folder).indexOf(path) + (side === "after" ? 1 : 0));
  return to && { to, path, side };
}
