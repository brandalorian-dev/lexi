// Keeps the webview's selection and the engine's in step, and moves the caret where
// the webviews differ.

import { selection, setSelection, type Editor } from "../engine";
import type { ViewCore } from "./core";
import { paragraphTarget } from "./navigation";
import type { Page } from "./page";
import { toEnginePosition } from "./positions";
import { blockId, isAtomic } from "./render";

/** Sets the webview's selection from the engine's. */
export function syncDomSelection(ed: Editor, page: Page): void {
  const sel = document.getSelection();
  if (!sel) return;
  const s = selection(ed);
  const anchor = page.domPoint(s.anchor);
  const head = page.domPoint(s.head);
  if (!anchor || !head) return;
  if (
    sel.anchorNode === anchor.node &&
    sel.anchorOffset === anchor.offset &&
    sel.focusNode === head.node &&
    sel.focusOffset === head.offset
  ) {
    return;
  }
  sel.setBaseAndExtent(anchor.node, anchor.offset, head.node, head.offset);
}

/**
 * Sets the engine's selection from the webview's. Returns false if the webview's
 * selection is not in the page.
 */
export function readDomSelection(ed: Editor, host: HTMLElement): boolean {
  const sel = document.getSelection();
  if (!sel || !sel.anchorNode || !sel.focusNode) return false;
  if (!host.contains(sel.anchorNode) || !host.contains(sel.focusNode)) return false;
  const anchor = toEnginePosition(host, sel.anchorNode, sel.anchorOffset);
  const head = toEnginePosition(host, sel.focusNode, sel.focusOffset);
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
  const target = paragraphTarget(order, s.head, direction, (id) => {
    const el = core.page.element(id);
    return !el || isAtomic(el) ? 0 : (core.page.block(id)?.text.length ?? 0);
  });
  try {
    setSelection(ed, { anchor: extend ? s.anchor : target, head: target });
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
