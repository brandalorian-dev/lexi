// Find and replace in the open document (M2_PLAN section 3.9). The engine finds; this keeps
// the matches up to date with the text, block by block, and moves between them.

import { findMatches, selection, type Changes, type FindQuery, type Position, type SelectionData } from "../engine";
import type { ViewCore } from "./core";
import type { Span } from "./marking";

export type Direction = "next" | "previous";

/** What the find bar shows. */
export interface FindState {
  count: number;
  /** The number of the match that is selected, from 1, or null if none is. */
  current: number | null;
}

/** With more changed blocks than this, everything is searched again in one go. */
const FEW_BLOCKS = 50;

const NONE: readonly Span[] = [];

export class Finder {
  private query: FindQuery | null = null;
  private readonly matches = new Map<number, Span[]>();
  private count = 0;

  constructor(private readonly core: ViewCore) {}

  get active(): boolean {
    return this.query !== null;
  }

  /** Looks for something else, or for nothing. */
  search(query: FindQuery | null): void {
    this.query = query?.text ? query : null;
    this.searchAll();
  }

  /** Searches the whole document, for example after another one was opened. */
  searchAll(): void {
    this.matches.clear();
    this.count = 0;
    const ed = this.core.editor;
    if (ed && this.query) this.add(findMatches(ed, this.query));
  }

  /** Searches again what the engine has changed. */
  update(changes: Changes): void {
    const ed = this.core.editor;
    if (!ed || !this.query) return;
    if (changes.updated.length > FEW_BLOCKS) {
      this.searchAll();
      return;
    }
    for (const id of [...changes.removed, ...changes.updated.map((b) => b.id)]) {
      this.count -= this.matches.get(id)?.length ?? 0;
      this.matches.delete(id);
    }
    for (const { id } of changes.updated) this.add(findMatches(ed, this.query, id));
  }

  private add(found: Float64Array): void {
    for (let i = 0; i + 2 < found.length; i += 3) {
      const [block, start, end] = [found[i] as number, found[i + 1] as number, found[i + 2] as number];
      const spans = this.matches.get(block);
      if (spans) spans.push([start, end]);
      else this.matches.set(block, [[start, end]]);
      this.count++;
    }
  }

  /** The matches in a block. */
  readonly inBlock = (block: number): readonly Span[] => this.matches.get(block) ?? NONE;

  /** The match that is exactly the selection, if it is one. */
  current(): { block: number; span: Span } | null {
    const range = this.selected();
    if (!range) return null;
    const [from, to] = range;
    if (from.block !== to.block) return null;
    const span = this.inBlock(from.block).find(([s, e]) => s === from.offset && e === to.offset);
    return span ? { block: from.block, span } : null;
  }

  state(): FindState | null {
    if (!this.query) return null;
    const current = this.current();
    if (!current) return { count: this.count, current: null };
    let before = 0;
    for (const id of this.core.page.ids()) {
      if (id === current.block) break;
      before += this.inBlock(id).length;
    }
    return { count: this.count, current: before + this.inBlock(current.block).indexOf(current.span) + 1 };
  }

  /**
   * The selection of the next or previous match from the selection, going round at the end
   * of the document. With `stay`, a match that starts where the selection does is next.
   */
  find(direction: Direction, stay = false): SelectionData | null {
    const range = this.selected();
    if (!range || this.count === 0) return null;
    const [from, to] = range;
    const ids = this.core.page.ids();
    const forward = direction === "next";
    // Past the current match; from any other selection, a match in it counts too.
    const at = forward ? (this.current() && !stay ? to : from) : from;
    const here = ids.indexOf(at.block);
    const fits = ([start, end]: Span): boolean => (forward ? start >= at.offset : end <= at.offset);
    // The block the selection is in comes first and, for its other part, last.
    for (let i = 0; i <= ids.length; i++) {
      const id = ids[(here + (forward ? i : -i) + ids.length * 2) % ids.length] as number;
      const spans = i === 0 ? this.inBlock(id).filter(fits) : this.inBlock(id);
      const span = forward ? spans[0] : spans[spans.length - 1];
      if (span) return { anchor: { block: id, offset: span[0] }, head: { block: id, offset: span[1] } };
    }
    return null;
  }

  /** The ends of the selection in document order. */
  private selected(): [Position, Position] | null {
    const ed = this.core.editor;
    if (!ed) return null;
    const { anchor, head } = selection(ed);
    return this.core.page.inOrder(anchor, head);
  }
}
