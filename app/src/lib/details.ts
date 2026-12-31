// What the Information pane says about a file (M4_PLAN section 3.5, ADR-0018): its links and
// those that lead to it, put together from its header, its text and the index of the project.

import type { HeaderLink } from "./engine";
import type { FormKey } from "./forms";
import { ALWAYS, sameTimes, type Times } from "./moments";
import type { NameKind } from "./names";
import type { Rank } from "./titles";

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

/** The types of entries. A place and a period are both settings. */
export type EntryType = "character" | "place" | "period" | "organization" | "system" | "theme";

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
  /** Null for a file that is no entry of the Compendium. */
  readonly entry: EntryType | null;
}

/** The form of an entry, and what other entries have in theirs (`FormData` in app/src-tauri). */
export interface EntryForm {
  readonly key: FormKey;
  readonly entry: EntryType;
  /** What a page of this type starts with, each with its level. */
  readonly headings: ReadonlyArray<readonly [level: number, text: string]>;
  readonly nameKinds: readonly NameKind[];
  readonly usedNameKinds: readonly string[];
  readonly fieldNames: readonly string[];
  readonly values: ReadonlyArray<readonly [field: string, values: readonly string[]]>;
  /** The names of other entries, by their kind. */
  readonly names: ReadonlyArray<readonly [kind: string, names: readonly string[]]>;
  readonly familyFirst: boolean;
  /** Those of the organizations that a character is a member of. */
  readonly ranks: readonly Rank[];
}

/** Where a link leads (`TargetData` in app/src-tauri). */
export type LinkTarget =
  | { readonly leads: "to"; readonly file: ProjectFile }
  | { readonly leads: "unclear" | "here" | "nowhere"; readonly file?: undefined };

/** What the index knows about a file (`Lookup` in app/src-tauri). */
export interface Lookup {
  readonly name: string;
  /** It is a Markdown file, so links to and from it count. */
  readonly isText: boolean;
  /** Null for a file that is no entry. */
  readonly form: EntryForm | null;
  /** What the Compendium is called. */
  readonly compendium: string;
  /** Where each of the targets leads that were asked for. */
  readonly targets: readonly LinkTarget[];
  readonly from: readonly LinkedFrom[];
  /** The kinds of relationships there are in the project. */
  readonly relationships: readonly Relationship[];
}

/** Another file that links to it. */
export interface LinkedFrom {
  readonly file: ProjectFile;
  /** The kinds of the links in its header, and what is noted about each. */
  readonly kinds: ReadonlyArray<string | null>;
  readonly notes: ReadonlyArray<string | null>;
  readonly times: readonly Times[];
  readonly inText: boolean;
}

/** What links in a header say besides their target: a kind, if any, and when it holds. */
export interface Bond extends Times {
  readonly kind: string | null;
}

export const bondOf = (kind: string | null, times: Times = ALWAYS): Bond => ({ kind, after: times.after, until: times.until });

export function sameBond(a: Bond, b: Bond): boolean {
  return a.kind === b.kind && sameTimes(a, b);
}

/** As the engine takes it: empty texts for what there is not. */
export const bondTexts = ({ kind, after, until }: Bond): string[] => [kind ?? "", after ?? "", until ?? ""];

/** What happens to links in a header: they get another bond, go (null), or get a note. */
export type LinkChange = { readonly into: Bond | null } | { readonly note: string };

/** A kind of relationship, with its name for the other side if that is another one. */
export interface Relationship {
  readonly name: string;
  readonly other: string | null;
  /** Under what it stands in a menu, if there are many. */
  readonly heading: string | null;
  /** The types of the two entries, seen from the side of `name`; empty for any two. */
  readonly between: ReadonlyArray<readonly [EntryType, EntryType]>;
}

/** An entry of the Compendium that fits what the user looks for. */
export interface FoundEntry {
  readonly file: ProjectFile;
  /** The other name or the keyword that fits, if the name of the file does not. */
  readonly by: string | null;
  /** What to write in a link to it, or null if no link can lead there. */
  readonly target: string | null;
}

/** All links without a kind between the file and another one, in one direction. */
export interface LinkRow {
  readonly file: ProjectFile;
  /** What those in the header of this file say. */
  readonly own: readonly string[];
  /** When they hold, each once. */
  readonly times: readonly Times[];
  /** The header of the other file has it. */
  readonly other: boolean;
  /** When it holds there. */
  readonly otherTimes: readonly Times[];
}

