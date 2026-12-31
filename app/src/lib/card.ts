// What the card over a link says (M4_PLAN section 3.7): what the file is and the first of what
// it says about itself, for a character as of the moment of the scene.

import { GROUP_NAMES, isShowable, type LinkTarget, type ProjectFile } from "./details";
import type { FieldData, PastData, TextLink } from "./engine";
import { sectionsOf, type FormKey } from "./forms";
import { fieldsAt, holdsAt } from "./moments";
import { FULL, nameOf, type NameEntry } from "./names";

/** What a file says about itself (`CardData` in app/src-tauri). */
export interface CardData {
  readonly file: ProjectFile;
  /** Null for a file that is no entry. */
  readonly form: FormKey | null;
  readonly summary: string | null;
  readonly names: readonly NameEntry[];
  /** Without what is in groups. */
  readonly fields: readonly FieldData[];
  readonly history: readonly PastData[];
}

/** Where a link leads (`LinkLook` in app/src-tauri). */
export interface LinkLook {
  readonly target: LinkTarget;
  /** The files that fit, if there are several. */
  readonly fits: readonly ProjectFile[];
  /** Of the file, if it leads to one. */
  readonly card: CardData | null;
}

/** The card as it shows. */
export interface Card {
  readonly title: string;
  /** The full name, if that is another one. */
  readonly name: string;
  /** What it is. */
  readonly type: string;
  /** What to know about the link. */
  readonly notes: readonly string[];
  readonly summary: string;
  readonly fields: ReadonlyArray<readonly [name: string, value: string]>;
}

const FORM_NAMES: Readonly<Record<FormKey, string>> = {
  major: "Major character",
  minor: "Minor character",
  place: "Place",
  period: "Period",
  organization: "Organization",
  system: "System",
  theme: "Theme",
};

/** How many of the form's sections count as the first ones, and how many fields show. */
const SECTIONS = 2;
const FIELDS = 6;

const EMPTY: Card = { title: "", name: "", type: "", notes: [], summary: "", fields: [] };

const valuesAt = ({ fields, history }: CardData, at: string | null, moments: readonly string[]): Map<string, string> => {
  const then = at === null ? fields : fieldsAt(fields, history, at, moments);
  return new Map(then.flatMap(({ name, value }) => (value?.trim() ? [[name, value.trim()] as const] : [])));
};

/** The card of a file as of a moment, or as it is now if that is null. */
export function cardOf(data: CardData, at: string | null, moments: readonly string[]): Card {
  const { file, form, names, summary } = data;
  const values = valuesAt(data, at, moments);
  const first = form === null ? [] : sectionsOf(form).slice(0, SECTIONS);
  const fields = first.flatMap((s) => s.fields.flatMap(({ name }) => (values.has(name) ? [[name, values.get(name) ?? ""] as const] : [])));
  // The kinds of names mean the current one, so what does not hold then goes, and what does is current.
  const then = names.filter((n) => holdsAt(n, at, moments)).map((n) => ({ ...n, until: null }));
  const full = nameOf(then, FULL, { file: file.name, isCharacter: file.entry === "character", kinds: [], familyFirst: false });
  const notes = [
    ...(file.group === "archive" ? ["This file is in the Archive."] : []),
    ...(isShowable(file) ? [] : ["Lexi cannot show this file yet."]),
    ...(at !== null && form !== null ? [`As of ${at}`] : []),
  ];
  return {
    title: file.name,
    name: full === file.name ? "" : full,
    type: form === null ? GROUP_NAMES[file.group] : FORM_NAMES[form],
    notes,
    summary: summary?.trim() ?? "",
    fields: fields.slice(0, FIELDS),
  };
}

/** The card of a link. `look` is null if its file is in no project. */
export function cardFor({ link, web }: TextLink, look: LinkLook | null, at: string | null, moments: readonly string[]): Card {
  if (web) return { ...EMPTY, title: web.title || web.address, name: web.title && web.address, type: "Web address", notes: ["Lexi does not open web addresses."] };
  const title = link ?? "";
  if (!look) return { ...EMPTY, title, notes: ["This text is in no project, so the link leads nowhere."] };
  switch (look.target.leads) {
    case "to":
      return look.card ? cardOf(look.card, at, moments) : { ...EMPTY, title };
    case "here":
      return { ...EMPTY, title, notes: ["A place in this text."] };
    case "unclear":
      return { ...EMPTY, title, notes: ["Several files fit. Follow the link to choose one.", ...look.fits.map((f) => f.path)] };
    case "nowhere":
      return { ...EMPTY, title, notes: ["There is no such file. Follow the link to make it."] };
  }
}

/** The card of a word that names these entries; null if there are none any more. */
export function cardForWord(word: string, entries: readonly CardData[], at: string | null, moments: readonly string[]): Card | null {
  const [first, second] = entries;
  if (!first) return null;
  if (!second) return cardOf(first, at, moments);
  const lines = entries.map(({ file, form }) => (form === null ? file.name : `${file.name}: ${FORM_NAMES[form].toLowerCase()}`));
  return { ...EMPTY, title: word, notes: ["Several entries fit. Follow it to choose one.", ...lines] };
}

/** A character in one line, for the list of those in a scene: as of its moment, or now. */
export function lineOf(data: CardData, at: string | null, moments: readonly string[]): string {
  const values = valuesAt(data, at, moments);
  const short = ["Age", "Occupation"].flatMap((name) => values.get(name) ?? []);
  return (short.length > 0 ? short.join(", ") : (values.get("Role") ?? "")).replace(/\s*\n\s*/g, " ");
}
