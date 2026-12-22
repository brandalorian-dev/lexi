// Working around scene breaks and raw blocks, which the caret can only stand on whole
// (M2_PLAN section 3.6). The webviews differ on how the caret gets there, so the view
// moves it itself whenever such a block is next to it or under it.

import { selection, setSelection, type Editor, type Position } from "../engine";
import type { ViewCore } from "./core";
import { blockElementOf, toEnginePosition, type DomPoint } from "./positions";
import { BLOCK_ATTR, blockId, isAtomic } from "./render";
import { moveTo, readDomSelection, samePosition, syncDomSelection } from "./selection";

/** Whether an end of the selection, or the caret, is on such a block. */
export function touchesAtomic(core: ViewCore, ed: Editor): boolean {
  const { anchor, head } = selection(ed);
  return core.page.isAtomicAt(anchor) || core.page.isAtomicAt(head);
}

/**
 * Handles a key that moves or deletes at a scene break or raw block. Returns false if
 * it is none of those, or the webview does it well enough.
 */
export function atomicKey(core: ViewCore, ed: Editor, e: KeyboardEvent): boolean {
  if (e.altKey) return false;
  const ctrl = e.ctrlKey || e.metaKey;
  const vertical = e.key === "ArrowUp" || e.key === "ArrowDown";
  if (!vertical) core.caret.column = null;
  switch (e.key) {
    case "ArrowUp":
    case "ArrowDown":
      return !ctrl && moveVertically(core, ed, e.key === "ArrowUp" ? -1 : 1, e.shiftKey);
    case "ArrowLeft":
    case "ArrowRight":
      return moveSideways(core, ed, e.key === "ArrowLeft" ? -1 : 1, e.shiftKey);
    case "Home":
    case "End":
      return ctrl ? moveToEdge(core, ed, e.key === "Home", e.shiftKey) : isOnAtomic(core, ed);
    case "PageUp":
    case "PageDown":
      // The webview moves on from the nearest text.
      if (isOnAtomic(core, ed)) moveToText(core, ed, e.key === "PageUp" ? -1 : 1, e.shiftKey);
      return false;
    case "Enter": {
      readDomSelection(ed, core.page);
      if (ctrl || !touchesAtomic(core, ed)) return false;
      const t0 = performance.now();
      core.run(t0, () => (e.shiftKey ? ed.insertLineBreak(t0) : ed.splitBlock(t0)));
      return true;
    }
    case "Backspace":
    case "Delete": {
      // Shift+Delete cuts.
      if (e.key === "Delete" && e.shiftKey) return false;
      readDomSelection(ed, core.page);
      if (!touchesAtomic(core, ed)) return false;
      const t0 = performance.now();
      core.run(t0, () => (e.key === "Delete" ? ed.deleteForward(t0) : ed.deleteBackward(t0)));
      return true;
    }
    default:
      return typeOnAtomic(core, ed, e);
  }
}

/**
 * Types a character on such a block. Where two of them meet the webview has no place
 * for a caret, and sends no `beforeinput`.
 */
function typeOnAtomic(core: ViewCore, ed: Editor, e: KeyboardEvent): boolean {
  const altGr = e.getModifierState("AltGraph");
  // One character, which can be two UTF-16 units; the other keys have longer names.
  if ([...e.key].length !== 1 || ((e.ctrlKey || e.metaKey) && !altGr)) return false;
  readDomSelection(ed, core.page);
  if (!touchesAtomic(core, ed)) return false;
  const t0 = performance.now();
  core.run(t0, () => ed.insertText(e.key, t0));
  return true;
}

/**
 * An input method or a dead key is about to write, and the caret is on such a block
 * with no text before it: gives it an empty paragraph after the block to write in.
 */
export function makeRoomToCompose(core: ViewCore, ed: Editor): void {
  readDomSelection(ed, core.page);
  const { anchor, head } = selection(ed);
  const el = core.page.element(head.block);
  if (!el || !isAtomic(el) || !samePosition(anchor, head)) return;
  const before = neighbour(el, -1);
  if (before && !isAtomic(before)) return;
  const t0 = performance.now();
  core.run(t0, () => ed.insertText("", t0));
}

