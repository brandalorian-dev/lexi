// What happens when an entry of the Compendium gets another name, or a rank of an organization
// changes (M4_PLAN 3.4, docs/profiles/character.md section 4, organization.md section 3): which
// names change, and what the linked words say then. Nothing here changes anything.

import type { EntryType } from "./details";
import { ALWAYS, timesText } from "./moments";
import {
  afterRename,
  FAMILY,
  fileKind,
  FULL,
  GIVEN,
  isCurrent,
  isOneWord,
  nameOf,
  PRIMARY,
  primaryChoices,
  replacedBy,
  rowsOf,
  settled,
  SPOKEN_KINDS,
  takeApart,
  variants,
  withKept,
  withName,
  withPrimary,
  withPrimaryCorrected,
  type NameContext,
  type NameEntry,
  type NameKind,
  type NameRow,
} from "./names";
import { ABBREVIATION, ADDRESSED, FORMAL_RANK, titleKind } from "./titles";

/** The links that lead to an entry, or to several (`IntoData` in app/src-tauri). */
export interface LinksInto {
  /** What linked words say, and how many say it. */
  readonly words: ReadonlyArray<readonly [words: string, count: number]>;
  readonly relationships: number;
  readonly assignments: number;
  readonly files: number;
}

/** An entry with the links to it (`EntryData` in app/src-tauri). */
export interface LinkedEntry {
  readonly path: string;
  /** The name of the file, as the user sees it. */
  readonly name: string;
  readonly entry: EntryType;
  readonly names: readonly NameEntry[];
  /** The names can be read, and changed. */
  readonly readable: boolean;
  readonly nameKinds: readonly NameKind[];
  readonly familyFirst: boolean;
  readonly into: LinksInto;
}

/** What happens to the files (`ActionData` in app/src-tauri). */
export type EntryAction =
  | "stay"
  | { readonly rename: readonly [path: string, name: string] }
  | { readonly archive: readonly string[] }
  | { readonly delete: readonly string[] };

/** Linked words, and what they say from now on. */
export type WordPairs = ReadonlyArray<readonly [old: string, now: string]>;

/** Another text for a field in the group `at` of a field. */
export interface GroupChange {
  readonly field: string;
  readonly at: number;
  readonly name: string;
  readonly text: string;
}

/** What happens to one entry (`EntryChangeData` in app/src-tauri). */
export interface EntryChange {
  readonly path: string;
  /** All its names, if they change. */
  readonly names?: readonly NameRow[];
  readonly group?: GroupChange;
  readonly links: "keep" | "remove" | { readonly say: WordPairs };
}

const isSame = (a: string | null, b: string | null): boolean => (a ?? "").toLowerCase() === (b ?? "").toLowerCase();

export function contextOf({ name, entry, nameKinds, familyFirst }: LinkedEntry): NameContext {
  return { file: name, isCharacter: entry === "character", kinds: nameKinds, familyFirst };
}

const sum = (counts: readonly number[]): number => counts.reduce((a, b) => a + b, 0);

export const countWords = ({ words }: LinksInto): number => sum(words.map(([, count]) => count));

/**
 * The entry as Lexi writes it. Another program or the user may have repeated the name of the file
 * in the header, as the full or given name; it is that of the file then (ADR-0018), and follows it.
 */
export function withOwnName(entry: LinkedEntry): LinkedEntry {
  const { names, name } = entry;
  if (entry.entry !== "character" || names.some((n) => n.name === null && isCurrent(n))) return entry;
  const kind = [FULL, GIVEN].find((k) => names.some((n) => isCurrent(n) && n.name === name && isSame(n.kind, k)));
  if (kind === undefined) return entry;
  const at = names.findIndex((n) => isCurrent(n) && n.name === name && isSame(n.kind, kind));
  return { ...entry, names: names.map((n, i) => (i === at ? { ...n, name: null } : n)) };
}

export const hasLinks = (into: LinksInto): boolean => countWords(into) + into.relationships + into.assignments > 0;

const counted = (count: number, one: string, many = `${one}s`): string => `${count} ${count === 1 ? one : many}`;

/** Such as "41 linked words and 2 relationships, in 12 files". */
export function linksText(into: LinksInto): string {
  const kinds = [
    [countWords(into), "place in the text", "places in the text"],
    [into.relationships, "relationship", "relationships"],
    [into.assignments, "assignment", "assignments"],
  ] as const;
  const there = kinds.filter(([count]) => count > 0).map(([count, one, many]) => counted(count, one, many));
  const last = there.pop() ?? "nothing";
  return `${there.length > 0 ? `${there.join(", ")} and ` : ""}${last}, in ${counted(into.files, "file")}`;
}

