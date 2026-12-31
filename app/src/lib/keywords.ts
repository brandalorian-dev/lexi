// The words of a project that lead to entries of its Compendium, and where entries are
// mentioned (M4_PLAN section 3.8).

import type { FileLinks, FoundEntry, ProjectFile } from "./details";
import { Keywords } from "./engine";

/** The words of all entries (`KeywordData` in app/src-tauri). */
export interface KeywordData {
  /** The entries, by the numbers that the words name them with. */
  readonly entries: readonly ProjectFile[];
  /** Each with the number of its entry, and how it leads there. */
  readonly words: ReadonlyArray<readonly [text: string, entry: number, role: number]>;
}

/** What the text of a file mentions, and what mentions the file (`MentionLook` in app/src-tauri). */
export interface MentionLook {
  readonly entries: readonly FoundEntry[];
  readonly from: readonly ProjectFile[];
}

/** The words for the engine. Whoever gets them must `free` them. */
export function keywordsOf({ words }: KeywordData): Keywords {
  return new Keywords(
    words.map(([text]) => text),
    Uint32Array.from(words, ([, entry]) => entry),
    Uint8Array.from(words, ([, , role]) => role),
  );
}

/** Without the files that there is a link to or from already. */
export function unlinked({ entries, from }: MentionLook, links: FileLinks): MentionLook {
  const pathsOf = (groups: FileLinks["to"]): string[] => groups.flatMap((g) => g.rows.map((r) => r.file.path));
  const related = (side: "own" | "other"): string[] =>
    links.relations.filter((r) => (side === "own" ? r.own.length > 0 : r.other !== null)).map((r) => r.file.path);
  const to = new Set([...pathsOf(links.to), ...related("own")]);
  const back = new Set([...pathsOf(links.from), ...related("other")]);
  return { entries: entries.filter((e) => !to.has(e.file.path)), from: from.filter((f) => !back.has(f.path)) };
}
