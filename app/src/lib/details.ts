// What the Information pane says about a file (M4_PLAN section 3.5, ADR-0018): its links and
// those that lead to it, put together from its header, its text and the index of the project.

import type { HeaderLink } from "./engine";

/** Where in the project a file is. The folder of an entry of the Compendium is its type. */
export type FileGroup =
  | "characters"
  | "settings"
  | "organizations"
  | "systems"
  | "themes"
  | "publications"
  | "research"
  | "archive"
  | "other";

/** In the order they show. */
export const GROUP_NAMES: Readonly<Record<FileGroup, string>> = {
  characters: "Characters",
  settings: "Settings",
  organizations: "Organizations",
  systems: "Systems",
  themes: "Themes",
  publications: "Publications",
  research: "Research",
  archive: "Archive",
  other: "Other files",
};

export interface ProjectFile {
  readonly path: string;
  /** The name the user sees. */
  readonly name: string;
  readonly group: FileGroup;
}

/** Where a link leads (`TargetData` in app/src-tauri). */
export type LinkTarget =
  | { readonly leads: "to"; readonly file: ProjectFile }
  | { readonly leads: "unclear" | "here" | "nowhere"; readonly file?: undefined };

/** What the index knows about a file (`Lookup` in app/src-tauri). */
export interface Lookup {
  /** It is a Markdown file, so links to and from it count. */
  readonly isText: boolean;
  readonly isEntry: boolean;
  /** Where each of the targets leads that were asked for. */
  readonly targets: readonly LinkTarget[];
  /** The other files that link to it, with the kinds of those in their headers. */
  readonly from: ReadonlyArray<{ readonly file: ProjectFile; readonly kinds: ReadonlyArray<string | null>; readonly inText: boolean }>;
}

/** An entry of the Compendium that fits what the user looks for. */
export interface FoundEntry {
  readonly file: ProjectFile;
  /** The other name or the keyword that fits, if the name of the file does not. */
  readonly by: string | null;
  /** What to write in a link to it, or null if no link can lead there. */
  readonly target: string | null;
}

/** All links of one kind between the file and another one, in one direction. */
export interface LinkRow {
  readonly file: ProjectFile;
  /** The kind of a relationship, as the file with the link names it. */
  readonly kind: string | null;
  /** What those in the header of this file say. */
  readonly own: readonly string[];
  /** The header of the other file has it. */
  readonly other: boolean;
}

/** Links that lead to no file, or to none in particular. */
export interface LostRow {
  readonly target: string;
  readonly kind: string | null;
  readonly unclear: boolean;
  /** It is in the header, and not only in the text. */
  readonly own: boolean;
}

export interface RowGroup {
  readonly group: FileGroup;
  readonly rows: readonly LinkRow[];
}

export interface FileLinks {
  readonly to: readonly RowGroup[];
  readonly lost: readonly LostRow[];
  readonly from: readonly RowGroup[];
}

/** Whether a row can be taken out of a header; otherwise the link is only in a text. */
export function isAssigned({ own, other }: LinkRow): boolean {
  return own.length > 0 || other;
}

/**
 * The links of the file at `path`. `lookup` was asked for the targets of `links`, which are
 * those in its header, and then for `texts`, what the links in its text name. A link of the
 * same kind that both files have in the header shows once.
 */
export function linksOf(path: string, links: readonly HeaderLink[], texts: readonly string[], lookup: Lookup): FileLinks {
  const to = new Map<string, LinkRow>();
  const lost = new Map<string, LostRow>();
  const key = (file: ProjectFile, kind: string | null): string => JSON.stringify([file.path, kind]);
  const all = [...links.map(({ target, kind }) => ({ target, kind })), ...texts.map((target) => ({ target, kind: null }))];
  const linked = new Set<string>();
  for (const [i, { target, kind }] of all.entries()) {
    const found = lookup.targets[i];
    const own = i < links.length ? [target] : [];
    if (!found || found.leads === "here" || target === "") continue;
    if (found.leads !== "to") {
      const isOwn = own.length > 0;
      const same = JSON.stringify([target, kind]);
      if (isOwn || !linked.has(target)) lost.set(same, { target, kind, unclear: found.leads === "unclear", own: isOwn });
      linked.add(target);
      continue;
    }
    const { file } = found;
    // One that is only in the text does not show next to one from the header.
    if (file.path === path || (own.length === 0 && linked.has(file.path))) continue;
    linked.add(file.path);
    const row = to.get(key(file, kind));
    to.set(key(file, kind), { file, kind, own: [...(row?.own ?? []), ...own], other: false });
  }

  const from: LinkRow[] = [];
  for (const { file, kinds, inText } of lookup.from) {
    let shows = false;
    for (const kind of new Set(kinds)) {
      const same = to.get(key(file, kind));
      if (same && same.own.length > 0) to.set(key(file, kind), { ...same, other: true });
      else {
        from.push({ file, kind, own: [], other: true });
        shows = true;
      }
    }
    if (inText && !shows) from.push({ file, kind: null, own: [], other: false });
  }
  return { to: grouped([...to.values()]), lost: [...lost.values()], from: grouped(from) };
}

function grouped(rows: readonly LinkRow[]): RowGroup[] {
  const groups = Object.keys(GROUP_NAMES) as FileGroup[];
  return groups
    .map((group) => ({ group, rows: rows.filter((row) => row.file.group === group) }))
    .filter(({ rows }) => rows.length > 0);
}

/** The words in what was typed or pasted, separated by commas or lines. */
export function wordsIn(text: string): string[] {
  return text
    .split(/[,\n]/)
    .map((word) => word.trim())
    .filter((word) => word !== "");
}

/** Whether Lexi can show the file. */
export function isShowable({ path }: ProjectFile): boolean {
  return /\.(md|markdown|txt)$/i.test(path);
}