/** The same as a sentence about where they lead. */
export function leadText(into: LinksInto, where: string): string {
  const isOne = countWords(into) + into.relationships + into.assignments === 1;
  return `${linksText(into)}, ${isOne ? "leads" : "lead"} ${where}.`;
}

// Names

/** One name of an entry, before and after. */
export interface NameLine {
  /** Its kind and when it holds, for the user. */
  readonly label: string;
  readonly before: string;
  readonly after: string;
  readonly usage: NameKind["usage"];
  /** Its place in the names after the change; null if it only follows from others. */
  readonly row: number | null;
  /** It is the name of the file. */
  readonly isFile: boolean;
  /** So many linked words show it. */
  readonly count: number;
}

/** What is to happen to the names of an entry. */
export interface Renaming {
  readonly rows: readonly NameRow[];
  /** What the file is called then. */
  readonly file: string;
  readonly lines: readonly NameLine[];
  /** So many linked words show none of the names, and stay. */
  readonly others: number;
}

/** What a character's name was taken apart to; a single word is the given name. */
function partsOfName(name: string, familyFirst: boolean): NameEntry[] {
  const parts = takeApart(name, titleKind, familyFirst);
  return parts.length > 0 ? parts : [{ name, kind: GIVEN }];
}

const isBare = (rows: readonly NameRow[]): boolean => !rows.some((r) => isCurrent(r) && [GIVEN, FAMILY, FULL].some((k) => isSame(r.kind, k)));

/**
 * The names of an entry once its file is called `name`: the parts of a name are corrected with
 * it, and the names that are built from them. A character can also be called by another of its
 * names from now on, or by one that has no parts, such as "The Stranger": that is the primary
 * name then, and the others stay. So they do for one word in place of a full name, unless the
 * user is asked (`isAsked`) and sees what it would change.
 */
export function rowsAfterFile(rows: readonly NameRow[], context: NameContext, name: string, isAsked = true): NameRow[] {
  const { file: old, isCharacter, familyFirst } = context;
  const now = { ...context, file: name };
  if (name === old) return [...rows];
  if (isCharacter && primaryChoices(rows, context).includes(name)) return withPrimary(rows, name, context);
  const kind = fileKind(rows);
  if (isCharacter && isSame(kind, PRIMARY)) return withPrimaryCorrected(rows, context, name);
  const isImplied = kind === null && nameOf(rows, GIVEN, context) === old;
  const isPart = isSame(kind, GIVEN) || isImplied;
  // The order that its own name has goes before that of most others.
  const begins = (kind: string): boolean => nameOf(rows, kind, context) !== "" && old.startsWith(`${nameOf(rows, kind, context)} `);
  const order = !begins(GIVEN) && (begins(FAMILY) || familyFirst);
  if (!isCharacter || !(isSame(kind, FULL) || (isPart && !isOneWord(name)))) return settled(rows, rows, context, now);
  if (isOneWord(name) ? !isAsked && isSame(kind, FULL) : takeApart(name, titleKind, order).length === 0) {
    return rows.length === 0 ? [] : withPrimary(rows, name, context);
  }
  let next: NameRow[] = rows.map((r) => (r.name === null && r.kind !== null && isCurrent(r) ? { ...r, name: old } : r));
  if (isImplied) next.push({ from: -1, name: old, kind: GIVEN });
  for (const part of partsOfName(name, order)) {
    const isKnown = next.some((r) => isCurrent(r) && isSame(r.kind, part.kind));
    if (isKnown || part.kind === GIVEN || part.kind === FAMILY) next = withName(next, part.kind ?? "", part.name ?? "", now);
  }
  if (!isOneWord(name)) next = withName(next, FULL, name, now);
  return next.some((r) => r.name === null && r.kind !== null && isCurrent(r)) ? next : afterRename(next, old, name);
}

type Line = Omit<NameLine, "count">;

const capital = (text: string): string => text.charAt(0).toUpperCase() + text.slice(1);

