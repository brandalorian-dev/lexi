// Copy, cut and paste: the engine's text, as plain text and as HTML with its formatting
// (html.ts). The webview's own is not used.

import { selectedBlocks, selection } from "../engine";
import { touchesAtomic } from "./atomic";
import type { ViewCore } from "./core";
import { fromHtml, toFragment, toHtml } from "./html";
import { readDomSelection, samePosition, showCaret } from "./selection";

/** What is on the clipboard. A form that is not there is empty. */
export interface Pasted {
  html: string;
  text: string;
}

/** Pastes the formatted text if there is any, or else the plain text. */
export function paste(core: ViewCore, { html, text }: Pasted): void {
  const ed = core.editor;
  if (!ed) return;
  const t0 = performance.now();
  const blocks = html ? fromHtml(html, text) : [];
  // Nothing Lexi can paste, such as a picture: the selected text must stay.
  if (blocks.length === 0 && !text) return;
  readDomSelection(ed, core.page);
  core.run(t0, () => {
    if (blocks.length === 0) {
      ed.pasteText(text, t0);
      return;
    }
    const fragment = toFragment(blocks);
    try {
      ed.pasteBlocks(fragment, t0);
    } finally {
      fragment.free();
    }
  });
  showCaret(core);
}

/** Whether something is selected. A caret on a scene break or raw block stands for all of it. */
export function canCopy(core: ViewCore): boolean {
  const ed = core.editor;
  if (!ed) return false;
  const { anchor, head } = selection(ed);
  return !samePosition(anchor, head) || touchesAtomic(core, ed);
}

export function copy(core: ViewCore, e: ClipboardEvent, cut: boolean): void {
  const ed = core.editor;
  if (!ed) return;
  readDomSelection(ed, core.page);
  if (!canCopy(core)) return;
  e.preventDefault();
  // One line per block, so that pasting it back gives the same paragraphs (the
  // webview's own text puts blank lines between them).
  e.clipboardData?.setData("text/plain", ed.selectedText());
  e.clipboardData?.setData("text/html", toHtml(selectedBlocks(ed)));
  if (cut) {
    const { anchor, head } = selection(ed);
    const t0 = performance.now();
    core.run(t0, () => (samePosition(anchor, head) ? ed.deleteForward(t0) : ed.deleteSelection(t0)));
    showCaret(core);
  }
}
