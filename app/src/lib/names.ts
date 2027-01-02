// The names of an entry (docs/profiles/character.md, section 3): what is built from what, how
// built names follow their parts, and taking a name apart. The first name is that of the file.

/** A kind of name that an entry can have (`NameKindData` in app/src-tauri). */
export interface NameKind {
  readonly name: string;
  /** Under what it stands in the menu; null for one of the project's own. */
  readonly heading: string | null;
  readonly usage: "alone" | "within" | "inFront" | "behind" | "built";
  /** What one that is built can be built from, such as "{given name} {family name}". */
  readonly patterns: readonly string[];
  /** Whether names of this kind are underlined in texts, unless one says otherwise. */
  readonly found: boolean;
  /** Files can have it, but it is offered no more. */
  readonly former?: boolean;
}

/** A kind that the user makes for the project. */
export interface NewNameKind {
  readonly name: string;
  readonly usage: "in front" | "behind" | null;
  /** What it is built from; it has no usage then. */
  readonly pattern: string | null;
}

/** A name in the header. One without a text is that of the file. */
export interface NameEntry {
  readonly name: string | null;
  readonly kind: string | null;
  /** When it holds, by moments of the project (moments.ts). */
  readonly after?: string | null;
  readonly until?: string | null;
  /** Whether it is underlined in texts, if that is said. */
  readonly underline?: "yes" | "no" | null;
}

/** One as it is to be: `from` is its number in the header now, or -1 if it is new. */
export interface NameRow extends NameEntry {
  readonly from: number;
}

export const GIVEN = "given name";
export const FAMILY = "family name";
export const FULL = "full name";
/** What the file is called, if that is not the full name (owner's decision, 2027-01-01). */
export const PRIMARY = "primary name";
/** What the form of a character always shows. */
export const MAIN_NAMES: readonly string[] = [GIVEN, FAMILY, FULL];

const isSame = (a: string | null, b: string): boolean => a?.toLowerCase() === b.toLowerCase();

/** What the names of an entry depend on. */
export interface NameContext {
  /** The name of the file. */
  readonly file: string;
  readonly isCharacter: boolean;
  readonly kinds: readonly NameKind[];
  /** Most characters of the project have their family name in front. */
  readonly familyFirst: boolean;
}

export function rowsOf(names: readonly NameEntry[]): NameRow[] {
  return names.map((name, from) => ({ ...name, from }));
}

/** Whether it holds now. One that does not stays as it is, and nothing is built from it. */
export const isCurrent = ({ until }: NameEntry): boolean => !until;

/** The first name of each kind, by the kind in lower case. */
function partsOf(rows: readonly NameEntry[], { file, isCharacter }: NameContext): Map<string, string> {
  const parts = new Map<string, string>();
  for (const { name, kind } of rows.filter(isCurrent)) {
    const key = kind?.toLowerCase();
    if (key && !parts.has(key)) parts.set(key, name ?? file);
  }
  // A character called by one word has that as the given name, until it is said to be another.
  if (isCharacter && !parts.has(GIVEN) && !fileKind(rows) && !/\s/.test(file)) parts.set(GIVEN, file);
  parts.set("name", file);
  return parts;
}

/** Where the name of the file stands, if it does; the file can also have been called something else once. */
const fileRow = (rows: readonly NameEntry[]): number => rows.findIndex((r) => r.name === null && isCurrent(r));

/** Of what kind the name of the file is. */
export const fileKind = (rows: readonly NameEntry[]): string | null => rows[fileRow(rows)]?.kind ?? null;

/** The text of the first name of a kind; empty if there is none. */
export function nameOf(rows: readonly NameEntry[], kind: string, context: NameContext): string {
  return partsOf(rows, context).get(kind.toLowerCase()) ?? "";
}

/** Whether names of a kind are underlined in texts, if they do not say so themselves. */
type IsFound = (kind: string | null) => boolean;

