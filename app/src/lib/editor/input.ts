// Input: every `beforeinput` is cancelled and turned into an engine command, using
// the event's target range (ADR-0011).

import { setSelection, type MarkName } from "../engine";
import type { Composition } from "./composition";
import type { ViewCore } from "./core";
import { toEnginePosition } from "./positions";
import { moveByParagraph } from "./selection";

const BACKWARD_DELETES = new Set([
  "deleteContentBackward",
  "deleteWordBackward",
  "deleteSoftLineBackward",
  "deleteHardLineBackward",
]);

const MODIFIER_KEYS = new Set(["Shift", "Control", "Alt", "Meta", "AltGraph", "CapsLock"]);

const FORMAT_MARKS: Record<string, MarkName> = {
  formatBold: "bold",
  formatItalic: "italic",
  formatUnderline: "underline",
  formatStrikeThrough: "strikethrough",
};

export function beforeInput(core: ViewCore, composition: Composition, e: InputEvent): void {
  const ed = core.editor;
  if (!ed) return;
  // Composition is left to the webview and reconciled when it ends.
  if (e.inputType === "insertCompositionText" || e.inputType === "deleteCompositionText" || e.inputType === "insertFromComposition") {
    // Some setups send no compositionstart: WebKitGTK with Fcitx under WSLg sends
    // only insertFromComposition and compositionend when the text is committed.
    // Start tracking here, before the webview writes, so that compositionend
    // applies the text to the engine.
    if (!composition.active) composition.start();
    return;
  }
  if (composition.active) return;
  e.preventDefault();

  const t0 = performance.now();
  const target = e.getTargetRanges()[0];
  const useTarget = (): boolean => {
    if (!target) return false;
    const anchor = toEnginePosition(core.host, target.startContainer, target.startOffset);
    const head = toEnginePosition(core.host, target.endContainer, target.endOffset);
    if (!anchor || !head) return false;
    setSelection(ed, { anchor, head });
    return !target.collapsed;
  };

  core.run(t0, () => {
    const type = e.inputType;
    if (type === "insertText" || type === "insertReplacementText") {
      useTarget();
      ed.insertText(e.data ?? e.dataTransfer?.getData("text/plain") ?? "", t0);
      // The caret follows the text just typed, even where the line wraps after it.
      core.caret.hint = { upstream: true };
    } else if (type === "insertParagraph") {
      useTarget();
      ed.splitBlock(t0);
    } else if (type === "insertLineBreak") {
      useTarget();
      ed.insertLineBreak(t0);
    } else if (type === "insertFromPaste" || type === "insertFromDrop") {
      useTarget();
      ed.pasteText(e.dataTransfer?.getData("text/plain") ?? "", t0);
    } else if (type.startsWith("delete")) {
      // The target range is what the webview would delete: a whole grapheme, a
      // word, or the selection. Without one, fall back to the engine.
      if (useTarget()) ed.deleteSelection(t0);
      else if (BACKWARD_DELETES.has(type)) ed.deleteBackward(t0);
      else ed.deleteForward(t0);
    } else if (type === "historyUndo") {
      ed.undo();
    } else if (type === "historyRedo") {
      ed.redo();
    } else if (type.startsWith("format")) {
      const mark = FORMAT_MARKS[type];
      if (mark) ed.toggleMark(mark, t0);
    }
    // Anything else is cancelled and ignored.
  });
}

/**
 * Keys that only move the caret. Shortcuts are in the command table (commands.ts),
 * which the window handles after this.
 */
export function keyDown(core: ViewCore, composition: Composition, e: KeyboardEvent): void {
  if (!core.editor || composition.active || e.isComposing) return;
  const ctrl = e.ctrlKey || e.metaKey;
  if (e.key === "End" && !ctrl) core.caret.hint = { upstream: true };
  else if (!MODIFIER_KEYS.has(e.key) && !(ctrl && e.key.length === 1)) core.caret.hint = null;
  if (!ctrl || e.altKey) return;
  if (e.key === "ArrowUp" || e.key === "ArrowDown") {
    e.preventDefault();
    moveByParagraph(core, e.key === "ArrowUp" ? "up" : "down", e.shiftKey);
  }
}
