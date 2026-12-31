// The moments of a project (ADR-0019, docs/profiles/character.md 2.4): what held when, and what
// the view of them shows. Nothing else works that out.

import type { ProjectFile } from "./details";
import type { FieldData, PastData } from "./engine";
import type { ProjectItem } from "./project";

/** The moment before all others, which the project does not list. */
export const EARLIER = "Earlier";

/** When a name or a relationship holds. */
export interface Times {
  /** It holds after this moment; null from the start. */
  readonly after: string | null;
  /** It held until this moment, that one included; null if it still does. */
  readonly until: string | null;
}

export const ALWAYS: Times = { after: null, until: null };

export function sameMoment(a: string, b: string): boolean {
  return a.trim().toLowerCase() === b.trim().toLowerCase();
}

export function sameTimes(a: Partial<Times>, b: Partial<Times>): boolean {
  return (a.after ?? null) === (b.after ?? null) && (a.until ?? null) === (b.until ?? null);
}

/** The place of a moment in the order of the story, or null if the project does not have it. */
export function placeOf(moment: string, moments: readonly string[]): number | null {
  if (sameMoment(moment, EARLIER)) return -1;
  const at = moments.findIndex((m) => sameMoment(m, moment));
  return at < 0 ? null : at;
}

/** Whether something holds at a moment, or now if that is null. */
export function holdsAt({ after = null, until = null }: Partial<Times>, at: string | null, moments: readonly string[]): boolean {
  if (at === null) return until === null;
  const place = placeOf(at, moments);
  if (place === null) return holdsAt({ after, until }, null, moments);
  // One that is not in the list does not count.
  const start = after === null ? null : placeOf(after, moments);
  const end = until === null ? null : placeOf(until, moments);
  return (start === null || place > start) && (end === null || place <= end);
}

/** Such as "after Book 1, until Book 3"; empty for always. */
export function timesText({ after, until }: Partial<Times>): string {
  return [after ? `after ${after}` : "", until ? `until ${until}` : ""].filter((text) => text !== "").join(", ");
}

/** What the history has for a moment and the ones after it, the nearest first. */
function pastsFrom(history: readonly PastData[], at: string, moments: readonly string[]): PastData[] {
  const from = placeOf(at, moments);
  if (from === null) return [];
  const placed = history.map((past) => ({ past, place: placeOf(past.until, moments) ?? -2 }));
  const later = placed.filter(({ place }) => place >= from);
  return later.sort((a, b) => a.place - b.place).map(({ past }) => past);
}

/**
 * The fields as they were at a moment: each from the history until then or until the next
 * moment that has it, and otherwise as it is now.
 */
export function fieldsAt(
  fields: readonly FieldData[],
  history: readonly PastData[],
  at: string,
  moments: readonly string[],
): FieldData[] {
  const found = new Map<string, FieldData>();
  for (const { fields } of pastsFrom(history, at, moments)) {
    for (const field of fields) if (!found.has(field.name)) found.set(field.name, field);
  }
  const all = fields.map((f) => found.get(f.name) ?? f);
  const gone = Array.from(found.values()).filter((f) => !fields.some((now) => now.name === f.name));
  return [...all, ...gone];
}

/**
 * What the history is to say of a field that is `text` at a moment: null for nothing, because
 * that shows already without it.
 */
export function pastText(
  name: string,
  text: string,
  fields: readonly FieldData[],
  history: readonly PastData[],
  at: string,
  moments: readonly string[],
): string | null {
  const others = history.filter((past) => !sameMoment(past.until, at));
  const without = fieldsAt(fields, others, at, moments).find((f) => f.name === name);
  const value = without ? without.value : "";
  return text.trimEnd() === value ? null : text;
}

/** All that was different until a moment. */
export interface HistoryRow<N, R> {
  readonly until: string;
  readonly note: string | null;
  readonly fields: readonly FieldData[];
  /** The project has the moment. */
  readonly listed: boolean;
  readonly names: readonly N[];
  readonly relations: readonly R[];
}

/**
 * The history in the order of the story, with the names and relationships that have ended.
 * What the project does not list comes at the end.
 */
