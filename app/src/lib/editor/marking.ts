// The marking layer (M2_PLAN section 3.9): colours or underlines parts of the text without
// changing the page elements the engine draws, with the CSS Custom Highlight API. app.css
// has the look of each kind of mark. Find uses it, and the words of the Compendium
// (mentions.ts); spelling (M5) will too.
//
// The webview has one set of highlights for the whole window. The pages of both halves share
// it: each layer gives its ranges, and one highlight of each kind has those of all.
//
// Only what is near the screen is marked, so a long document costs no more than a short one.

import type { Page } from "./page";

/** A part of a block's text, as UTF-16 offsets. */
export type Span = readonly [start: number, end: number];

/** Gives the parts of a block to mark. */
export type MarkSource = (block: number) => readonly Span[];

/** The kinds of marks, by their names in app.css. A later one is drawn over an earlier. */
export type MarkKind = "mention" | "find" | "find-current";
const ORDER: readonly MarkKind[] = ["mention", "find", "find-current"];

/** A block with more marks than this may reach far beyond the screen. */
const MANY = 100;

/** The first of `count` places in order for which `fits` is true, or `count`. */
function firstOf(count: number, fits: (i: number) => boolean): number {
  let [low, high] = [0, count];
  while (low < high) {
    const mid = (low + high) >> 1;
    if (fits(mid)) high = mid;
    else low = mid + 1;
  }
  return low;
}

/** The layers with something marked. */
const marked = new Map<MarkingLayer, ReadonlyMap<MarkKind, readonly Range[]>>();

export class MarkingLayer {
  private readonly sources = new Map<MarkKind, MarkSource>();
  private frame: number | undefined;
  /** Missing only in very old webviews, which then show no marks. */
  private readonly highlights = typeof Highlight === "undefined" ? undefined : CSS.highlights;

  constructor(
    private readonly page: Page,
    /** The part of the window the page shows in. */
    private readonly view: () => { top: number; bottom: number },
  ) {}

  /** Sets what one kind of mark covers, or nothing. */
  set(kind: MarkKind, source: MarkSource | null): void {
    if (source) this.sources.set(kind, source);
    else this.sources.delete(kind);
    this.refresh();
  }

  /** Marks again before the next frame: the text, its place or the sources have changed. */
  refresh(): void {
    if (this.sources.size === 0 && !marked.has(this)) return;
    this.frame ??= requestAnimationFrame(() => this.paint());
  }

  /** Marks what is near the screen now. */
  paint(): void {
    if (this.frame !== undefined) cancelAnimationFrame(this.frame);
    this.frame = undefined;
    if (!this.highlights) return;
    // What shows, and half a screen more on both sides, for scrolling.
    const { top, bottom } = this.view();
    const [from, to] = [top - (bottom - top) / 2, bottom + (bottom - top) / 2];
    const blocks = this.sources.size > 0 ? this.page.blocksBetween(from, to) : [];
    const own = new Map<MarkKind, readonly Range[]>();
    for (const [kind, source] of this.sources) {
      const ranges = blocks.flatMap((id) => this.nearRanges(id, source(id), from, to));
      if (ranges.length > 0) own.set(kind, ranges);
    }
    if (own.size > 0) marked.set(this, own);
    else marked.delete(this);
    ORDER.forEach((kind, priority) => {
      const ranges = [...marked.values()].flatMap((of) => of.get(kind) ?? []);
      // WebKitGTK redraws the old places only when the ranges are taken out one by one or
      // with `clear`, not when the highlight is replaced or deleted.
      this.highlights?.get(kind)?.clear();
      this.highlights?.delete(kind);
      if (ranges.length === 0) return;
      const highlight = new Highlight();
      // Not as arguments, whose number is limited.
      for (const range of ranges) highlight.add(range);
      highlight.priority = priority;
      this.highlights?.set(kind, highlight);
    });
  }

  destroy(): void {
    this.sources.clear();
    this.paint();
  }

  /** The marks of a block between two heights on the screen; if they are few, all. */
  private nearRanges(block: number, spans: readonly Span[], from: number, to: number): Range[] {
    let near = spans;
    if (spans.length > MANY) {
      const box = (i: number): DOMRect | undefined =>
        this.page.range(block, spans[i] as Span)?.getBoundingClientRect();
      const first = firstOf(spans.length, (i) => (box(i)?.bottom ?? Infinity) > from);
      const last = firstOf(spans.length, (i) => (box(i)?.top ?? Infinity) >= to);
      near = spans.slice(first, last);
    }
    return near.flatMap((span) => this.page.range(block, span) ?? []);
  }
}
