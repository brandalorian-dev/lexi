// A project as the interface sees it: its tree, and the rows of it that the Explorer
// shows (M3_PLAN sections 3.4 and 3.5). Pure functions.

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
  readonly items: readonly ProjectItem[];
  readonly problems: readonly Problem[];
}

export interface ProjectData {
  /** The project's folder. */
  readonly root: string;
  readonly name: string;
  /** `lexi.yaml` could be understood. */
  readonly readable: boolean;
  readonly items: readonly ProjectItem[];
  readonly problems: readonly Problem[];
}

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
 * One of the project's folders. On disk its name can be in other upper or lower case, it
 * can be a link that Lexi does not follow, and a file can have taken its name.
 */
function fixedFolder(items: readonly ProjectItem[], name: FixedName): ProjectItem | undefined {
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

/** What can be done with the selected items. */
export interface Possible {
  readonly rename: boolean;
  readonly archive: boolean;
  readonly restore: boolean;
  readonly remove: boolean;
}

export const NOTHING_POSSIBLE: Possible = { rename: false, archive: false, restore: false, remove: false };

export function possible(items: readonly ProjectItem[], chosen: readonly ProjectItem[]): Possible {
  if (chosen.length === 0 || chosen.some((i) => i.fixed)) return NOTHING_POSSIBLE;
  const archive = fixedFolder(items, "Archive")?.path;
  return {
    rename: chosen.length === 1,
    archive: !chosen.some((i) => archive !== undefined && isIn(i.path, archive)),
    restore: chosen.every((i) => parentOf(i.path) === archive),
    remove: true,
  };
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
}

/** Where something is after an operation, or null if it is gone. */
export function placeAfter({ moved }: Done, path: string): string | null {
  const move = moved.find(([from]) => from !== "" && isIn(path, from));
  if (!move) return path;
  const [from, to] = move;
  return to === "" ? null : to + path.slice(from.length);
}

/** What of an operation did not work while the rest did, or null. */
export function noticeOf(done: Done, items: readonly ProjectItem[]): string | null {
  const name = (path: string): string => findItem(items, path)?.name ?? path.replace(/^.*\//, "");
  const notices = [
    ...done.untitled.map((path) => `The full name could not be kept, so it is called ${name(path)} now.`),
    ...done.unordered.map(
      (path) => `The order in ${path === "" ? "the project" : name(path)} could not be kept: its folder.yaml cannot be changed.`,
    ),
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
