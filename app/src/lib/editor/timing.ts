// The timing harness for the keystroke budget (M1_PLAN sections 3.6 and 5.2).
//
// It plays keystrokes into the open document at its start, middle and end, and
// measures each one from its `beforeinput` event to the end of layout in the next
// frame, as the budget is defined. The keystrokes are synthetic `beforeinput`
// events: they go through the same handler as typing does (the engine edit and the
// redraw), but not through the webview's own key handling, which the automated
// input tests cover instead.

import type { FindQuery } from "../engine";

export type CaretPlace = "start" | "middle" | "end";

export const CARET_PLACES: readonly CaretPlace[] = ["start", "middle", "end"];

/** What the harness needs from the editor view. */
export interface TimingTarget {
  /** The editable element that receives `beforeinput`. */
  readonly element: HTMLElement;
  placeCaret(where: CaretPlace): void;
  markdown(): string;
  load(markdown: string): void;
  /** Marks the matches on the screen now, which otherwise waits for the next frame. */
  paintMarks(): void;
}

export interface Summary {
  count: number;
  median: number;
  p95: number;
  max: number;
}

export interface TimingReport {
  /** Words in the document before the keystrokes. */
  words: number;
  keystrokesPerPlace: number;
  places: Array<Summary & { where: CaretPlace }>;
  all: Summary;
  /**
   * The same keystrokes without waiting for the frame: from `beforeinput` to the
   * end of a layout forced at once, with the marks of the find bar. The difference from `all` is mostly the wait
   * for the display's next frame, which a slow display (WSLg) makes long.
   */
  work: Summary;
}

/** The `p`-th percentile (0–100) of sorted samples, by the nearest-rank method. */
export function percentile(sorted: readonly number[], p: number): number {
  if (sorted.length === 0) return NaN;
  const rank = Math.ceil((p / 100) * sorted.length);
  return sorted[Math.min(Math.max(rank, 1), sorted.length) - 1] as number;
}

export function summarize(samples: readonly number[]): Summary {
  const sorted = [...samples].sort((a, b) => a - b);
  return {
    count: sorted.length,
    median: percentile(sorted, 50),
    p95: percentile(sorted, 95),
    max: sorted[sorted.length - 1] ?? NaN,
  };
}

/** The `i`-th character typed: words of five letters with spaces between. */
export function keystroke(i: number): string {
  return i % 6 === 5 ? " " : "etaoinshr".charAt(i % 9);
}

export function wordCount(text: string): number {
  return text.split(/\s+/).filter((w) => w.length > 0).length;
}

/** One line per place, for the debug panel and the CI log. */
export function formatReport(report: TimingReport): string {
  const ms = (n: number): string => `${n.toFixed(1)} ms`;
  const line = (label: string, s: Summary): string =>
    `${label}: median ${ms(s.median)}, 95th percentile ${ms(s.p95)}, max ${ms(s.max)}`;
  return [
    `${report.keystrokesPerPlace} keystrokes at each place, ${report.words.toLocaleString("en")} words`,
    ...report.places.map((p) => line(p.where, p)),
    line("all", report.all),
    line("without the frame wait", report.work),
  ].join("\n");
}

/** What the find timing needs from the editor view. */
export interface FindTimingTarget extends TimingTarget {
  find(query: FindQuery | null): void;
  replaceAll(query: FindQuery, text: string): number;
}

/**
 * Times finding every match of a common word and replacing them all, in the open document
 * (the budgets of M2_PLAN section 5.3), each up to the page laid out with its marks. The
 * document is opened again afterwards as it was.
 */
export function timeFind(target: FindTimingTarget, text = "the"): string {
  const original = target.markdown();
  const query: FindQuery = { text, matchCase: false, wholeWords: false };
  const timed = (work: () => void): string => {
    const t0 = performance.now();
    work();
    target.paintMarks();
    void target.element.offsetHeight;
    return `${(performance.now() - t0).toFixed(1)} ms`;
  };
  try {
    const find = timed(() => target.find(query));
    let count = 0;
    const replace = timed(() => (count = target.replaceAll(query, "THE")));
    const n = count.toLocaleString("en");
    return `Find “${text}”: ${find}\nReplace all ${n}: ${replace}`;
  } finally {
    target.find(null);
    target.load(original);
  }
}

const nextFrame = (): Promise<number> => new Promise((resolve) => requestAnimationFrame(resolve));

/**
 * Types `keystrokes` characters at each place and reports the times. The document
 * is opened again afterwards as it was, which clears the undo history.
 */
export async function timeTyping(target: TimingTarget, keystrokes = 500): Promise<TimingReport> {
  const original = target.markdown();
  const words = wordCount(original);
  const places: TimingReport["places"] = [];
  const everything: number[] = [];
  const work: number[] = [];
  try {
    for (const where of CARET_PLACES) {
      target.placeCaret(where);
      await nextFrame();
      const samples: number[] = [];
      for (let i = 0; i < keystrokes; i++) {
        const t0 = performance.now();
        target.element.dispatchEvent(
          new InputEvent("beforeinput", {
            inputType: "insertText",
            data: keystroke(i),
            bubbles: true,
            cancelable: true,
          }),
        );
        target.paintMarks();
        void target.element.offsetHeight;
        work.push(performance.now() - t0);
        await nextFrame();
        // Reading layout forces it, so the time includes it.
        void target.element.offsetHeight;
        samples.push(performance.now() - t0);
      }
      places.push({ where, ...summarize(samples) });
      everything.push(...samples);
    }
  } finally {
    target.load(original);
  }
  return {
    words,
    keystrokesPerPlace: keystrokes,
    places,
    all: summarize(everything),
    work: summarize(work),
  };
}
