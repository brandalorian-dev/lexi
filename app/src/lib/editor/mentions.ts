// The words of the Compendium in the open document (M4_PLAN section 3.8). The engine finds them;
// this keeps what it found, block by block. A block is looked at when it is about to show, so a
// keystroke costs one block and opening a long document costs nothing.

import type { Changes, Keywords, Position } from "../engine";
import type { MentionChoice } from "../settings";
import type { ViewCore } from "./core";
import type { Span } from "./marking";

/** A place in the text that names entries. */
export interface Mention {
  readonly block: number;
  readonly start: number;
  readonly end: number;
  /** Their numbers. */
  readonly entries: readonly number[];
}

/** What to look for in a document. */
export interface PageKeywords {
  readonly words: Keywords;
  /** The number of the entry that the document is, whose names do not count in it. */
  readonly own: number | undefined;
  /** Which mentions show. */
  readonly choice: MentionChoice;
}

/** What `Editor.mentionsIn` gives: start, end, how many entries, and their numbers; then the next. */
export function mentionsFrom(block: number, found: ArrayLike<number>): Mention[] {
  const all: Mention[] = [];
  for (let i = 0; i + 2 < found.length; ) {
    const [start = 0, end = 0, count = 0] = [found[i], found[i + 1], found[i + 2]];
    all.push({ block, start, end, entries: Array.from({ length: count }, (_, n) => found[i + 3 + n] ?? 0) });
    i += 3 + count;
  }
  return all;
}

/** Those that name an entry for the first time. What `seen` has does not count; it grows. */
export function firstOnes(all: readonly Mention[], seen: Set<number>): Mention[] {
  return all.filter(({ entries }) => {
    const isFirst = entries.some((e) => !seen.has(e));
    for (const e of entries) seen.add(e);
    return isFirst;
  });
}

/** Which of several places was shown, counted from 1. */
export interface PlaceOf {
  readonly at: number;
  readonly of: number;
}

/** The first of these places that begins at `from` or after it, or else the first of all. `order` has the blocks. */
export function nextFrom(all: readonly Mention[], from: Position, order: ReadonlyMap<number, number>): number {
  const place = (block: number): number => order.get(block) ?? 0;
  const next = all.findIndex((m) => (m.block === from.block ? m.start >= from.offset : place(m.block) > place(from.block)));
  return Math.max(next, 0);
}

const NONE: readonly Mention[] = [];

export class Mentions {
  private keywords: PageKeywords | null = null;
  private readonly found = new Map<number, readonly Mention[]>();
  /** Those of the blocks that show, by the choice; with "file" of all blocks at once. */
  private readonly shown = new Map<number, readonly Mention[]>();

  constructor(private readonly core: ViewCore) {}

  get active(): boolean {
    return this.keywords !== null;
  }

  look(keywords: PageKeywords | null): void {
    this.keywords = keywords;
    this.clear();
  }

  /** To call when the page shows another text. */
  clear(): void {
    this.found.clear();
    this.shown.clear();
  }

  /** Forgets what the engine has changed. */
  update(changes: Changes): void {
    for (const id of [...changes.removed, ...changes.updated.map((b) => b.id)]) {
      this.found.delete(id);
      this.shown.delete(id);
    }
    // Another one can be the first now.
    if (this.keywords?.choice === "file") this.shown.clear();
  }

  private all(block: number): readonly Mention[] {
    const known = this.found.get(block);
    if (known) return known;
    const ed = this.core.editor;
    if (!ed || !this.keywords) return NONE;
    const { words, own } = this.keywords;
    let found: readonly Mention[] = NONE;
    try {
      found = mentionsFrom(block, ed.mentionsIn(block, words, own));
    } catch (error) {
      // After a crash of the engine the text must still show, to be copied.
      console.error("lexi: the names in the text could not be found", error);
    }
    this.found.set(block, found);
    return found;
  }

  private of(block: number): readonly Mention[] {
    if (!this.keywords) return NONE;
    const { choice } = this.keywords;
    if (choice === "all") return this.all(block);
    const known = this.shown.get(block);
    if (known) return known;
    if (choice === "paragraph") this.shown.set(block, firstOnes(this.all(block), new Set()));
    else {
      const seen = new Set<number>();
      for (const id of this.core.page.ids()) this.shown.set(id, firstOnes(this.all(id), seen));
    }
    return this.shown.get(block) ?? NONE;
  }

  /** The parts of a block to underline. */
  readonly inBlock = (block: number): readonly Span[] => this.of(block).map(({ start, end }): Span => [start, end]);

  /** The underlined word at a place, also right behind it. */
  at({ block, offset }: Position): Mention | null {
    const all = this.of(block);
    return all.find((m) => m.start <= offset && offset < m.end) ?? all.find((m) => m.end === offset) ?? null;
  }
}
