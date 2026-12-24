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
  if (item && !(archive && findItem([archive], item.path))) {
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