/** All names with what becomes of each. */
function linesOf(before: readonly NameRow[], after: readonly NameRow[], context: NameContext, file: string): Line[] {
  const now = { ...context, file };
  const lines: Line[] = [];
  const usageOf = (kind: string | null): NameKind["usage"] => context.kinds.find((k) => isSame(k.name, kind))?.usage ?? "alone";
  const add = (kind: string | null, times: Partial<NameEntry>, old: string, text: string, row: number | null, isFile = false): void => {
    const label = [capital(kind ?? "name"), timesText(times)].filter((t) => t !== "").join(", ");
    lines.push({ label, before: old, after: text, usage: usageOf(kind), row, isFile });
  };
  const used = new Set<number>();
  for (const row of before) {
    const fits = (a: NameRow, i: number): boolean => !used.has(i) && isSame(a.kind, row.kind) && isCurrent(a) === isCurrent(row);
    let at = after.findIndex((a, i) => a.from === row.from && fits(a, i));
    if (at < 0) at = after.findIndex((a, i) => a.from < 0 && fits(a, i));
    if (at >= 0) used.add(at);
    const old = row.name ?? context.file;
    const mate = after[at];
    const isFile = row.name === null && isCurrent(row) && mate?.name === null;
    // One that goes says nothing new.
    add(row.kind, row, old, mate ? (mate.name ?? file) : old, isFile || !mate ? null : at, isFile);
  }
  const isThere = (text: string): boolean => lines.some((l) => l.before === text);
  if (context.isCharacter && isBare(before) && !/\s/.test(context.file)) {
    if (!isThere(context.file)) add(GIVEN, ALWAYS, context.file, nameOf(after, GIVEN, now), null, file !== context.file);
  } else if (context.isCharacter && isBare(before)) {
    const [was, is] = [context.file, file].map((name) => partsOfName(name, context.familyFirst));
    if (!isThere(context.file)) add(FULL, ALWAYS, context.file, file, null, true);
    for (const { name, kind } of was ?? []) {
      const text = is?.find((p) => p.kind === kind)?.name;
      if (name !== null) add(kind, ALWAYS, name, text ?? name, null);
    }
  } else if (!isThere(context.file)) add(null, ALWAYS, context.file, file, null, true);
  // What a name could be built to is nowhere written down, but words can show it.
  const built = context.kinds.filter((k) => k.usage === "built" && k.name !== PRIMARY);
  for (const kind of [...built, ...(context.isCharacter ? SPOKEN_KINDS : [])]) {
    const [was, is] = [variants(kind, before, context), variants(kind, after, now)];
    if (was.length !== is.length) continue;
    was.forEach((text, i) => {
      if (!isThere(text)) add(kind.name, ALWAYS, text, is[i] ?? text, null);
    });
  }
  return lines;
}

