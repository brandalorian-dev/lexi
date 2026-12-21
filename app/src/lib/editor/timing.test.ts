import { describe, expect, it } from "vitest";
import { formatReport, keystroke, percentile, summarize, wordCount } from "./timing";

describe("percentile", () => {
  it("uses the nearest rank", () => {
    const sorted = Array.from({ length: 100 }, (_, i) => i + 1);
    expect(percentile(sorted, 50)).toBe(50);
    expect(percentile(sorted, 95)).toBe(95);
    expect(percentile(sorted, 100)).toBe(100);
    expect(percentile(sorted, 0)).toBe(1);
  });

  it("handles short and empty lists", () => {
    expect(percentile([7], 95)).toBe(7);
    expect(percentile([1, 2, 3], 50)).toBe(2);
    expect(percentile([], 50)).toBeNaN();
  });
});

describe("summarize", () => {
  it("sorts before ranking", () => {
    expect(summarize([5, 1, 4, 2, 3])).toEqual({ count: 5, median: 3, p95: 5, max: 5 });
  });
});

describe("keystroke", () => {
  it("types five-letter words separated by spaces", () => {
    const typed = Array.from({ length: 18 }, (_, i) => keystroke(i)).join("");
    expect(typed).toMatch(/^([a-z]{5} ){3}$/);
  });
});

describe("wordCount", () => {
  it("counts runs of non-space", () => {
    expect(wordCount("  one two\n\nthree ")).toBe(3);
    expect(wordCount("")).toBe(0);
  });
});

describe("formatReport", () => {
  it("gives one line per place", () => {
    const s = { count: 2, median: 1, p95: 2, max: 2 };
    const text = formatReport({
      words: 50_000,
      keystrokesPerPlace: 2,
      places: [{ where: "start", ...s }],
      all: s,
      work: s,
    });
    expect(text).toBe(
      "2 keystrokes at each place, 50,000 words\n" +
        "start: median 1.0 ms, 95th percentile 2.0 ms, max 2.0 ms\n" +
        "all: median 1.0 ms, 95th percentile 2.0 ms, max 2.0 ms\n" +
        "without the frame wait: median 1.0 ms, 95th percentile 2.0 ms, max 2.0 ms",
    );
  });
});
