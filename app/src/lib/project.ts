// A project as the interface sees it: its tree, and the rows of it that the Explorer
// shows (M3_PLAN sections 3.4 and 3.5). Pure functions.

import type { StyleSetting, StyleValues } from "./engine";
import type { LinkChanges, MomentNames, Rework } from "./files";

export type ItemKind = "folder" | "text" | "other" | "folderLink";

/** What about a folder could not be read (`FolderProblem` in lexi-project). */
export type Problem = "unreadable" | "order" | "names";

export interface ProjectItem {
  /** The name the user sees. */
  readonly name: string;
  /** The place in the project, with `/` between the names on disk. */
  readonly path: string;
  readonly kind: ItemKind;
  /** One of the folders every project has. */
  readonly fixed: boolean;
  /** It is an entry of the Compendium, so its page is made from what is filled in (profile.ts). */
  readonly entry: boolean;
  /** Its abstract, if it is a folder that has one. */
  readonly summary: string | null;
  /** Those of a folder. */
  readonly tags: readonly string[];
  readonly items: readonly ProjectItem[];
  readonly problems: readonly Problem[];
}

export interface ProjectData {
  /** The project's folder. */
  readonly root: string;
  readonly name: string;
  /** `lexi.yaml` could be understood. */
  readonly readable: boolean;
  /** What the Compendium is called, and its folder. */
  readonly compendium: string;
  /** The moments of the story, in their order (moments.ts). */
  readonly moments: readonly string[];
  readonly style: ProjectStyle;
  readonly items: readonly ProjectItem[];
  readonly problems: readonly Problem[];
}

/** The style for what the files do not set themselves, as `lexi.yaml` has it. */
export interface ProjectStyle {
  readonly settings: StyleValues;
  /** Settings whose value there Lexi cannot use. */
  readonly unusable: readonly StyleSetting[];
  /** Why the style can be neither read nor changed, if so. */
  readonly problem: "invalid" | "notEntries" | null;
}

/** What another name for the Compendium means (`CompendiumData` in app/src-tauri). */
export interface CompendiumChange {
  readonly possible: boolean;
  /** So many links name its folder, and are changed with it. */
  readonly links: number;
}

/** Changes of settings; null takes one out. */
export type StyleChanges = Partial<Record<StyleSetting, string | null>>;

type FixedName = "Publications" | "Archive";

// Paths

function isWindowsPath(path: string): boolean {
  return /^([a-z]:|\\\\)/i.test(path);
}

/** The path on disk of an item. */
export function fullPath(root: string, path: string): string {
  const windows = isWindowsPath(root);
  const base = root.replace(windows ? /[\\/]+$/ : /\/+$/, "");
  return windows ? `${base}\\${path.replaceAll("/", "\\")}` : `${base}/${path}`;
}

/** The place in the project of a file on disk, or null if it is somewhere else. */
export function placeIn(root: string, path: string): string | null {
  const windows = isWindowsPath(root);
  const plain = (p: string): string => (windows ? p.replaceAll("\\", "/") : p);
  const base = `${plain(root).replace(/\/+$/, "")}/`;
  const start = plain(path).slice(0, base.length);
  const same = windows ? start.toLowerCase() === base.toLowerCase() : start === base;
  return same ? plain(path).slice(base.length) : null;
}

export function parentOf(path: string): string {
  return path.slice(0, Math.max(0, path.lastIndexOf("/")));
}

/** The folders a place is in, the outermost first. */
export function foldersAbove(path: string): string[] {
  const names = path.split("/").slice(0, -1);
  return names.map((_, i) => names.slice(0, i + 1).join("/"));
}

// The tree

export function findItem(items: readonly ProjectItem[], path: string): ProjectItem | null {
  for (const item of items) {
    if (item.path === path) return item;
    if (path.startsWith(`${item.path}/`)) return findItem(item.items, path);
  }
  return null;
}

/** Whether Lexi can open the file. Pictures and the like wait for M7. */
export function canOpen(item: ProjectItem): boolean {
  return item.kind === "text" || (item.kind === "other" && /\.txt$/i.test(item.path));
}

/**
 * The items of a tree that was read again, with those of the old one wherever nothing has
 * changed, in them either. The Explorer then leaves their rows alone.
 */