/** A relationship of the file with another one, which one of them or both have in the header. */
export interface RelationRow {
  readonly file: ProjectFile;
  /** What it is called from this side. */
  readonly label: string;
  /** What the links in the header of this file say. */
  readonly own: readonly string[];
  /** Its kind in the header of the other file, if it has it. */
  readonly other: string | null;
  readonly note: string;
  readonly times: Times;
  /** Lexi does not know the kind, so `label` may be meant from the other side. */
  readonly isUnknown: boolean;
}

/** Links that lead to no file, or to none in particular. */
export interface LostRow {
  readonly target: string;
  readonly kind: string | null;
  readonly times: Times;
  readonly unclear: boolean;
  /** It is in the header, and not only in the text. */
  readonly own: boolean;
}

export interface RowGroup {
  readonly group: FileGroup;
  readonly rows: readonly LinkRow[];
}

export interface FileLinks {
  readonly relations: readonly RelationRow[];
  readonly to: readonly RowGroup[];
  readonly lost: readonly LostRow[];
  readonly from: readonly RowGroup[];
}

const eachOnce = (all: readonly Times[]): Times[] => all.filter((t, i) => all.findIndex((other) => sameTimes(other, t)) === i);

/** Whether a row can be taken out of a header; otherwise the link is only in a text. */
export function isAssigned({ own, other }: LinkRow): boolean {
  return own.length > 0 || other;
}

/**
 * The links of the file at `path`. `lookup` was asked for the targets of `links`, which are
 * those in its header, and then for `texts`, what the links in its text name. What both files
 * have in the header shows once.
 */
export function linksOf(path: string, links: readonly HeaderLink[], texts: readonly string[], lookup: Lookup): FileLinks {
  const to = new Map<string, LinkRow>();
  const relations = new Map<string, RelationRow>();
  const lost = new Map<string, LostRow>();
  const key = (file: ProjectFile, label: string, { after, until }: Times): string => JSON.stringify([file.path, label, after, until]);
  const here = lookup.form?.entry ?? null;
  const all: HeaderLink[] = [...links, ...texts.map((target) => ({ target, kind: null, note: null, ...ALWAYS }))];
  const linked = new Set<string>();
  for (const [i, { target, kind, note, after, until }] of all.entries()) {
    const found = lookup.targets[i];
    const own = i < links.length ? [target] : [];
    if (!found || found.leads === "here" || target === "") continue;
    if (found.leads !== "to") {
      const isOwn = own.length > 0;
      const same = JSON.stringify([target, kind, after, until]);
      if (isOwn || !linked.has(target)) lost.set(same, { target, kind, times: { after, until }, unclear: found.leads === "unclear", own: isOwn });
      linked.add(target);
      continue;
    }
    const { file } = found;
    // One that is only in the text does not show next to one from the header.
    if (file.path === path || (own.length === 0 && linked.has(file.path))) continue;
    linked.add(file.path);
    if (kind !== null) {
      const times = { after, until };
      const row = relations.get(key(file, kind, times));
      const isUnknown = otherSide(kind, lookup.relationships, here, file.entry) === null;
      relations.set(key(file, kind, times), {
        file,
        label: kind,
        own: [...(row?.own ?? []), ...own],
        other: null,
        note: row?.note || (note ?? ""),
        times,
        isUnknown,
      });
      continue;
    }
    const row = to.get(file.path);
    const times = own.length > 0 ? eachOnce([...(row?.times ?? []), { after, until }]) : [];
    to.set(file.path, { file, own: [...(row?.own ?? []), ...own], times, other: false, otherTimes: [] });
  }

  const from: LinkRow[] = [];
  for (const { file, kinds, notes, times: all, inText } of lookup.from) {
    for (const [i, kind] of kinds.entries()) {
      if (kind === null) continue;
      const seen = otherSide(kind, lookup.relationships, file.entry, here);
      const label = seen ?? kind;
      const times = all[i] ?? ALWAYS;
      const row = relations.get(key(file, label, times));
      const note = row?.note || (notes[i] ?? "");
      relations.set(key(file, label, times), { file, label, own: row?.own ?? [], other: kind, note, times, isUnknown: seen === null });
    }
    const same = to.get(file.path);
    const isAssigned = kinds.includes(null);
    const otherTimes = eachOnce(kinds.flatMap((kind, i) => (kind === null ? [all[i] ?? ALWAYS] : [])));
    if (isAssigned && same && same.own.length > 0) to.set(file.path, { ...same, other: true, otherTimes });
    else if (isAssigned || (inText && kinds.length === 0)) from.push({ file, own: [], times: [], other: isAssigned, otherTimes });
  }
  return { relations: [...relations.values()], to: grouped([...to.values()]), lost: [...lost.values()], from: grouped(from) };
}