function isOnAtomic(core: ViewCore, ed: Editor): boolean {
  readDomSelection(ed, core.page);
  return core.page.isAtomicAt(selection(ed).head);
}

type Direction = -1 | 1;

function neighbour(el: Element, direction: Direction): HTMLElement | null {
  let next = direction < 0 ? el.previousElementSibling : el.nextElementSibling;
  while (next && !next.hasAttribute(BLOCK_ATTR)) {
    next = direction < 0 ? next.previousElementSibling : next.nextElementSibling;
  }
  return next as HTMLElement | null;
}

function moveSideways(core: ViewCore, ed: Editor, direction: Direction, extend: boolean): boolean {
  readDomSelection(ed, core.page);
  const { anchor, head } = selection(ed);
  if (!extend && !samePosition(anchor, head)) {
    // The caret goes to that end of the selection.
    const [from, to] = core.page.inOrder(anchor, head);
    const end = direction < 0 ? from : to;
    if (!core.page.isAtomicAt(end)) return false;
    moveTo(core, end, false);
    return true;
  }
  const el = core.page.element(head.block);
  if (!el) return false;
  const next = neighbour(el, direction);
  const onAtomic = isAtomic(el);
  if (!onAtomic) {
    const edge = direction < 0 ? 0 : core.page.endOf(head.block).offset;
    if (!next || !isAtomic(next) || head.offset !== edge) return false;
  }
  if (next) moveTo(core, direction < 0 ? core.page.endOf(blockId(next)) : { block: blockId(next), offset: 0 }, extend);
  return true;
}

function moveVertically(core: ViewCore, ed: Editor, direction: Direction, extend: boolean): boolean {
  readDomSelection(ed, core.page);
  const { anchor, head } = selection(ed);
  const [from, to] = core.page.inOrder(anchor, head);
  const at = extend ? head : direction < 0 ? from : to;
  const el = core.page.element(at.block);
  if (!el) return false;
  const next = neighbour(el, direction);
  if (!isAtomic(el)) {
    if (!next || !isAtomic(next)) return false;
    const box = core.caret.boxAt(el, at);
    const block = el.getBoundingClientRect();
    const middle = box.top + box.height / 2;
    const toEdge = direction < 0 ? middle - block.top : block.bottom - middle;
    // Another line of this block is in between.
    if (toEdge > lineHeight(el)) return false;
    // Kept over several presses, so that passing a block does not shift it.
    core.caret.column ??= box.left;
    moveTo(core, { block: blockId(next), offset: 0 }, extend);
    return true;
  }
  const target = !next
    ? at
    : isAtomic(next)
      ? { block: blockId(next), offset: 0 }
      : nearestLine(core, next, direction);
  moveTo(core, target, extend);
  return true;
}

function lineHeight(el: HTMLElement): number {
  const style = getComputedStyle(el);
  return parseFloat(style.lineHeight) || parseFloat(style.fontSize) * 1.5;
}

/** The position in the line of `el` that is met first, below or above the caret's column. */
function nearestLine(core: ViewCore, el: HTMLElement, direction: Direction): Position {
  const column = core.caret.column;
  const fallback = direction < 0 ? core.page.endOf(blockId(el)) : { block: blockId(el), offset: 0 };
  if (column === null) return { block: blockId(el), offset: direction < 0 ? fallback.offset : 0 };
  const find = (): Position | null => {
    const box = el.getBoundingClientRect();
    const half = lineHeight(el) / 2;
    const x = Math.min(Math.max(column, box.left + 1), box.right - 1);
    const point = domPointAt(x, direction < 0 ? box.bottom - half : box.top + half);
    if (!point || blockElementOf(core.host, point.node) !== el) return null;
    return toEnginePosition(core.host, point.node, point.offset);
  };
  const found = find();
  if (found) return found;
  // That line is not on the screen.
  el.scrollIntoView({ block: direction < 0 ? "end" : "start" });
  return find() ?? fallback;
}