export function keepItems(old: readonly ProjectItem[], now: readonly ProjectItem[]): readonly ProjectItem[] {
  const before = new Map(old.map((item) => [item.path, item]));
  const kept = now.map((item) => {
    const was = before.get(item.path);
    if (!was) return item;
    const items = keepItems(was.items, item.items);
    const isSame =
      items === was.items &&
      item.name === was.name &&
      item.kind === was.kind &&
      item.fixed === was.fixed &&
      item.summary === was.summary &&
      item.tags.join("\n") === was.tags.join("\n") &&
      item.problems.join() === was.problems.join();
    return isSame ? was : { ...item, items };
  });
  return kept.length === old.length && kept.every((item, i) => item === old[i]) ? old : kept;
}

/** The places of all files that Lexi can open. */
export function filesIn(items: readonly ProjectItem[]): string[] {
  return items.flatMap((i) => (canOpen(i) ? [i.path] : filesIn(i.items)));
}

/**
 * One of the project's folders. On disk its name can be in other upper or lower case, it
 * can be a link that Lexi does not follow, and a file can have taken its name.
 */
export function fixedFolder(items: readonly ProjectItem[], name: FixedName): ProjectItem | undefined {
  return items.find((i) => i.fixed && i.kind === "folder" && i.path.toLowerCase() === name.toLowerCase());
}

/** Where a new file goes that has no other place: the first manuscript, or Publications. */
function firstManuscript(items: readonly ProjectItem[]): ProjectItem | undefined {
  const publications = fixedFolder(items, "Publications");
  return publications?.items.find((i) => i.kind === "folder") ?? publications;
}

/** The folders that are open in a project that was never opened before. */
export function foldersOpenAtFirst(items: readonly ProjectItem[]): string[] {
  const manuscript = firstManuscript(items);
  return manuscript ? [...foldersAbove(manuscript.path), manuscript.path] : [];
}

/** Whether `path` is `folder` or something in it. */
export function isIn(path: string, folder: string): boolean {
  return path === folder || path.startsWith(`${folder}/`);
}

export interface NewPlace {
  folder: string;
  /** The item it goes behind; null puts it last. */
  after: string | null;
}

/**
 * Where a new file goes: into the selected folder, or behind the selected file. Without a
 * selection, and from the Archive, it goes into the first manuscript. Null if there is none.
 */
export function placeForNew(items: readonly ProjectItem[], selected: string | null): NewPlace | null {
  const item = selected === null ? null : findItem(items, selected);
  const archive = fixedFolder(items, "Archive");
  if (item && !(archive && isIn(item.path, archive.path))) {
    if (item.kind === "folder") return { folder: item.path, after: null };
    return { folder: parentOf(item.path), after: item.path };
  }
  const manuscript = firstManuscript(items);
  return manuscript ? { folder: manuscript.path, after: null } : null;
}

// The rows

export interface ItemRow {
  item: ProjectItem;
  /** From 1, as `aria-level` counts. */
  level: number;
  /** Null for what is not a folder. */
  open: boolean | null;
  position: number;
  count: number;
}

/** The field for the name of a new file. */
export interface NameRow {
  item: null;
  level: number;
}

export type Row = ItemRow | NameRow;

/** The rows that show, from top to bottom. `naming` puts in the field for a new name. */
export function rowsOf(
  items: readonly ProjectItem[],
  open: ReadonlySet<string>,
  naming: NewPlace | null = null,
): Row[] {
  const rows: Row[] = [];
  const add = (inside: readonly ProjectItem[], folder: string, level: number): void => {
    let named = naming?.folder !== folder;
    const field = (): void => {
      if (!named) rows.push({ item: null, level });
      named = true;
    };
    inside.forEach((item, i) => {
      const isOpen = item.kind === "folder" ? open.has(item.path) : null;
      rows.push({ item, level, open: isOpen, position: i + 1, count: inside.length });
      if (isOpen) add(item.items, item.path, level + 1);
      if (naming?.after === item.path) field();
    });
    field();
  };
  add(items, "", 1);
  return rows;
}