/** What words say with the names after a change, and which of the names they show. */
function respell(words: string, lines: readonly Line[]): { text: string; shown: number[] } | null {
  /** The line for a name: one that changes goes first. */
  const lineOf = (text: string, fits: (line: Line) => boolean): number => {
    const all = lines.flatMap((l, i) => (l.before === text && fits(l) ? [i] : []));
    return all.find((i) => lines[i]?.after !== lines[i]?.before) ?? all[0] ?? -1;
  };
  const after = (at: number): string => lines[at]?.after || (lines[at]?.before ?? "");
  const byLength = (usage: NameKind["usage"]): string[] =>
    lines.filter((l) => l.usage === usage).map((l) => l.before).sort((a, b) => b.length - a.length);
  const said = (text: string): { text: string; shown: number[] } | null => {
    const at = lineOf(text, () => true);
    return at < 0 ? null : { text: after(at), shown: [at] };
  };
  const all = said(words);
  if (all) return all;
  // Mara's coat.
  const [, stem = words, owner = ""] = /^(.+?)(['’]s?)$/.exec(words) ?? [];
  let [front, rest, back] = ["", stem, ""];
  const shown: number[] = [];
  for (let found = true; found; ) {
    found = false;
    const title = byLength("inFront").find((t) => rest.startsWith(`${t} `));
    if (title !== undefined) {
      const at = lineOf(title, (l) => l.usage === "inFront");
      shown.push(at);
      front += `${after(at)} `;
      rest = rest.slice(title.length).trimStart();
      found = true;
      continue;
    }
    const parts = rest.split(" ");
    for (let count = Math.min(4, parts.length - 1); count > 0 && !found; count--) {
      const known = parts.slice(0, count).join(" ");
      if (titleKind(known) === null) continue;
      front += `${known} `;
      rest = parts.slice(count).join(" ");
      found = true;
    }
  }
  for (const text of byLength("behind")) {
    const [, start, gap] = rest.endsWith(text) ? (/^(.+?)(,? |)$/.exec(rest.slice(0, rest.length - text.length)) ?? []) : [];
    if (start === undefined || gap === undefined || (gap === "" && !text.startsWith("-"))) continue;
    const at = lineOf(text, (l) => l.usage === "behind");
    shown.push(at);
    back = `${gap}${after(at)}${back}`;
    rest = start;
  }
  const core = said(rest);
  return core && { text: `${front}${core.text}${back}${owner}`, shown: [...shown, ...core.shown] };
}

const spaced = (words: string): string => words.trim().replace(/\s+/g, " ");

/** The names before and after, with the linked words that show each. */
export function renaming({ names, into, ...entry }: LinkedEntry, rows: readonly NameRow[], file: string, before = rowsOf(names)): Renaming {
  const lines = linesOf(before, rows, contextOf({ names, into, ...entry }), file);
  const counts = lines.map(() => 0);
  let others = 0;
  for (const [words, count] of into.words) {
    const said = respell(spaced(words), lines);
    if (!said) {
      others += count;
      continue;
    }
    const changed = said.shown.filter((i) => lines[i]?.after !== lines[i]?.before);
    for (const i of changed.length > 0 ? changed : said.shown.slice(-1)) counts[i] = (counts[i] ?? 0) + count;
  }
  return { rows, file, lines: lines.map((line, i) => ({ ...line, count: counts[i] ?? 0 })), others };
}

export const isChanged = ({ before, after }: NameLine): boolean => before !== after;

/** Those that the user should see: the names that change, and all that words show. */
export const shownLines = (lines: readonly NameLine[]): NameLine[] =>
  lines.filter((l) => l.count > 0 || (isChanged(l) && (l.row !== null || l.isFile)));

/** What linked words are to say, also those that only an undo would bring back. */
export function wordPairs(lines: readonly NameLine[], into: LinksInto): WordPairs {
  const words = new Set(into.words.map(([text]) => spaced(text)));
  const titles = lines.filter((l) => l.usage === "inFront");
  for (const { before, usage } of lines) {
    words.add(before);
    if (usage !== "inFront" && usage !== "behind") for (const title of titles) words.add(`${title.before} ${before}`);
  }
  const pairs: Array<readonly [string, string]> = [];
  for (const old of words) {
    const now = respell(old, lines)?.text;
    if (now !== undefined && now !== old) pairs.push([old, now]);
  }
  return pairs;
}

/**
 * The names, the name of the file and the words, with what the user has corrected in `lines`.
 * A name left empty is the one that was suggested.
 */
export function corrected({ rows, file, lines: were }: Renaming, lines: readonly NameLine[], into: LinksInto): {
  rows: readonly NameRow[];
  file: string;
  say: WordPairs;
} {
  const all = lines.map((l, i) => ({ ...l, after: l.after.trim() || (were[i]?.after ?? l.before) }));
  const changed = all.filter((l, i) => l.after !== were[i]?.after);
  const texts = new Map(changed.flatMap((l) => (l.row === null ? [] : [[l.row, l.after] as const])));
  const named = changed.find((l) => l.isFile);
  return {
    rows: rows.map((r, i) => (texts.has(i) ? { ...r, name: texts.get(i) ?? r.name } : r)),
    file: named?.after ?? file,
    say: wordPairs(all, into),
  };
}

/**
 * After a change of names in the form: if the file is called by a name that changes, it is
 * renamed too.
 */
export function withFile(entry: LinkedEntry, before: readonly NameRow[], next: readonly NameRow[]): { rows: readonly NameRow[]; file: string } {
  const file = respell(entry.name, linesOf(before, next, contextOf(entry), entry.name).filter((l) => !l.isFile))?.text ?? entry.name;
  return file === entry.name ? { rows: next, file } : { rows: afterRename(next, entry.name, file), file };
}

/** The names of an entry whose file is called `name` from a moment on. What it had until then stays with it. */
export function keptNames(entry: LinkedEntry, name: string, until: string): NameRow[] {
  const context = contextOf(entry);
  const before = rowsOf(entry.names);
  const after = rowsAfterFile(before, context, name);
  const replaced = replacedBy(before, after, context, { ...context, file: name });
  const kind = fileKind(before);
  const isIn = replaced.old.some((r) => r.name === entry.name);
  // It is still one of its names if the character is only called by another one now.
  const isStill = after.some((r) => isCurrent(r) && r.name === entry.name && isSame(r.kind, kind));
  const old = isIn || isStill ? replaced.old : [...replaced.old, { name: entry.name, kind }];
  return withKept(after, { ...replaced, old }, until, { ...context, file: name });
}

// Ranks

export const RANKS = "Ranks and positions";
/** The fields of a rank that its members have too. */
export const RANK_FIELDS: readonly string[] = ["Name", "Abbreviation", "Addressed as"];

/** Another text for a field of a rank. */
export interface RankChange extends GroupChange {
  /** What the rank says now, by the names of its fields. */
  readonly rank: Readonly<Record<string, string>>;
}

/** A character that has the rank. */
export interface RankHolder {
  readonly entry: LinkedEntry;
  /** The names with the rank corrected, also where they are over. */
  readonly corrected: Renaming;
  /** Only had the rank once. */
  readonly isPast: boolean;
}

/** What becomes of titles when a rank changes: kind, old and new text. */
function titlesOf({ name, text, rank }: RankChange): Array<readonly [kind: string, old: string, now: string]> {
  const old = rank[name] ?? "";
  const now = text.trim();
  if (old === "" || now === "" || old === now) return [];
  if (name === "Abbreviation") return [[ABBREVIATION, old, now]];
  if (name === "Addressed as") return [[ADDRESSED, old, now]];
  // One that is addressed as it is called.
  return [[FORMAL_RANK, old, now], ...(rank["Addressed as"] ? [] : [[ADDRESSED, old, now] as const])];
}

function withRank(entry: LinkedEntry, change: RankChange, fits: (row: NameRow) => boolean): NameRow[] | null {
  const rows = rowsOf(entry.names);
  const formal = rows.filter((r) => isSame(r.kind, FORMAL_RANK));
  // Several ranks can be addressed in the same way.
  if (formal.length > 0 && !formal.some((r) => r.name === change.rank["Name"])) return null;
  const titles = titlesOf(change);
  let changes = false;
  const next = rows.map((row) => {
    const title = titles.find(([kind, old]) => isSame(row.kind, kind) && row.name === old);
    if (!title || !fits(row)) return row;
    changes = true;
    return { ...row, name: title[2] };
  });
  return changes ? settled(rows, next, contextOf(entry)) : null;
}

/** Those of the members that have the rank. */
export function holdersOf(members: readonly LinkedEntry[], change: RankChange): RankHolder[] {
  return members.flatMap((entry) => {
    const rows = withRank(entry, change, () => true);
    if (!rows) return [];
    return [{ entry, corrected: renaming(entry, rows, entry.name), isPast: withRank(entry, change, isCurrent) === null }];
  });
}

/** The names of a character that has the changed rank from a moment on, and the old one until then. */
export function keptRank(entry: LinkedEntry, change: RankChange, until: string): NameRow[] | null {
  const context = contextOf(entry);
  const rows = withRank(entry, change, isCurrent);
  return rows && withKept(rows, replacedBy(rowsOf(entry.names), rows, context), until, context);
}

// The question

export type NameChoice = "correct" | "keep" | "remove" | "new" | "leave";

/** What is asked when a name or a rank changes (RenameDialog.svelte). */
export interface NameQuestion {
  readonly title: string;
  readonly text: string;
  readonly choices: ReadonlyArray<{ readonly id: NameChoice; readonly label: string; readonly about: string }>;
  /** What the button says. */
  readonly button: string;
  /** For "correct": the names, and how many linked words show none of them. */
  readonly lines: readonly NameLine[];
  readonly others: number;
  /** For a rank: the characters that have it. */
  readonly holders: ReadonlyArray<{ readonly path: string; readonly name: string; readonly about: string; readonly isPast: boolean }>;
  /** How often the names stand in the texts without a link. */
  readonly mentions: () => Promise<number>;
  readonly moments: readonly string[];
  /** Adds a moment to the project. Returns why it could not, if so. */
  readonly onmoment: (name: string) => Promise<string | null>;
}

export interface NameAnswer {
  readonly choice: NameChoice;
  /** The same as in the question, with what the user has corrected. */
  readonly lines: readonly NameLine[];
  /** For "keep": until when the old name held. */
  readonly until: string | null;
  /** The characters that the user has left out. */
  readonly without: ReadonlySet<string>;
}

/** Null when cancelled. */
export type AskNames = (question: NameQuestion) => Promise<NameAnswer | null>;