/** Its names from this side, each with that for the other side. */
function sidesOf({ name, other, between }: Relationship) {
  const back = between.map(([a, b]) => [b, a] as const);
  if (other === null) return [{ name, other: name, between: [...between, ...back] }];
  return [
    { name, other, between },
    { name: other, other: name, between: back },
  ];
}

/**
 * What a kind of relationship is called from the other side, or null if Lexi does not know
 * it. Some mean something else between other types of entries: a character lives in a place,
 * which is its home, or in a period.
 */
export function otherSide(
  kind: string,
  all: readonly Relationship[],
  here: EntryType | null,
  there: EntryType | null,
): string | null {
  const sides = all.flatMap(sidesOf).filter(({ name }) => name.toLowerCase() === kind.toLowerCase());
  const fits = sides.find(({ between }) => between.some(([a, b]) => a === here && b === there));
  return (fits ?? sides[0])?.other ?? null;
}

const TYPE_NAMES: Readonly<Record<EntryType, string>> = {
  character: "Characters",
  place: "Places",
  period: "Periods",
  organization: "Organizations",
  system: "Systems",
  theme: "Themes",
};

/** A kind as it can be chosen, with the types that the other entry can have; empty for any. */
export interface KindChoice {
  readonly name: string;
  readonly with: readonly EntryType[];
}

/**
 * The kinds for an entry of the type `here`, from its side, under their headings: those with
 * an entry of the type `there`, or with any if that is undefined.
 */
export function kindGroups(
  all: readonly Relationship[],
  here: EntryType | null,
  there?: EntryType | null,
): Array<{ heading: string; kinds: KindChoice[] }> {
  const groups = new Map<string, KindChoice[]>();
  const known = new Map<string, KindChoice>();
  for (const relationship of all) {
    for (const { name, between } of sidesOf(relationship)) {
      const types = between.filter(([a, b]) => a === here && (there === undefined || b === there)).map(([, b]) => b);
      if (between.length > 0 && types.length === 0) continue;
      const same = known.get(name);
      if (same) {
        // It stays under the first heading, and goes with both.
        const both = { name, with: same.with.length === 0 || types.length === 0 ? [] : [...same.with, ...types] };
        for (const kinds of groups.values()) kinds.splice(0, kinds.length, ...kinds.map((k) => (k.name === name ? both : k)));
        known.set(name, both);
        continue;
      }
      const [type] = types;
      const heading = relationship.heading ?? (type === undefined ? "Any" : TYPE_NAMES[type]);
      const choice = { name, with: Array.from(new Set(types)) };
      known.set(name, choice);
      groups.set(heading, [...(groups.get(heading) ?? []), choice]);
    }
  }
  return Array.from(groups, ([heading, kinds]) => ({ heading, kinds }));
}

/** Whether a key is for the input method: WebKit sends its last one after it has ended. */
export function isInputMethodKey(e: KeyboardEvent): boolean {
  return e.isComposing || e.keyCode === 229;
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

/** What was taken over from a field with Enter, until something else is typed there. */
const entered = new WeakMap<EventTarget, string>();

/** Takes the value of a field over, as leaving it does. */
export function takeNow(field: HTMLInputElement): void {
  entered.set(field, field.value);
  field.addEventListener("input", () => entered.delete(field), { once: true });
  field.dispatchEvent(new Event("change", { bubbles: true }));
}

/** Whether what is in a field was taken over with Enter already. */
export function isTaken(field: HTMLInputElement): boolean {
  return entered.get(field) === field.value;
}

/**
 * Whether a webview says again what Enter has done already, when the field is left. WebView2
 * does that also for a field that goes away with its value, whose row is another one by then.
 */
export function isRepeated(e: Event): boolean {
  const { target } = e;
  return e.isTrusted && target instanceof HTMLInputElement && isTaken(target);
}