/** Whether a row is about this text; one of them can be the name of the file. */
const says = (row: NameEntry, text: string, file: string): boolean => (row.name ?? file) === text;

/** The name of the file has no row, and no other one stands for it (`Index::words` in lexi-project). */
const isUnsaid = (rows: readonly NameEntry[], text: string, file: string): boolean =>
  text === file && !rows.some((r) => r.name === null || (r.name === file && isCurrent(r)));

/** Whether a name is underlined in texts. It can stand in several rows, also in one that is over. */
export function isUnderlined(rows: readonly NameEntry[], text: string, file: string, isFound: IsFound): boolean {
  const does = ({ kind, underline }: NameEntry): boolean => (underline ? underline === "yes" : isFound(kind));
  return rows.some((r) => says(r, text, file) && does(r)) || (isUnsaid(rows, text, file) && isFound(null));
}

/** The names with that switched. What goes without saying is not written down. */
export function withUnderline(rows: readonly NameRow[], text: string, file: string, isFound: IsFound, on: boolean): NameRow[] {
  const all = isUnsaid(rows, text, file) ? [{ from: -1, name: null, kind: null }, ...rows] : rows;
  const same = all.filter((r) => says(r, text, file));
  const needsSaying = !same.some((r) => isFound(r.kind));
  const saying = (r: NameRow): NameRow["underline"] => {
    if (on) return needsSaying ? "yes" : null;
    return isFound(r.kind) ? "no" : null;
  };
  return all
    .map((r) => (same.includes(r) ? { ...r, underline: saying(r) } : r))
    .filter((r) => r.from >= 0 || r.name !== null || r.kind !== null || r.underline);
}

/** Fills a pattern in. Parts that are missing are left out with their space. */
export function build(pattern: string, part: (kind: string) => string | undefined): string {
  let text = "";
  for (const piece of pattern.split(/(\{[^{}]*\})/)) {
    const [, wanted] = /^\{([^{}]*)\}$/.exec(piece) ?? [];
    if (wanted === undefined) {
      text += piece;
      continue;
    }
    const [kind = "", form] = wanted.split(":").map((w) => w.trim());
    const found = part(kind.toLowerCase()) ?? "";
    const value = form === "initial" ? (Array.from(found)[0] ?? "").toUpperCase() : found;
    // Mara-san; Mara Voss, PhD.
    if (value.startsWith("-")) text = text.trimEnd();
    else if (isSame("professional qualifications", kind) && value && text.trim()) text = `${text.trimEnd()}, `;
    text += value;
  }
  return text
    .replace(/“”|""/g, "")
    .replace(/\s+/g, " ")
    .trim();
}