/** The rows, with the old ones wherever nothing has changed. */
export function keepRows(old: readonly Row[], now: readonly Row[]): Row[] {
  const before = new Map(old.map((row) => [row.item?.path, row]));
  return now.map((row) => {
    const was = before.get(row.item?.path);
    if (!row.item || !was?.item) return row;
    const isSame =
      row.item === was.item &&
      row.level === was.level &&
      row.open === was.open &&
      row.position === was.position &&
      row.count === was.count;
    return isSame ? was : row;
  });
}

/** What the tree puts in the page: a row, or the room of rows that it leaves out. */
export type Part = { row: Row; rows?: undefined; key?: undefined } | { row?: undefined; rows: number; key: string };

/**
 * The rows from `from` up to `to`, with room for all others. Those at `keep` are there
 * wherever they are: the row with the focus must not go when it is scrolled away.
 */
export function partsOf(rows: readonly Row[], from: number, to: number, keep: readonly number[]): Part[] {
  const parts: Part[] = [];
  /** The same part for a row each time, so that a row that stays is not looked at again. */
  const partOf = (row: Row): Part => {
    let part = partsOfRows.get(row);
    if (!part) partsOfRows.set(row, (part = { row }));
    return part;
  };
  let gaps = 0;
  /** The first row that is in no part yet. */
  let next = 0;
  const leaveOut = (until: number): void => {
    // No path of an item starts like this key.
    if (until > next) parts.push({ rows: until - next, key: `/gap/${gaps++}` });
    next = Math.max(next, until);
  };
  const show = (start: number, end: number): void => {
    const first = Math.max(start, next);
    const last = Math.min(end, rows.length);
    if (last <= first) return;
    leaveOut(first);
    for (const row of rows.slice(first, last)) parts.push(partOf(row));
    next = last;
  };
  const spans = [[Math.max(0, from), to], ...keep.map((at) => [at, at + 1])] as [number, number][];
  for (const [start, end] of spans.sort((a, b) => a[0] - b[0])) show(start, end);
  leaveOut(rows.length);
  return parts;
}

const partsOfRows = new WeakMap<Row, Part>();

// Selecting

export interface Selection {
  readonly items: ReadonlySet<string>;
  /** The item the keys go on from, selected or not. */
  readonly current: string | null;
  /** Where a selected range starts. */
  readonly anchor: string | null;
}

export const NOTHING: Selection = { items: new Set(), current: null, anchor: null };

/**
 * How an item is selected: alone; added, or taken out if it is in; with all from the anchor
 * to it; or not at all, to only go there.
 */
export type Selecting = "alone" | "toggle" | "range" | "go";

export function selecting(
  old: Selection,
  how: Selecting,
  path: string,
  rows: readonly Row[],
): Selection {
  switch (how) {
    case "toggle": {
      const items = new Set(old.items);
      if (!items.delete(path)) items.add(path);
      return { items, current: path, anchor: path };
    }
    case "range": {
      const shown = rows.flatMap((r) => r.item?.path ?? []);
      const ends = [shown.indexOf(old.anchor ?? ""), shown.indexOf(path)].sort((a, b) => a - b);
      const [from = -1, to = -1] = ends;
      if (from < 0) return selecting(old, "alone", path, rows);
      return { items: new Set(shown.slice(from, to + 1)), current: path, anchor: old.anchor };
    }
    case "go":
      return { ...old, current: path };
    case "alone":
      return { items: new Set([path]), current: path, anchor: path };
  }
}

/** Only what shows: the user must see what a command is about. */
export function selectionIn(old: Selection, rows: readonly Row[]): Selection {
  const shown = new Set(rows.map((r) => r.item?.path));
  const kept = (path: string | null): string | null => (path !== null && shown.has(path) ? path : null);
  return {
    items: new Set([...old.items].filter((path) => shown.has(path))),
    current: kept(old.current),
    anchor: kept(old.anchor),
  };
}

/** The selected items from top to bottom, without those in a folder that is selected too. */
export function chosenItems(rows: readonly Row[], { items }: Selection): ProjectItem[] {
  const chosen: ProjectItem[] = [];
  for (const { item } of rows) {
    const last = chosen.at(-1);
    if (item && items.has(item.path) && !(last && isIn(item.path, last.path))) chosen.push(item);
  }
  return chosen;
}

