// Keeps the webview's selection and the engine's in step, and moves the caret where
// the webviews differ.

import { selection, setSelection, type Editor, type Position } from "../engine";
import type { ViewCore } from "./core";
import { paragraphTarget } from "./navigation";
import type { Page } from "./page";
import { toEnginePosition, toEngineRange, type DomPoint } from "./positions";
import { blockId } from "./render";

export function samePosition(a: Position, b: Position): boolean {
  return a.block === b.block && a.offset === b.offset;
}

/** The engine's selection as DOM points, or null if its blocks are not drawn. */
function wantedSelection(ed: Editor, page: Page): { anchor: DomPoint; head: DomPoint } | null {
  const s = selection(ed);
  const last = samePosition(s.anchor, s.head) ? null : page.inOrder(s.anchor, s.head)[1];
  const anchor = page.domPoint(s.anchor, last === s.anchor);
  const head = page.domPoint(s.head, last === s.head);
  return anchor && head && { anchor, head };
}

function shows(sel: Selection, { anchor, head }: { anchor: DomPoint; head: DomPoint }): boolean {
  return (
    sel.anchorNode === anchor.node &&
    sel.anchorOffset === anchor.offset &&
    sel.focusNode === head.node &&
    sel.focusOffset === head.offset
  );
}

/** Sets the webview's selection from the engine's. */
export function syncDomSelection(ed: Editor, page: Page): void {
  const sel = document.getSelection();
  const wanted = sel && wantedSelection(ed, page);
  if (!wanted || shows(sel, wanted)) return;
  const { anchor, head } = wanted;
  sel.setBaseAndExtent(anchor.node, anchor.offset, head.node, head.offset);
}

/**
 * Sets the engine's selection from the webview's. Returns false if the webview's
 * selection is not in the page.
 */
export function readDomSelection(ed: Editor, page: Page): boolean {
  const host = page.host;
  const sel = document.getSelection();
  if (!sel || !sel.anchorNode || !sel.focusNode) return false;
  if (!host.contains(sel.anchorNode) || !host.contains(sel.focusNode)) return false;
  // What the view set itself says nothing new.
  const wanted = wantedSelection(ed, page);
  if (wanted && shows(sel, wanted)) return true;
  let anchor = toEnginePosition(host, sel.anchorNode, sel.anchorOffset);
  let head = toEnginePosition(host, sel.focusNode, sel.focusOffset);
  if (!sel.isCollapsed) {
    const range = sel.getRangeAt(0);
    const ends = toEngineRange(
      host,
      { node: range.startContainer, offset: range.startOffset },
      { node: range.endContainer, offset: range.endOffset },
    );
    const forward = range.endContainer === sel.focusNode && range.endOffset === sel.focusOffset;
    if (ends) [anchor, head] = forward ? ends : [ends[1], ends[0]];
  }
  if (anchor && head) {
    try {
      setSelection(ed, { anchor, head });
    } catch (error) {
      console.warn("lexi: selection not taken", error);
    }
  }
  return true;
}

/** Ctrl+Up / Ctrl+Down: WebKitGTK has no paragraph movement, so the view does it. */
export function moveByParagraph(core: ViewCore, direction: "up" | "down", extend: boolean): void {
  const ed = core.editor;
  if (!ed) return;
  const s = selection(ed);
  const order = core.page.blockElements().map(blockId);
  const target = paragraphTarget(order, s.head, direction, (id) => core.page.endOf(id).offset);
  moveTo(core, target, extend);
}

/** Moves the caret, or with `extend` the end of the selection, and shows it. */
export function moveTo(core: ViewCore, target: Position, extend: boolean): void {
  const ed = core.editor;
  if (!ed) return;
  try {
    setSelection(ed, { anchor: extend ? selection(ed).anchor : target, head: target });
  } catch (error) {
    console.warn("lexi: selection not taken", error);
    return;
  }
  core.caret.hint = null;
  syncDomSelection(ed, core.page);
  core.updateCaret();
  const shown = core.caret.hidden ? core.page.element(target.block) : core.caret.element;
  shown?.scrollIntoView({ block: "nearest" });
}
