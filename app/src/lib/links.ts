// What can be chosen for a link in the text, and what following one asks (M4_PLAN section 3.7).

import type { FoundEntry } from "./details";
import { isWritable, partsOf, type Box, type LinkQuery } from "./editor/linking";
import { destinations, type Destination, type ProjectItem } from "./project";

/** A line of the list. */
export type LinkOffer =
  | {
      readonly what: "file";
      readonly entry: FoundEntry;
      /** What the link says in its brackets. */
      readonly to: string;
      /** What it shows, if the user does not say. */
      readonly words: string;
    }
  | { readonly what: "web"; readonly address: string }
  /** Makes an entry with this name. */
  | { readonly what: "new"; readonly name: string };

/** As `Web::is_address` in lexi-core, for one that is typed: without spaces. */
export function isAddress(text: string): boolean {
  return /^(https?:\/\/|mailto:)\S+$/i.test(text);
}

/** What is typed in the field of "Link to…": an address can have a `|` or a `#` in it. */
export function queryOf(typed: string): Pick<LinkQuery, "name" | "place" | "words"> {
  const text = typed.trim();
  return isAddress(text) ? { name: text, place: "", words: null } : partsOf(typed);
}

/** A target with the place in the file, unless a link cannot say that. */
export function withPlace(target: string, place: string): string {
  return isWritable(target + place) ? target + place : target;
}

/**
 * What the list has for what was typed. `path` is the file with the text, which is not offered,
 * or null if it is in no project: then there are no files.
 */
export function offersFor(
  { name, place }: Pick<LinkQuery, "name" | "place">,
  found: readonly FoundEntry[],
  path: string | null,
): LinkOffer[] {
  if (isAddress(name + place)) return [{ what: "web", address: name + place }];
  if (path === null) return [];
  const files = found.flatMap((entry): LinkOffer[] => {
    const { file, by, target } = entry;
    // Another name of an entry is also what the text is to show.
    return target === null || file.path === path ? [] : [{ what: "file", entry, to: target, words: by ?? file.name }];
  });
  const isThere = found.some(({ file }) => file.entry !== null && file.name.toLowerCase() === name.toLowerCase());
  // One with a name that no link can say would not be found again.
  const isNew = !isThere && isWritable(name);
  return isNew ? [...files, { what: "new", name }] : files;
}

/** The place in a file that a link names, such as `#Youth`, or an empty text. */
export function placeIn(target: string): string {
  const at = target.indexOf("#");
  return at < 0 ? "" : target.slice(at);
}

/** The name of the file to make for a link that leads nowhere. */
export function nameToMake(target: string): string {
  const path = target.replace(/#.*$/, "").trim();
  return (path.split("/").at(-1) ?? "").replace(/\.(md|markdown)$/i, "").trim();
}

/** The folder that such a link names, if the project has it. */
export function folderToMake(target: string, folders: readonly Destination[]): string | null {
  const path = target.replace(/#.*$/, "").trim().toLowerCase();
  const wanted = path.slice(0, Math.max(0, path.lastIndexOf("/")));
  return folders.find((f) => wanted !== "" && f.path.toLowerCase() === wanted)?.path ?? null;
}

/** The folders for a new file: those for entries in the Compendium, and behind them the `others`. */
export function foldersForNew(items: readonly ProjectItem[], compendium: string, others: boolean): Destination[] {
  const all = destinations(items, []).map((f) => ({ ...f, isHere: false }));
  const top = compendium.toLowerCase();
  const isEntries = ({ path }: Destination): boolean => path.toLowerCase().startsWith(`${top}/`);
  // The Compendium itself is no place for an entry: its folder gives it its type.
  const entries = all.filter(isEntries).map((f) => ({ ...f, level: f.level - 1 }));
  const rest = all.filter((f) => !isEntries(f) && f.path.toLowerCase() !== top);
  return others || entries.length === 0 ? [...entries, ...rest] : entries;
}

interface Size {
  readonly width: number;
  readonly height: number;
}

const GAP = 4;

/** Where something shows next to a place in the text: under it, or above it if there is no room. */
export function placeNear(box: Box, { width, height }: Size, window: Size): { left: number; top: number } {
  const fits = box.bottom + GAP + height <= window.height;
  const top = fits || box.top - GAP - height < 0 ? box.bottom + GAP : box.top - GAP - height;
  return {
    left: Math.max(GAP, Math.min(box.left, window.width - width - GAP)),
    top: Math.max(GAP, Math.min(top, window.height - height - GAP)),
  };
}