/** The kinds that a pattern is built from, in lower case. */
const partsIn = (pattern: string): string[] =>
  Array.from(pattern.matchAll(/\{([^{}:]*)/g), ([, name = ""]) => name.trim().toLowerCase());

/** What a text calls a character without anybody having to fill it in. */
const SPOKEN = "name in texts";
export const SPOKEN_KINDS: readonly NameKind[] = [
  `{${GIVEN}} {${FAMILY}}`,
  `{nickname} {${FAMILY}}`,
  `{${GIVEN}} “{nickname}” {${FAMILY}}`,
  `{${GIVEN}} "{nickname}" {${FAMILY}}`,
  `{${GIVEN}} {middle name} {${FAMILY}}`,
  `{${GIVEN}} {middle name:initial}. {${FAMILY}}`,
].map((pattern) => ({ name: SPOKEN, heading: null, usage: "built", patterns: [pattern], found: true }));

interface Built {
  readonly pattern: string;
  readonly text: string;
}

/**
 * What a kind of name can be built to, each once. Not what only repeats one of the parts, or
 * lacks all of them. The primary name needs all parts of a pattern, and can be a single one.
 */
function builtNames(kind: NameKind | undefined, rows: readonly NameEntry[], context: NameContext): Built[] {
  const parts = partsOf(rows, context);
  const found: Built[] = [];
  const isPrimary = kind?.name === PRIMARY;
  const isWhole = isPrimary || kind?.name === SPOKEN;
  for (const pattern of kind?.patterns ?? []) {
    const wanted = partsIn(pattern);
    const has = (name: string): boolean => parts.has(name);
    if (!(isWhole ? wanted.every(has) : wanted.some(has))) continue;
    const text = build(pattern, (name) => parts.get(name));
    const isPart = !isPrimary && wanted.some((name) => parts.get(name) === text);
    if (text !== "" && !isPart && !found.some((f) => f.text === text)) found.push({ pattern, text });
  }
  return found;
}

/** The texts of these. */
export function variants(kind: NameKind | undefined, rows: readonly NameEntry[], context: NameContext): string[] {
  return builtNames(kind, rows, context).map(({ text }) => text);
}

const kindOf = (kinds: readonly NameKind[], name: string | null): NameKind | undefined =>
  kinds.find((k) => isSame(name, k.name));

/** What Lexi would build for a kind first: names go in the order that the project mostly has. */
export function firstVariant(kind: NameKind | undefined, rows: readonly NameEntry[], context: NameContext): string | null {
  const all = variants(kind, rows, context);
  return (isSame(FULL, kind?.name ?? "") && context.familyFirst ? all[1] : undefined) ?? all[0] ?? null;
}

/** The names after a change of some: built ones follow their parts. `now` counts for those after it. */
export function settled(before: readonly NameRow[], after: readonly NameRow[], context: NameContext, now = context): NameRow[] {
  const { kinds, isCharacter } = context;
  const { file } = now;
  let rows: NameRow[] = [];
  for (const row of after) {
    if (!isCurrent(row)) {
      rows.push(row);
      continue;
    }
    const kind = kindOf(kinds, row.kind);
    const text = row.name ?? file;
    const was = builtNames(kind, before, context).find((b) => b.text === (row.name ?? context.file))?.pattern;
    // It was typed, now or before, and stays so.
    const isKept = before.some((b) => b.from === row.from && b.name === row.name && b.kind === row.kind);
    if (was === undefined || !isKept) {
      rows.push(row);
      continue;
    }
    const all = builtNames(kind, after, now);
    // A primary name that lacks a part is none any more, and the full name counts again.
    const built = (all.find((b) => b.pattern === was) ?? (kind?.name === PRIMARY ? undefined : all[0]))?.text;
    if (built === text) rows.push(row);
    else if (row.name !== null) rows.push(...(built === undefined ? [] : [{ ...row, name: built }]));
    // The file keeps its name until the user renames it.
    else rows.push({ ...row, kind: null }, ...(built === undefined ? [] : [{ from: -1, name: built, kind: row.kind, underline: row.underline }]));
  }
  if (isCharacter) {
    const has = (kind: string): boolean => rows.some((r) => isCurrent(r) && isSame(r.kind, kind));
    const isImplied = !has(GIVEN) && nameOf(rows, GIVEN, now) !== "";
    if (isImplied && has(FAMILY)) rows = withFileKind(rows, GIVEN);
    if (!has(FULL) && has(GIVEN) && has(FAMILY)) {
      const full = firstVariant(kindOf(kinds, FULL), rows, now);
      if (full !== null) rows.push({ from: -1, name: full, kind: FULL });
    }
    // The file has that name already. The full name goes before the primary one.
    for (const kind of [PRIMARY, FULL]) {
      const same = rows.find((r) => r.name === file && isCurrent(r) && isSame(r.kind, kind));
      if (!same) continue;
      rows = withFileKind(rows.filter((r) => r !== same), kind);
      rows = rows.map((r) => (r.name === null && isCurrent(r) ? { ...r, underline: same.underline ?? r.underline } : r));
    }
  }
  return rows.filter((r) => r.name !== null || r.kind !== null || r.underline || r.from >= 0);
}

/** Says of what kind the name of the file is. */
export function withFileKind(rows: readonly NameRow[], kind: string | null): NameRow[] {
  const at = fileRow(rows);
  const row = { from: -1, ...rows[at], name: null, kind };
  return at < 0 ? [row, ...rows] : rows.map((r, i) => (i === at ? row : r));
}

/** Sets the first name of a kind, or takes it away if the text is empty. */
export function withName(rows: readonly NameRow[], kind: string, typed: string, context: NameContext): NameRow[] {
  const text = typed.trim();
  if (text === nameOf(rows, kind, context)) return [...rows];
  const at = rows.findIndex((r) => isCurrent(r) && isSame(r.kind, kind));
  let next: NameRow[] = [...rows];
  const row = next[at];
  if (row && row.name !== null) {
    if (text === "") next.splice(at, 1);
    else next[at] = { ...row, name: text };
  } else {
    // The file is called by it now, or by one word that counted as the given name.
    if (row) next = withFileKind(next, null);
    if (text !== "") next.push({ from: -1, name: text, kind });
  }
  return settled(rows, next, context);
}

/** Changes, adds (`at` is the number of names) or takes away one of the names. */
export function withRow(rows: readonly NameRow[], at: number, row: NameEntry | null, context: NameContext): NameRow[] {
  const next = [...rows];
  if (row === null) next.splice(at, 1);
  else next[at] = { from: -1, ...rows[at], ...row };
  return settled(rows, next, context);
}

/** Adds what a name was taken apart to. */
export function withParts(rows: readonly NameRow[], parts: readonly NameEntry[], context: NameContext): NameRow[] {
  return settled(rows, [...rows, ...parts.map((p) => ({ ...p, from: -1 }))], context);
}

/** With the given and the family name in each other's place. The full name stays as it is. */
export function withSwapped(rows: readonly NameRow[], context: NameContext): NameRow[] {
  const [given, family] = [nameOf(rows, GIVEN, context), nameOf(rows, FAMILY, context)];
  if (given === "" || family === "") return [...rows];
  const first = (kind: string): NameRow | undefined => rows.find((r) => isCurrent(r) && isSame(r.kind, kind));
  const [a, b] = [first(GIVEN), first(FAMILY)];
  // One of them can be the name of the file, which then only is of the other kind.
  const isFile = !a || !b || a.name === null || b.name === null;
  const other = (r: NameRow): NameRow => (r === a ? { ...r, kind: FAMILY } : r === b ? { ...r, kind: GIVEN } : r);
  const next = isFile
    ? (a ? [...rows] : withFileKind(rows, FAMILY)).map(other)
    : rows.map((r) => (r === a ? { ...r, name: family } : r === b ? { ...r, name: given } : r));
  // As if they were typed, the full and the primary name do not follow.
  return settled(rows.filter((r) => !isSame(r.kind, FULL) && !isSame(r.kind, PRIMARY)), next, context);
}

const FULL_KIND: NameKind = {
  name: FULL,
  heading: null,
  usage: "built",
  patterns: [`{${GIVEN}} {${FAMILY}}`, `{${FAMILY}} {${GIVEN}}`],
  found: true,
};

/**
 * The names that a new character gets from that of its file, the given name first (owner's
 * decision, 2026-12-31). Empty if it has only one word, which counts as the given name, or
 * if it cannot be taken apart.
 */
export function namesForNew(file: string, titleKind: (title: string) => string | null): NameRow[] {
  const parts = takeApart(file, titleKind);
  const isPlain = parts.every((p) => [GIVEN, FAMILY, "middle name"].includes(p.kind ?? ""));
  // With a title or a nickname in it, it is not the full name.
  const rows = isPlain && parts.length > 0 ? withFileKind([], FULL) : [];
  return parts.length === 0 ? [] : withParts(rows, parts, { file, isCharacter: true, kinds: [FULL_KIND], familyFirst: false });
}

/**
 * What the file of a character is to be called: by the primary name if it has one, otherwise by
 * the full name, or the given name if there is no other. Null if it is called so already, or
 * nothing says how.
 */
export function fileNameFor(rows: readonly NameEntry[], { file, isCharacter }: NameContext): string | null {
  if (!isCharacter) return null;
  const named = (kind: string): string | null | undefined => rows.find((r) => isCurrent(r) && isSame(r.kind, kind))?.name;
  // Null: it is the name of the file.
  const wanted = [PRIMARY, FULL, GIVEN].map(named).find((name) => name !== undefined);
  return wanted === undefined || wanted === null || wanted === file ? null : wanted;
}

/** With the name that the file was called by in its own row, if that was a name of some kind. */
const withOldName = (rows: readonly NameRow[], old: string): NameRow[] =>
  rows.flatMap((row) => {
    if (row.name !== null) return [row];
    const isNone = isCurrent(row) && (row.kind === null || isSame(row.kind, PRIMARY));
    return isNone ? [] : [{ ...row, name: old }];
  });

/** What a character can be called by: what its primary name is chosen from. */
export function primaryChoices(rows: readonly NameEntry[], context: NameContext): string[] {
  const { file, kinds } = context;
  const [full, family] = [nameOf(rows, FULL, context), nameOf(rows, FAMILY, context)];
  const familyFirst = full === "" ? context.familyFirst : family !== "" && full.startsWith(`${family} `);
  const isInOrder = ({ pattern }: Built): boolean => {
    const at = partsIn(pattern).indexOf(FAMILY);
    return at < 0 || partsIn(pattern).length === 1 || (at === 0) === familyFirst;
  };
  const built = builtNames(kindOf(kinds, PRIMARY), rows, context).filter(isInOrder);
  const others = rows.filter((r) => {
    const kind = kindOf(kinds, r.kind);
    return isCurrent(r) && !isSame(r.kind, PRIMARY) && (!kind || (kind.found && (kind.usage === "alone" || kind.usage === "built")));
  });
  const all = [full, ...built.map((b) => b.text), ...others.map((r) => r.name ?? file), file];
  return Array.from(new Set(all)).filter((name) => name !== "");
}

/**
 * With what only the name of the file said: that of a character with no other main name, or the
 * given name. It would be gone once the file is called something else.
 */
function withUnsaid(rows: readonly NameRow[], context: NameContext): NameRow[] {
  const { file } = context;
  const has = (is: (row: NameRow) => boolean): boolean => rows.some((r) => isCurrent(r) && is(r));
  if (has((r) => r.name === file || (r.name === null && r.kind !== null))) return [...rows];
  const isGiven = nameOf(rows, GIVEN, context) === file;
  if (!isGiven && has((r) => MAIN_NAMES.some((k) => isSame(r.kind, k)))) return [...rows];
  return [...rows, { from: -1, name: file, kind: isGiven ? GIVEN : null }];
}

/** The names once the file is called `name` because the user has chosen that as the primary one. */
export function withPrimary(rows: readonly NameRow[], name: string, context: NameContext): NameRow[] {
  const { file } = context;
  const all = name === file ? rows : withUnsaid(rows, context);
  const others = all.filter((r) => !(r.name !== null && isCurrent(r) && isSame(r.kind, PRIMARY)));
  // It is the full name unless something else is said.
  if (nameOf(rows, FULL, context) === name) return name === file ? withFileKind(others, FULL) : afterRename(others, file, name);
  const underline = rows.find((r) => isCurrent(r) && (r.name ?? file) === name)?.underline;
  return [{ from: -1, name: null, kind: PRIMARY, underline }, ...withOldName(others, file)];
}

export const isOneWord = (text: string): boolean => !/\s/.test(text);
const firstWord = (text: string): string => text.split(/\s/)[0]?.toLowerCase() ?? "";

/** Whether a part of a name can have been corrected from `was` to `now`, and is not something else now. */
function isCorrection(kind: string, was: string, now: string): boolean {
  if (!isOneWord(was)) return true;
  return isOneWord(now) ? !COMMON.has(firstWord(now)) : kind === FAMILY && SMALL.has(firstWord(now));
}

/**
 * The names once a file with a primary name is called `now` in the Explorer: that stays the
 * primary one, and the part of it that is another one now is corrected. The parts stay as they
 * are if it does not show which of them that is.
 */
export function withPrimaryCorrected(rows: readonly NameRow[], context: NameContext, now: string): NameRow[] {
  const then = { ...context, file: now };
  const pattern = builtNames(kindOf(context.kinds, PRIMARY), rows, context).find((b) => b.text === context.file)?.pattern ?? "";
  const [first, last] = partsIn(pattern);
  if (first === undefined) return [...rows];
  const corrected = (kind: string, part: string): NameRow[] =>
    isCorrection(kind, nameOf(rows, kind, context), part) ? withName(rows, kind, part, then) : [...rows];
  if (last === undefined) return corrected(first, now);
  const [a, b] = [`${nameOf(rows, first, context)} `, ` ${nameOf(rows, last, context)}`];
  if (now.endsWith(b)) return corrected(first, now.slice(0, -b.length));
  return now.startsWith(a) ? corrected(last, now.slice(a.length)) : [...rows];
}

/** The names once the file is no longer called `old`, but by the primary, full or given name. */
export function afterRename(rows: readonly NameRow[], old: string, now: string): NameRow[] {
  const own = rows.find((r) => r.name === now && isCurrent(r) && [PRIMARY, FULL, GIVEN].some((k) => isSame(r.kind, k)));
  const others = withOldName(rows.filter((r) => r !== own), old);
  return own ? [{ ...own, name: null }, ...others] : others;
}

/** What a change has done to names of the same kinds: those that are gone, and what came for them. */
export interface Replaced {
  readonly old: readonly NameEntry[];
  readonly by: readonly NameEntry[];
}

export const NOTHING_REPLACED: Replaced = { old: [], by: [] };

/** All with their text, also those that are the name of the file. */
export function replacedBy(before: readonly NameRow[], after: readonly NameRow[], { file }: NameContext, now = { file }): Replaced {
  const named = (rows: readonly NameRow[], file: string) =>
    rows.filter((r) => isCurrent(r) && r.kind !== null).map((r) => ({ ...r, name: r.name ?? file }));
  const [was, is] = [named(before, file), named(after, now.file)];
  const has = (rows: readonly NameEntry[], { name, kind }: NameEntry): boolean => rows.some((r) => r.name === name && isSame(r.kind, kind ?? ""));
  const gone = was.filter((r) => !has(is, r));
  const come = is.filter((r) => !has(was, r));
  const ofKindIn = (rows: readonly NameEntry[]) => (r: NameEntry): boolean => rows.some((o) => isSame(o.kind, r.kind ?? ""));
  return { old: gone.filter(ofKindIn(come)), by: come.filter(ofKindIn(gone)) };
}

/** The names with others that held until a moment. What has taken their place holds after it. */
export function withKept(rows: readonly NameRow[], { old, by }: Replaced, until: string, { file }: NameContext): NameRow[] {
  const isNew = (row: NameRow): boolean =>
    isCurrent(row) && by.some((b) => isSame(row.kind, b.kind ?? "") && (row.name ?? file) === b.name);
  const next = rows.map((row) => (isNew(row) ? { ...row, after: until } : row));
  return [...next, ...old.map(({ name, kind, after, underline }) => ({ name, kind, after, until, underline, from: -1 }))];
}

/** Words that belong to the family name after them. */
const SMALL = new Set("van von der den de del della di da do dos du la le al el bin ibn ben bint ten ter zu zum zur af av of".split(" "));
/** What begins a name that is no given name, as in "The Stranger" or "Old Tom": it stands in every text. */
const COMMON = new Set("the a an my our his her their your old young little big".split(" "));
const GENERATION = /^(sr\.?|jr\.?|ii|iii|iv|v)$/i;

/**
 * The parts of a name such as "Captain Mara Anne Voss": what each could be. `titleKind` says
 * of what kind a title is, if it is one. Empty if there is nothing to take apart.
 */
export function takeApart(name: string, titleKind: (title: string) => string | null, familyFirst = false): NameEntry[] {
  const parts: NameEntry[] = [];
  const [main = "", ...after] = name.split(",").map((part) => part.trim());
  let words = main.split(/\s+/).filter((word) => word !== "");
  if (words.length < 2 || COMMON.has(words[0]?.toLowerCase() ?? "")) return [];
  const suffixes: NameEntry[] = [];
  for (const part of after.filter((p) => p !== "")) {
    suffixes.push({ name: part, kind: GENERATION.test(part) ? "generational suffix" : "professional qualifications" });
  }
  // Titles in front, the longest first: Vice President.
  for (let found = true; found && words.length > 1; ) {
    found = false;
    for (let count = Math.min(3, words.length - 1); count > 0 && !found; count--) {
      const title = words.slice(0, count).join(" ");
      const kind = titleKind(title);
      if (kind === null) continue;
      parts.push({ name: title, kind });
      words = words.slice(count);
      found = true;
    }
  }
  if (words.length > 1 && GENERATION.test(words.at(-1) ?? "")) {
    suffixes.unshift({ name: words.pop() ?? "", kind: "generational suffix" });
  }
  const [, stem, honorific] = /^(.+)(-(?:san|sama|kun|chan|sensei|senpai|dono))$/i.exec(words.at(-1) ?? "") ?? [];
  if (stem !== undefined && honorific !== undefined) {
    words[words.length - 1] = stem;
    suffixes.push({ name: honorific, kind: "honorific suffix" });
  }
  const quoted = words.findIndex((word) => /^["“”'‘].+["“”'’]$/.test(word));
  const nickname = quoted > 0 ? words.splice(quoted, 1)[0]?.slice(1, -1) : undefined;

  if (words.length === 1) {
    // Captain Voss, but Dr. Mara and her nickname tell nothing more.
    parts.push({ name: words[0] ?? "", kind: parts.length > 0 ? FAMILY : GIVEN });
  } else if (familyFirst) {
    parts.push({ name: words.slice(1).join(" "), kind: GIVEN }, { name: words[0] ?? "", kind: FAMILY });
  } else {
    const small = words.findIndex((word, i) => i > 0 && i < words.length - 1 && SMALL.has(word.toLowerCase()));
    const family = small > 0 ? small : words.length - 1;
    parts.push({ name: words[0] ?? "", kind: GIVEN });
    if (family > 1) parts.push({ name: words.slice(1, family).join(" "), kind: "middle name" });
    parts.push({ name: words.slice(family).join(" "), kind: FAMILY });
  }
  if (nickname !== undefined) parts.push({ name: nickname, kind: "nickname" });
  return [...parts, ...suffixes];
}

/** The kinds as they stand in a menu, under their headings; those of the project last, and former ones not at all. */
export function kindGroups(kinds: readonly NameKind[]): Array<{ heading: string; kinds: NameKind[] }> {
  const groups: Array<{ heading: string; kinds: NameKind[] }> = [];
  for (const kind of kinds.filter((k) => !k.former)) {
    const heading = kind.heading ?? "Own";
    const group = groups.find((g) => g.heading === heading);
    if (group) group.kinds.push(kind);
    else groups.push({ heading, kinds: [kind] });
  }
  return groups;
}

/** A pattern with the names of its parts as they are now, to show what comes out. */
export function example(pattern: string, rows: readonly NameEntry[], context: NameContext): string {
  const parts = partsOf(rows, context);
  return build(pattern, (kind) => parts.get(kind) ?? `[${kind}]`);
}
