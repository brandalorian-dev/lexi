import { describe, expect, it } from "vitest";
import { followSpot, type Spot } from "./session";

describe("a place in a text that was changed elsewhere", () => {
  const at = (caret: number, top: number | null = null): Spot => ({
    caret: { block: caret, offset: 5 },
    top: top === null ? null : { block: top, part: 0.5, gap: 0 },
  });
  const old = ["a", "b", "c", "d"];

  it("stays in its block when others come or go before it", () => {
    expect(followSpot(at(2, 1), old, ["new", "newer", ...old])).toEqual(at(4, 3));
    expect(followSpot(at(3, 2), old, ["b", "c", "d"])).toEqual(at(2, 1));
  });

  it("stays where it is when something changes behind it", () => {
    expect(followSpot(at(1, 0), old, ["a", "b", "x", "y", "d"])).toEqual(at(1, 0));
    expect(followSpot(at(1), old, old)).toEqual(at(1));
  });

  it("stays in a changed block, and does not count the same block twice", () => {
    expect(followSpot(at(1), old, ["a", "changed", "c", "d"])).toEqual(at(1));
    expect(followSpot(at(1, 0), ["a", "a"], ["a", "a", "a"])).toEqual(at(1, 0));
  });
});