/** What can be done with the selected items, by the names of the commands. */
export interface Possible {
  /** It is a file that Lexi can open. */
  readonly openAcross: boolean;
  readonly rename: boolean;
  readonly moveTo: boolean;
  readonly moveUp: boolean;
  readonly moveDown: boolean;
  readonly archive: boolean;
  readonly restore: boolean;
  readonly remove: boolean;
  /** Puts what is in the selected folder in the order of the names. */
  readonly sort: boolean;
}

export const NOTHING_POSSIBLE: Possible = {
  openAcross: false,
  rename: false,
  moveTo: false,
  moveUp: false,
  moveDown: false,
  archive: false,
  restore: false,
  remove: false,
  sort: false,
};

export function possible(items: readonly ProjectItem[], chosen: readonly ProjectItem[]): Possible {
  const [first] = chosen;
  if (!first) return NOTHING_POSSIBLE;
  const sort = chosen.length === 1 && first.items.filter((i) => !i.fixed).length > 1;
  if (chosen.some((i) => i.fixed)) return { ...NOTHING_POSSIBLE, sort };
  const archive = fixedFolder(items, "Archive")?.path;
  return {
    openAcross: chosen.length === 1 && canOpen(first),
    rename: chosen.length === 1,
    moveTo: true,
    moveUp: stepTo(items, chosen, "up") !== null,
    moveDown: stepTo(items, chosen, "down") !== null,
    archive: !chosen.some((i) => archive !== undefined && isIn(i.path, archive)),
    restore: chosen.every((i) => parentOf(i.path) === archive),
    remove: true,
    sort,
  };
}

// Moving

/** Where moved items go. */
export interface MoveTo {
  readonly folder: string;
  /** In front of the others or behind one of them; null: last, or where their names put them. */
  readonly place: "first" | { readonly after: string } | null;
}

/** The items in a folder that can be moved, by their places. The fixed ones are in front of them. */
export function movableIn(items: readonly ProjectItem[], folder: string): string[] {
  const inside = folder === "" ? items : (findItem(items, folder)?.items ?? []);
  return inside.filter((i) => !i.fixed).map((i) => i.path);
}

/** Puts `moved` in front of the item number `index` in a folder. Null if that changes nothing. */
export function moveInFront(
  items: readonly ProjectItem[],
  moved: readonly string[],
  folder: string,
  index: number,
): MoveTo | null {
  const there = movableIn(items, folder);
  const stay = (paths: string[]): string[] => paths.filter((p) => !moved.includes(p));
  const [front, behind] = [stay(there.slice(0, index)), stay(there.slice(index))];
  const after = [...front, ...moved, ...behind];
  if (after.length === there.length && after.every((path, i) => path === there[i])) return null;
  const last = front.at(-1);
  return { folder, place: last === undefined ? "first" : { after: last } };
}

/**
 * One place up or down in their folder. Several items that are apart come together first.
 * Null if they are at the end already, in different folders or in the Archive, where
 * nothing has a place of its own.
 */
export function stepTo(
  items: readonly ProjectItem[],
  chosen: readonly ProjectItem[],
  way: "up" | "down",
): MoveTo | null {
  const paths = chosen.map((i) => i.path);
  const folder = parentOf(paths[0] ?? "");
  if (paths.length === 0 || chosen.some((i) => i.fixed || parentOf(i.path) !== folder)) return null;
  const archive = fixedFolder(items, "Archive");
  if (archive && isIn(folder, archive.path)) return null;
  const there = movableIn(items, folder);
  const at = paths.map((path) => there.indexOf(path));
  const index = way === "up" ? Math.max(0, Math.min(...at) - 1) : Math.max(...at) + 2;
  return moveInFront(items, paths, folder, index);
}

/** Where the mouse is while items are dragged over the tree. */
export interface DragPoint {
  /** The item under it. */
  readonly path: string;
  /** How far down in its row, from 0 to 1. */
  readonly part: number;
  /** The level it is at, going by the indents. */
  readonly level: number;
}

