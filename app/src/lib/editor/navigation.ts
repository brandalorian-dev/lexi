// Caret movement the webview does not do the same way everywhere.

import type { Position } from "../engine";

/**
 * Where Ctrl+Up / Ctrl+Down move the caret, as in Word: up goes to the start of
 * the current paragraph, or of the previous one when already at a start; down
 * goes to the start of the next paragraph, or the end of the last one.
 *
 * `order` is the block ids in document order; `endOf` gives a block's end offset.
 */
export function paragraphTarget(
  order: readonly number[],
  head: Position,
  direction: "up" | "down",
  endOf: (block: number) => number,
): Position {
  const i = order.indexOf(head.block);
  if (i < 0) return head;
  if (direction === "up") {
    const previous = order[i - 1];
    if (head.offset > 0 || previous === undefined) return { block: head.block, offset: 0 };
    return { block: previous, offset: 0 };
  }
  const next = order[i + 1];
  if (next !== undefined) return { block: next, offset: 0 };
  return { block: head.block, offset: endOf(head.block) };
}

/** A rectangle for the caret: its left edge, top and height. */
export interface CaretBox {
  left: number;
  top: number;
  height: number;
}

/**
 * Chooses the caret's place from the characters on either side of it.
 *
 * At a soft line wrap the same offset is both the end of one line and the start
 * of the next. The webview knows which it meant but does not say, so the view
 * passes a hint: `upstream` after the End key, or the pointer's height after a
 * click. Otherwise the caret goes at the start of the next line.
 */
export function chooseCaretBox(
  before: DOMRect | null,
  after: DOMRect | null,
  hint: { upstream: true } | { pointerY: number } | null,
): CaretBox | null {
  const end = before && { left: before.right, top: before.top, height: before.height };
  const start = after && { left: after.left, top: after.top, height: after.height };
  if (!end || !start) return start ?? end;
  const sameLine = Math.abs(before!.top - after!.top) < Math.min(before!.height, after!.height) / 2;
  if (sameLine || !hint) return start;
  if ("upstream" in hint) return end;
  const onEndLine = hint.pointerY >= before!.top && hint.pointerY < before!.bottom;
  return onEndLine ? end : start;
}
