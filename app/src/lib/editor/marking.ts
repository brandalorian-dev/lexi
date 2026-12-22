// The marking layer (M2_PLAN section 3.9): colours or underlines parts of the text without
// changing the page elements the engine draws, with the CSS Custom Highlight API. app.css
// has the look of each kind of mark. Find uses it; keyword links (M4) and spelling (M5)
// will too.
//
// Only what is near the screen is marked, so a long document costs no more than a short one.

import type { Page } from "./page";

/** A part of a block's text, as UTF-16 offsets. */
export type Span = readonly [start: number, end: number];

/** Gives the parts of a block to mark. */
export type MarkSource = (block: number) => readonly Span[];

/** The kinds of marks, by their names in app.css. A later one is drawn over an earlier. */
export type MarkKind = "find" | "find-current";
const ORDER: readonly MarkKind[] = ["find", "find-current"];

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
    if (this.sources.size === 0 && !this.highlights?.size) return;
    this.frame ??= requestAnimationFrame(() => this.paint());
  }

  /** Marks what is near the screen now. */
  paint(): void {
    if (this.frame !== undefined) cancelAnimationFrame(this.frame);
    this.frame = undefined;
    if (!this.highlights) return;
    const blocks = this.sources.size > 0 ? this.nearBlocks() : [];
    ORDER.forEach((kind, priority) => {
      const source = this.sources.get(kind);
      const ranges = source ? blocks.flatMap((id) => source(id).flatMap((s) => this.page.range(id, s) ?? [])) : [];
      // WebKitGTK redraws the old places only when the ranges are taken out one by one or
      // with `clear`, not when the highlight is replaced or deleted.
      this.highlights?.get(kind)?.clear();
      this.highlights?.delete(kind);
      if (ranges.length === 0) return;
      const highlight = new Highlight(...ranges);
      highlight.priority = priority;
      this.highlights?.set(kind, highlight);
    });
  }

  destroy(): void {
    this.sources.clear();
    this.paint();
  }

  /** The blocks on the screen, and those within half a screen of it, for scrolling. */
  private nearBlocks(): number[] {
    const { top, bottom } = this.view();
    const margin = (bottom - top) / 2;
    return this.page.blocksBetween(top - margin, bottom + margin);
  }
}