/** Where dragged items would land. */
export interface Drop {
  readonly to: MoveTo;
  /** The edge of the row where a line shows it; null if they go into the folder at `path`. */
  readonly line: { readonly edge: "above" | "below"; readonly level: number } | null;
  readonly path: string;
}

/**
 * Where items land that are dropped: between two others, or in the folder under the mouse.
 * Behind the last item of a folder, the mouse further left puts them behind the folder.
 * In the Archive they get no place of their own. Null if nothing would change.
 */
export function dropAt(
  items: readonly ProjectItem[],
  rows: readonly Row[],
  moved: readonly string[],
  { path, part, level }: DragPoint,
): Drop | null {
  const shown = rows.filter((r): r is ItemRow => r.item !== null);
  const index = shown.findIndex((r) => r.item.path === path);
  const row = shown[index];
  if (!row) return null;
  const { item } = row;
  const isMoved = (folder: string): boolean => moved.some((m) => isIn(folder, m));
  const into = (folder: string): Drop | null =>
    isMoved(folder) || moved.every((m) => parentOf(m) === folder)
      ? null
      : { to: { folder, place: null }, line: null, path: folder };
  const between = (folder: string, at: number, edge: "above" | "below", level: number): Drop | null => {
    const to = isMoved(folder) ? null : moveInFront(items, moved, folder, at);
    return to && { to, line: { edge, level }, path };
  };
  const archive = fixedFolder(items, "Archive");
  if (archive && isIn(path, archive.path)) return into(archive.path);

  const isFolder = item.kind === "folder";
  if (item.fixed) {
    // Its own items can still go in front of the others.
    const first = part > 0.75 && row.open === true && movableIn(items, path).length === item.items.length;
    return first && item.items.length > 0 ? between(path, 0, "below", row.level + 1) : into(path);
  }
  const numberOf = (of: string): number => movableIn(items, parentOf(of)).indexOf(of);
  if (part < (isFolder ? 0.25 : 0.5)) return between(parentOf(path), numberOf(path), "above", row.level);
  if (isFolder && part <= 0.75) return into(path);
  if (row.open && item.items.length > 0) return between(path, 0, "below", row.level + 1);
  // Behind this one, or behind a folder that ends with it.
  const lowest = Math.max(shown[index + 1]?.level ?? 1, 1);
  let at = Math.min(Math.max(level, lowest), row.level);
  const above = (n: number): string => path.split("/").slice(0, n).join("/");
  while (at < row.level && findItem(items, above(at))?.fixed) at++;
  return between(parentOf(above(at)), numberOf(above(at)) + 1, "below", at);
}

/** A folder that items can be moved to. */
export interface Destination {
  readonly path: string;
  readonly name: string;
  readonly level: number;
  /** The names of the folders it is in. */
  readonly within: string;
  /** They are there already. */
  readonly isHere: boolean;
}

/** A question for a folder of the project (MoveDialog.svelte). */
export interface FolderQuestion {
  readonly title: string;
  /** What the button says that does it. */
  readonly button: string;
  readonly folders: readonly Destination[];
  /** The folder that is chosen at first. */
  readonly chosen?: string | null;
  /** Gets the folder that the user chose. The dialog stays open if it returns what went wrong. */
  run(folder: string): Promise<string | null> | null;
  onclosed?(): void;
}

/** The folders for "Move to…". The Archive has a command of its own. */
export function destinations(items: readonly ProjectItem[], chosen: readonly ProjectItem[]): Destination[] {
  const archive = fixedFolder(items, "Archive");
  const found: Destination[] = [];
  const add = (inside: readonly ProjectItem[], level: number, within: string): void => {
    for (const item of inside) {
      if (item.kind !== "folder" || item === archive || chosen.some((c) => c.path === item.path)) continue;
      const isHere = chosen.every((c) => parentOf(c.path) === item.path);
      found.push({ path: item.path, name: item.name, level, within, isHere });
      add(item.items, level + 1, within === "" ? item.name : `${within} › ${item.name}`);
    }
  };
  add(items, 1, "");
  return found;
}