/** The place in the text under a point of the screen. */
function domPointAt(x: number, y: number): DomPoint | null {
  // The standard name, and the one WebKit has.
  if (document.caretPositionFromPoint) {
    const at = document.caretPositionFromPoint(x, y);
    return at && { node: at.offsetNode, offset: at.offset };
  }
  const range = document.caretRangeFromPoint?.(x, y);
  return range ? { node: range.startContainer, offset: range.startOffset } : null;
}

/** Ctrl+Home and Ctrl+End, from such a block or to one. */
function moveToEdge(core: ViewCore, ed: Editor, start: boolean, extend: boolean): boolean {
  const all = core.page.blockElements();
  const el = start ? all[0] : all[all.length - 1];
  if (!el || !(isAtomic(el) || isOnAtomic(core, ed))) return false;
  moveTo(core, start ? { block: blockId(el), offset: 0 } : core.page.endOf(blockId(el)), extend);
  return true;
}

/** Moves the caret to the nearest text in a direction, if there is any. */
function moveToText(core: ViewCore, ed: Editor, direction: Direction, extend: boolean): void {
  let el: HTMLElement | null = core.page.element(selection(ed).head.block) ?? null;
  while (el && isAtomic(el)) el = neighbour(el, direction);
  if (el) moveTo(core, direction < 0 ? core.page.endOf(blockId(el)) : { block: blockId(el), offset: 0 }, extend);
}

/** Selects everything. */
export function selectAll(core: ViewCore): void {
  const ed = core.editor;
  const all = core.page.blockElements();
  const [first, last] = [all[0], all[all.length - 1]];
  if (!ed || !first || !last) return;
  setSelection(ed, { anchor: { block: blockId(first), offset: 0 }, head: core.page.endOf(blockId(last)) });
  core.caret.hint = null;
  syncDomSelection(ed, core.page);
  core.updateCaret();
}

/**
 * A press of the mouse on such a block puts the caret on it. Dragging from it, or onto
 * it from text, selects it whole. The webviews do nothing, stop the selection before
 * it, or select a part of a raw block's text.
 */
export function atomicMouseDown(core: ViewCore, e: MouseEvent): void {
  if (e.button !== 0) return;
  const el = blockElementOf(core.host, e.target as Node);
  const fromAtomic = el !== null && isAtomic(el);
  if (fromAtomic) {
    e.preventDefault();
    core.host.focus({ preventScroll: true });
    choose(core, { block: blockId(el), offset: 0 }, e.shiftKey);
  }

  const drag = (move: MouseEvent): void => {
    if ((move.buttons & 1) === 0) {
      stop();
      return;
    }
    const over = blockElementOf(core.host, document.elementFromPoint(move.clientX, move.clientY));
    if (over && isAtomic(over)) {
      if (!fromAtomic && !core.heldEnd && core.editor) readDomSelection(core.editor, core.page);
      core.heldEnd = { block: blockId(over), offset: 0 };
      choose(core, core.heldEnd, true);
      return;
    }
    core.heldEnd = null;
    // From text to text is the webview's.
    if (!fromAtomic) return;
    const point = domPointAt(move.clientX, move.clientY);
    const at = point && core.host.contains(point.node) && toEnginePosition(core.host, point.node, point.offset);
    if (at) choose(core, at, true);
  };
  const stop = (): void => {
    document.removeEventListener("mousemove", drag);
    document.removeEventListener("mouseup", stop);
    // The webview's last change of the selection is still to be reported.
    setTimeout(() => (core.heldEnd = null), 0);
  };
  document.addEventListener("mousemove", drag);
  document.addEventListener("mouseup", stop);
}

/** Moves the caret or the selection's end without scrolling to it. */
function choose(core: ViewCore, head: Position, extend: boolean): void {
  const ed = core.editor;
  if (!ed) return;
  const now = selection(ed);
  if (extend && samePosition(now.head, head)) return;
  setSelection(ed, { anchor: extend ? now.anchor : head, head });
  core.caret.hint = null;
  syncDomSelection(ed, core.page);
  core.updateCaret();
}
