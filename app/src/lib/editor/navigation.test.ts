import { describe, expect, it } from "vitest";
import { chooseCaretBox, paragraphTarget } from "./navigation";

describe("paragraphTarget", () => {
  const order = [10, 20, 30];
  const endOf = (id: number) => id; // a block's length is its id, for the test

  it("goes up to the start of the current paragraph", () => {
    expect(paragraphTarget(order, { block: 20, offset: 5 }, "up", endOf)).toEqual({ block: 20, offset: 0 });
  });

  it("goes up to the previous paragraph from a start", () => {
    expect(paragraphTarget(order, { block: 20, offset: 0 }, "up", endOf)).toEqual({ block: 10, offset: 0 });
  });

  it("stays at the start of the first paragraph", () => {
    expect(paragraphTarget(order, { block: 10, offset: 0 }, "up", endOf)).toEqual({ block: 10, offset: 0 });
  });

  it("goes down to the start of the next paragraph", () => {
    expect(paragraphTarget(order, { block: 10, offset: 3 }, "down", endOf)).toEqual({ block: 20, offset: 0 });
  });

  it("goes down to the end of the last paragraph", () => {
    expect(paragraphTarget(order, { block: 30, offset: 0 }, "down", endOf)).toEqual({ block: 30, offset: 30 });
  });
});

function rect(left: number, top: number, width: number, height: number): DOMRect {
  return { left, top, width, height, right: left + width, bottom: top + height, x: left, y: top, toJSON: () => ({}) };
}

describe("chooseCaretBox", () => {
  // The last character of line 1 and the first of line 2, at a soft wrap.
  const endOfLine = rect(300, 0, 8, 20);
  const startOfNext = rect(0, 20, 8, 20);

  it("puts the caret between characters on one line", () => {
    expect(chooseCaretBox(rect(10, 0, 8, 20), rect(18, 0, 8, 20), null)).toEqual({ left: 18, top: 0, height: 20 });
  });

  it("puts the caret at the start of the next line by default", () => {
    expect(chooseCaretBox(endOfLine, startOfNext, null)).toEqual({ left: 0, top: 20, height: 20 });
  });

  it("keeps the caret at the end of the line after the End key", () => {
    expect(chooseCaretBox(endOfLine, startOfNext, { upstream: true })).toEqual({ left: 308, top: 0, height: 20 });
  });

  it("follows the line that was clicked", () => {
    expect(chooseCaretBox(endOfLine, startOfNext, { pointerY: 5 })).toEqual({ left: 308, top: 0, height: 20 });
    expect(chooseCaretBox(endOfLine, startOfNext, { pointerY: 25 })).toEqual({ left: 0, top: 20, height: 20 });
  });

  it("uses whichever side exists at the ends of a block", () => {
    expect(chooseCaretBox(endOfLine, null, null)).toEqual({ left: 308, top: 0, height: 20 });
    expect(chooseCaretBox(null, startOfNext, null)).toEqual({ left: 0, top: 20, height: 20 });
    expect(chooseCaretBox(null, null, null)).toBeNull();
  });
});