/** What to call items: by name if there is only one. */
export function nameItems(items: readonly ProjectItem[]): string {
  const [first] = items;
  if (items.length === 1 && first) return first.name;
  const isFolder = (i: ProjectItem): boolean => i.kind === "folder" || i.kind === "folderLink";
  const what = items.every(isFolder) ? "folders" : items.some(isFolder) ? "items" : "files";
  return `${items.length} ${what}`;
}

/** The item to go to when others are gone: the next in the same folder, or the one before. */
export function neighbourOf(rows: readonly Row[], gone: readonly string[]): string | null {
  const shown = rows.flatMap((r) => r.item?.path ?? []);
  const isGone = (path: string): boolean => gone.some((g) => isIn(path, g));
  const first = shown.findIndex(isGone);
  if (first < 0) return null;
  const folder = parentOf(shown[first] ?? "");
  const next = shown.slice(first).find((path) => !isGone(path));
  if (next !== undefined && parentOf(next) === folder) return next;
  const above = shown.slice(0, first).reverse();
  return above.find((path) => parentOf(path) === folder || path === folder) ?? next ?? null;
}

// Operations

/** What has happened to links and headers along with an operation. */
export interface Work extends Rework {
  /** The links from what is in these folders have stayed. */
  readonly within: readonly string[];
  /** The files whose header has changed. */
  readonly headers: readonly string[];
}

/** What an operation has done (`DoneData` in app/src-tauri). */
export interface Done {
  /** The old and the new place of each item. A new item has no old one, a deleted one no new one: "". */
  readonly moved: ReadonlyArray<readonly [string, string]>;
  /** The item that failed. Those after it were left alone. */
  readonly failed: { readonly path: string; readonly error: { readonly kind: string; readonly message: string } } | null;
  /** The folders whose order could not be written. */
  readonly unordered: readonly string[];
  /** The items whose full name could not be written. */
  readonly untitled: readonly string[];
  /** Where archived items came from could not be kept right. */
  readonly unrecorded: boolean;
  /** The files in which not all links could follow. */
  readonly unlinked: readonly string[];
  /** The files and folders that have kept the old name of a moment. */
  readonly unrenamed: readonly string[];
  /** The old and the new name of a moment. */
  readonly moments: MomentNames | null;
  /** The only files in which it is that now, or null if no other moment had the name before. */
  readonly momentsIn: readonly string[] | null;
  /** What links named, and what they name now. */
  readonly links: LinkChanges;
  /** What has happened to the words of links to entries, and to the headers of files. */
  readonly work: Work | null;
  /** The files in which links have changed, with the versions they have now. */
  readonly written: ReadonlyArray<readonly [path: string, version: string]>;
  /** The files that say the same as before, although others with such links changed. */
  readonly stayed: readonly string[];
  /** What the backend needs to undo it, or null if nothing has changed that can be undone. */
  readonly undo: unknown;
}

/** Where something is after an operation, or null if it is gone. */
export function placeAfter({ moved }: Done, path: string): string | null {
  // An item can go out of a folder that moves too: the nearest one counts.
  const moves = moved.filter(([from]) => from !== "" && isIn(path, from));
  const [move] = moves.sort(([a], [b]) => b.length - a.length);
  if (!move) return path;
  const [from, to] = move;
  return to === "" ? null : to + path.slice(from.length);
}

function unlinkedNotice(files: readonly string[]): string[] {
  if (files.length === 0) return [];
  const more = files.length > LISTED ? ` and ${files.length - LISTED} more` : "";
  return [`Some links could not be changed. They are in: ${files.slice(0, LISTED).join(", ")}${more}.`];
}

function unrenamedNotice(files: readonly string[]): string[] {
  if (files.length === 0) return [];
  const more = files.length > LISTED ? ` and ${files.length - LISTED} more` : "";
  return [`These still have the old name, so both moments stay in the list: ${files.slice(0, LISTED).join(", ")}${more}.`];
}

