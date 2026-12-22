// Copy, cut and paste as plain text. The engine's text is used, not the webview's.

import type { ViewCore } from "./core";

export function paste(core: ViewCore, e: ClipboardEvent): void {
  const ed = core.editor;
  if (!ed) return;
  e.preventDefault();
  const text = e.clipboardData?.getData("text/plain") ?? "";
  const t0 = performance.now();
  core.run(t0, () => ed.pasteText(text, t0));
}

export function copy(core: ViewCore, e: ClipboardEvent, cut: boolean): void {
  const ed = core.editor;
  const sel = document.getSelection();
  if (!ed || !sel || sel.isCollapsed) return;
  e.preventDefault();
  // The engine's text, one line per block, so that pasting it back gives the
  // same paragraphs (the webview's own text puts blank lines between them).
  e.clipboardData?.setData("text/plain", ed.selectedText());
  if (cut) {
    const t0 = performance.now();
    core.run(t0, () => ed.deleteSelection(t0));
  }
}