export function historyOf<N extends Partial<Times>, R extends { readonly times: Times }>(
  history: readonly PastData[],
  names: readonly N[],
  relations: readonly R[],
  moments: readonly string[],
): Array<HistoryRow<N, R>> {
  const pasts = history.filter((p) => p.fields.length > 0 || p.note !== null);
  const ends = [...pasts.map((p) => p.until), ...names.map((n) => n.until), ...relations.map((r) => r.times.until)];
  const untils = ends.filter((m): m is string => typeof m === "string" && m.trim() !== "");
  const all = untils.filter((m, i) => untils.findIndex((other) => sameMoment(other, m)) === i);
  const rows = all.map((name) => {
    const place = placeOf(name, moments);
    const isThen = (until: string | null | undefined): boolean => !!until && sameMoment(until, name);
    // Another program can have written one twice.
    const there = pasts.filter((p) => isThen(p.until));
    const row: HistoryRow<N, R> = {
      until: place === null ? name : (moments[place] ?? EARLIER),
      note: there.find((p) => p.note !== null)?.note ?? null,
      fields: there.flatMap((p) => p.fields),
      listed: place !== null,
      names: names.filter((n) => isThen(n.until)),
      relations: relations.filter((r) => isThen(r.times.until)),
    };
    return { row, place: place ?? moments.length };
  });
  return rows.sort((a, b) => a.place - b.place).map(({ row }) => row);
}

/** Whether the history has something of its own for a field until this moment. */
export function hasPast(history: readonly PastData[], moment: string, field: string): boolean {
  return history.some((past) => sameMoment(past.until, moment) && past.fields.some((f) => f.name === field));
}

// The list of the project

/** What the project has about a moment (`MomentData` in app/src-tauri). */
export interface MomentUse {
  readonly name: string;
  /** It is in the project's list, or before all of them. */
  readonly listed: boolean;
  /** The files that take place then, by a tag of their own. */
  readonly files: readonly ProjectFile[];
  /** The entries with history until then. */
  readonly profiles: readonly ProjectFile[];
  /** The period that has the same name. */
  readonly period: ProjectFile | null;
}

/** A change of the list (`ChangeData` in app/src-tauri). */
export type MomentChange =
  | { readonly add: string }
  /** To this place in the list, counted without it. */
  | { readonly move: readonly [name: string, to: number] }
  | { readonly rename: readonly [from: string, to: string] }
  /** With the moment that takes its place, if it is used. */
  | { readonly remove: readonly [name: string, instead: string | null] };

/**
 * When a scene takes place: by its own tag, or else that of the nearest folder it is in
 * (M4_PLAN D17). Null if none of them says.
 */
export function momentOf(
  path: string,
  tags: readonly string[],
  items: readonly ProjectItem[],
  moments: readonly string[],
): string | null {
  const momentIn = (tags: readonly string[]): string | null => {
    const tag = tags.find((tag) => placeOf(tag, moments) !== null);
    if (tag === undefined) return null;
    return moments[placeOf(tag, moments) ?? -1] ?? EARLIER;
  };
  let found: string | null = null;
  let inside = items;
  for (;;) {
    const folder = inside.find((i) => i.kind === "folder" && path.startsWith(`${i.path}/`));
    if (!folder) return momentIn(tags) ?? found;
    found = momentIn(folder.tags) ?? found;
    inside = folder.items;
  }
}

/** The folders of the project whose tag says that they take place at a moment. */
export function foldersAt(items: readonly ProjectItem[], moment: string): ProjectItem[] {
  return items.flatMap((item) => {
    const isTagged = item.kind === "folder" && item.tags.some((tag) => sameMoment(tag, moment));
    return [...(isTagged ? [item] : []), ...foldersAt(item.items, moment)];
  });
}

/** How much has a moment, as one text. */
export function usedText(folders: number, { files, profiles }: Pick<MomentUse, "files" | "profiles">): string {
  const count = (n: number, one: string, many = `${one}s`): string => (n === 0 ? "" : n === 1 ? `1 ${one}` : `${n} ${many}`);
  const all = [count(folders, "folder"), count(files.length, "file"), count(profiles.length, "profile")];
  return all.filter((text) => text !== "").join(", ") || "not used yet";
}

/** Folders and files that can take place at a moment: all but those of the Compendium and the Archive. */
export function scenesIn(items: readonly ProjectItem[], compendium: string): ProjectItem[] {
  const isScene = (item: ProjectItem): boolean => item.kind === "text" || (item.kind === "folder" && !item.fixed);
  const all = (items: readonly ProjectItem[]): ProjectItem[] => items.flatMap((i) => [...(isScene(i) ? [i] : []), ...all(i.items)]);
  return all(items.filter((i) => !(i.fixed && [compendium.toLowerCase(), "archive"].includes(i.path.toLowerCase()))));
}

const FOUND = 8;

/** Those whose name has all of what was typed; the ones that start with it come first. */
export function findScenes(items: readonly ProjectItem[], compendium: string, query: string): ProjectItem[] {
  const typed = query.trim().toLowerCase();
  const fits = scenesIn(items, compendium).filter((i) => i.name.toLowerCase().includes(typed));
  const starts = (i: ProjectItem): boolean => i.name.toLowerCase().startsWith(typed);
  return [...fits.filter(starts), ...fits.filter((i) => !starts(i))].slice(0, FOUND);
}