/** What to say when Lexi was stopped before all links had followed, and some still cannot. */
export function unfinishedNotice(files: readonly string[], items: readonly ProjectItem[]): string {
  const names = files.map((path) => findItem(items, path)?.name ?? path.replace(/^.*\//, ""));
  return `Lexi was closed before links had followed a renamed or moved file. ${unlinkedNotice(names).join("")}`;
}

/** Links to files that another program has renamed or moved: what they name, and where that file is now. */
export interface LinksLeft {
  readonly root: string;
  readonly links: LinkChanges;
}

/** What to say about them. */
export function leftNotice(links: LinkChanges, items: readonly ProjectItem[]): string {
  const paths = [...new Set(links.map(([, path]) => path))];
  const [path = ""] = paths;
  if (paths.length > 1) return `${paths.length} files were renamed or moved outside Lexi, and links still name the old ones`;
  return `${findItem(items, path)?.name ?? path} was renamed or moved outside Lexi, and links still name the old file`;
}

/** What of an operation did not work while the rest did, or null. */
export function noticeOf(done: Done, items: readonly ProjectItem[]): string | null {
  const name = (path: string): string => findItem(items, path)?.name ?? path.replace(/^.*\//, "");
  const notices = [
    ...done.untitled.map((path) => `The full name could not be kept, so it is called ${name(path)} now.`),
    ...done.unordered.map(
      (path) => `The order in ${path === "" ? "the project" : name(path)} could not be kept: its folder.yaml cannot be changed.`,
    ),
    ...(done.unrecorded
      ? ["Lexi could not keep track of where archived items came from: the Archive's folder.yaml cannot be changed."]
      : []),
    ...unlinkedNotice(done.unlinked.map(name)),
    ...unrenamedNotice(done.unrenamed.map(name)),
  ];
  return notices.join(" ") || null;
}

function countFiles(items: readonly ProjectItem[]): number {
  return items.reduce((n, i) => n + (i.kind === "folder" ? countFiles(i.items) : 1), 0);
}

const LISTED = 5;

/** The question before items are deleted: it names what goes. */
export function deleteQuestion(chosen: readonly ProjectItem[]): { title: string; text: string } {
  const files = (n: number): string => (n === 1 ? "1 file" : `${n} files`);
  const what = ({ name, kind, items }: ProjectItem): string => {
    const inside = kind === "folder" ? countFiles(items) : 0;
    return inside > 0 ? `${name} (with ${files(inside)})` : name;
  };
  const [first] = chosen;
  if (chosen.length === 1 && first) {
    const inside = countFiles(first.items);
    return {
      title: `Delete ${first.name}?`,
      text: inside > 0 ? `The folder goes to the recycle bin with the ${files(inside)} in it.` : "It goes to the recycle bin.",
    };
  }
  const more = chosen.length > LISTED ? ` and ${chosen.length - LISTED} more` : "";
  return {
    title: `Delete ${chosen.length} items?`,
    text: `These go to the recycle bin: ${chosen.slice(0, LISTED).map(what).join(", ")}${more}.`,
  };
}

/** What a key does in the tree: another row to go to, or a folder to open or close. */
export type TreeStep = { go: string } | { toggle: string } | null;

export function treeStep(rows: readonly Row[], at: string | null, key: string): TreeStep {
  const shown = rows.filter((r): r is ItemRow => r.item !== null);
  const index = shown.findIndex((r) => r.item.path === at);
  const row = shown[index];
  const go = (to: ItemRow | undefined): TreeStep => (to ? { go: to.item.path } : null);
  switch (key) {
    case "ArrowDown":
      return go(shown[index + 1]);
    case "ArrowUp":
      return go(row ? shown[index - 1] : shown.at(-1));
    case "Home":
      return go(shown[0]);
    case "End":
      return go(shown.at(-1));
    case "ArrowRight":
      if (row?.open === false) return { toggle: row.item.path };
      return row?.open && row.item.items.length > 0 ? go(shown[index + 1]) : null;
    case "ArrowLeft": {
      if (row?.open) return { toggle: row.item.path };
      const parent = row && parentOf(row.item.path);
      return parent ? { go: parent } : null;
    }
    default:
      return null;
  }
}

const PROBLEMS: Record<Problem, string> = {
  unreadable: "This folder, or a part of it, cannot be read.",
  order: "The order in folder.yaml cannot be read. The files are shown by name, and Lexi does not change that file.",
  names: "Some files have names that Lexi cannot show.",
};

export function problemText(problems: readonly Problem[]): string {
  return problems.map((p) => PROBLEMS[p]).join(" ");
}
