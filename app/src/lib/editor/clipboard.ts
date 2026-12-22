// Copy, cut and paste as plain text. The engine's text is used, not the webview's.

import { selection } from "../engine";
import { touchesAtomic } from "./atomic";
import type { ViewCore } from "./core";
import { readDomSelection, samePosition, showCaret } from "./selection";

export function paste(core: ViewCore, e: ClipboardEvent): void {
  const ed = core.editor;
  if (!ed) return;
  e.preventDefault();
  const text = e.clipboardData?.getData("text/plain") ?? "";
  // Nothing Lexi can paste, such as a picture: the selected text must stay.
  if (!text) return;
  const t0 = performance.now();
  core.run(t0, () => ed.pasteText(text, t0));
}

export function copy(core: ViewCore, e: ClipboardEvent, cut: boolean): void {
  const ed = core.editor;
  if (!ed) return;
  readDomSelection(ed, core.page);
  const { anchor, head } = selection(ed);
  const collapsed = samePosition(anchor, head);
  // A caret on a scene break or raw block stands for all of it.
  if (collapsed && !touchesAtomic(core, ed)) return;
  e.preventDefault();
  // The engine's text, one line per block, so that pasting it back gives the
  // same paragraphs (the webview's own text puts blank lines between them).
  e.clipboardData?.setData("text/plain", ed.selectedText());
  if (cut) {
    const t0 = performance.now();
    core.run(t0, () => (collapsed ? ed.deleteForward(t0) : ed.deleteSelection(t0)));
    showCaret(core);
  }
}
