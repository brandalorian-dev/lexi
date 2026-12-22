// Input: every `beforeinput` is cancelled and turned into an engine command, using
// the event's target range (ADR-0011).

import { selection, setSelection, type Editor, type MarkName } from "../engine";
import { atomicKey, makeRoomToCompose, touchesAtomic } from "./atomic";
import type { Composition } from "./composition";
import type { ViewCore } from "./core";
import { toEngineRange } from "./positions";
import { BLOCK_ATTR, blockId, isAtomic } from "./render";
import { moveByParagraph, readDomSelection, samePosition } from "./selection";

const BACKWARD_DELETES = new Set([
  "deleteContentBackward",
  "deleteWordBackward",
  "deleteSoftLineBackward",
  "deleteHardLineBackward",
]);

const FORWARD_DELETES = new Set([
  "deleteContentForward",
  "deleteWordForward",
  "deleteSoftLineForward",
  "deleteHardLineForward",
]);

const MODIFIER_KEYS = new Set(["Shift", "Control", "Alt", "Meta", "AltGraph", "CapsLock"]);

/** The keyCode of a key press that an input method has taken. */
const INPUT_METHOD_KEY = 229;

/** What webviews call a key that an input method has taken, if not by its character. */
const COMPOSING_KEYS = new Set(["Process", "Unidentified"]);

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
    readDomSelection(ed, core.page);
    // The webview's range may leave out a scene break or raw block at its ends.
    if (touchesAtomic(core, ed)) return !samePosition(selection(ed).anchor, selection(ed).head);
    const ends =
      target &&
      toEngineRange(
        core.host,
        { node: target.startContainer, offset: target.startOffset },
        { node: target.endContainer, offset: target.endOffset },
      );
    if (!ends) return false;
    setSelection(ed, { anchor: ends[0], head: ends[1] });
    return !samePosition(ends[0], ends[1]);
  };

  core.run(t0, () => {
    const type = e.inputType;
    if (type === "insertText" || type === "insertReplacementText") {
      useTarget();
      const text = e.data ?? e.dataTransfer?.getData("text/plain") ?? "";
      if (type === "insertText") core.type(text, t0);
      else ed.insertText(text, t0);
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
    } else if (BACKWARD_DELETES.has(type) && atBlockStart(core, ed)) {
      // The webview would join the block with the one before it. The engine first
      // makes a heading or quote a paragraph.
      ed.deleteBackward(t0);
    } else if (FORWARD_DELETES.has(type) && atAtomic(core, ed)) {
      // The webview's range may run on into the text after the scene break or raw block.
      ed.deleteForward(t0);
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

/** Whether the caret, with nothing selected, is at the start of a block. */
function atBlockStart(core: ViewCore, ed: Editor): boolean {
  // The page is asked: its last move may not have reached the engine yet.
  readDomSelection(ed, core.page);
  const { anchor, head } = selection(ed);
  return head.offset === 0 && anchor.offset === 0 && anchor.block === head.block;
}

/** Whether the caret, with nothing selected, is at the end of the text before a scene break or raw block. */
function atAtomic(core: ViewCore, ed: Editor): boolean {
  readDomSelection(ed, core.page);
  const { anchor, head } = selection(ed);
  const next = core.page.element(head.block)?.nextElementSibling;
  return samePosition(anchor, head) && samePosition(head, core.page.endOf(head.block)) && !!next && isAtomic(next);
}

/** Whether the caret is at the very start of the document. */
function atPageStart(core: ViewCore, ed: Editor): boolean {
  const first = core.host.querySelector(`[${BLOCK_ATTR}]`);
  return atBlockStart(core, ed) && first !== null && blockId(first) === selection(ed).head.block;
}

/**
 * Keys that `beforeinput` does not cover: those that only move the caret, Backspace
 * at the start of the document, and Tab, which does nothing, as indent comes from
 * the file's style (M2_PLAN section 3.3). Shortcuts are in the command table (commands.ts),
 * which the window handles after this.
 */
export function keyDown(core: ViewCore, composition: Composition, e: KeyboardEvent): void {
  const ed = core.editor;
  if (!ed || composition.active || e.isComposing) return;
  const ctrl = e.ctrlKey || e.metaKey;
  // WebKitGTK names the key "Unidentified" with Shift. An input method may use Tab
  // to choose a candidate.
  if ((e.key === "Tab" || e.code === "Tab") && e.keyCode !== INPUT_METHOD_KEY) {
    e.preventDefault();
    return;
  }
  if (e.key === "Backspace" && !e.altKey && e.keyCode !== INPUT_METHOD_KEY && atPageStart(core, ed)) {
    // The webview sends no `beforeinput` here, as it has nothing to delete. The
    // engine makes a heading or quote a paragraph.
    e.preventDefault();
    // A key held down stops here: once an empty paragraph is gone, the next press would
    // delete the scene break or raw block after it.
    const next = core.page.element(selection(ed).head.block)?.nextElementSibling;
    if (e.repeat && next && isAtomic(next)) return;
    const t0 = performance.now();
    core.run(t0, () => ed.deleteBackward(t0));
    return;
  }
  const taken = e.keyCode === INPUT_METHOD_KEY;
  if (e.key === "Dead" || (taken && (e.key.length === 1 || COMPOSING_KEYS.has(e.key)))) {
    makeRoomToCompose(core, ed);
  } else if (!taken && atomicKey(core, ed, e)) {
    e.preventDefault();
    return;
  }
  // After atomicKey, which must know the line the caret is drawn on.
  if (e.key === "End" && !ctrl) core.caret.hint = { upstream: true };
  else if (!MODIFIER_KEYS.has(e.key) && !(ctrl && e.key.length === 1)) core.caret.hint = null;
  if (!ctrl || e.altKey) return;
  if (e.key === "ArrowUp" || e.key === "ArrowDown") {
    e.preventDefault();
    moveByParagraph(core, e.key === "ArrowUp" ? "up" : "down", e.shiftKey);
  }
}
