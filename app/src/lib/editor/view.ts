// The editor view for the M1 input spike (M1_PLAN section 3.4).
//
// One editable host element holds the blocks as page elements; the webview does
// line breaking, arrow keys and mouse selection. Every `beforeinput` is cancelled
// and turned into an engine command, using the event's target range; the view
// then redraws the blocks that changed and sets the selection from the engine.
// The engine is the only source of truth.
//
// Composition (input methods, dead keys) cannot be cancelled: the webview edits
// the block freely, and when the composition ends the view applies the difference
// to the engine as one edit and redraws the block.
//
// The native caret is hidden; the view draws its own, with a slow idle flash.

import {
  Editor,
  blocks,
  selection,
  setSelection,
  takeChanges,
  type BlockData,
  type MarkName,
  type Position,
} from "../engine";
import { diffText } from "./diff";
import { chooseCaretBox, paragraphTarget, type CaretBox } from "./navigation";
import { blockElementOf, toDomPoint, toEnginePosition } from "./positions";
import { BLOCK_ATTR, blockId, domText, isAtomic, renderBlock } from "./render";
import type { CaretPlace } from "./timing";

export interface ViewStats {
  blocks: number;
  /** From `beforeinput` to the end of layout in the next frame, in ms. */
  lastInputMs: number | null;
  /** From the text in memory to the document drawn with a usable caret, in ms. */
  openMs: number | null;
  canUndo: boolean;
  canRedo: boolean;
  /** Increases with every change, so listeners know to refresh. */
  revision: number;
}

/** How long the caret stays solid after an edit or move before it starts flashing. */
const CARET_IDLE_MS = 600;

const BACKWARD_DELETES = new Set([
  "deleteContentBackward",
  "deleteWordBackward",
  "deleteSoftLineBackward",
  "deleteHardLineBackward",
]);

export class EditorView {
  private editor: Editor | undefined;
  private readonly elements = new Map<number, HTMLElement>();
  private readonly data = new Map<number, BlockData>();
  /** True from compositionstart until the composition is applied to the engine. */
  private composing = false;
  /** The block the composition writes in. */
  private compositionBlock: number | undefined;
  /** The composition started on a scene break or raw block, which holds no text. */
  private compositionAtomic = false;
  /** The text of the last compositionend. */
  private compositionData = "";
  private finishTimer: ReturnType<typeof setTimeout> | undefined;
  /** The DOM lost a block element; redraw everything at the next change. */
  private rebuildPending = false;
  private idleTimer: ReturnType<typeof setTimeout> | undefined;
  private revision = 0;
  private lastInputMs: number | null = null;
  private openMs: number | null = null;
  /** Which line the caret belongs on at a soft wrap (see `chooseCaretBox`). */
  private caretHint: { upstream: true } | { pointerY: number } | null = null;
  private readonly cleanup: Array<() => void> = [];

  constructor(
    private readonly host: HTMLElement,
    private readonly caret: HTMLElement,
    private readonly onStats: (stats: ViewStats) => void,
  ) {
    this.listen(host, "beforeinput", (e) => this.onBeforeInput(e as InputEvent));
    this.listen(host, "keydown", (e) => this.onKeyDown(e as KeyboardEvent));
    this.listen(host, "mousedown", (e) => (this.caretHint = { pointerY: (e as MouseEvent).clientY }));
    this.listen(host, "compositionstart", () => this.onCompositionStart());
    this.listen(host, "compositionend", (e) => this.onCompositionEnd(e as CompositionEvent));
    this.listen(host, "paste", (e) => this.onPaste(e as ClipboardEvent));
    this.listen(host, "copy", (e) => this.onCopy(e as ClipboardEvent, false));
    this.listen(host, "cut", (e) => this.onCopy(e as ClipboardEvent, true));
    this.listen(host, "drop", (e) => e.preventDefault());
    this.listen(host, "dragstart", (e) => e.preventDefault());
    this.listen(host, "focus", () => this.updateCaret());
    this.listen(host, "blur", () => this.updateCaret());
    this.listen(document, "selectionchange", () => this.onSelectionChange());
    this.listen(window, "resize", () => this.updateCaret());
  }

  /**
   * Opens Markdown as a new document and measures how long until it is usable.
   * If the engine throws, the open document stays as it was.
   */
  load(markdown: string): void {
    const t0 = performance.now();
    const next = Editor.fromMarkdown(markdown);
    clearTimeout(this.finishTimer);
    this.finishTimer = undefined;
    this.composing = false;
    this.compositionBlock = undefined;
    this.host.classList.remove("composing");
    this.editor?.free();
    this.editor = next;
    takeChanges(next);
    this.renderAll();
    this.revision++;
    this.host.focus();
    this.syncDomSelection();
    this.updateCaret();
    this.afterFrame(t0, (ms) => (this.openMs = ms));
  }

  /** Draws every block from the engine, replacing whatever the host holds. */
  private renderAll(): void {
    const ed = this.editor;
    if (!ed) return;
    this.host.replaceChildren();
    this.elements.clear();
    this.data.clear();
    for (const block of blocks(ed)) {
      const el = renderBlock(document, block);
      this.elements.set(block.id, el);
      this.data.set(block.id, block);
      this.host.append(el);
    }
    this.rebuildPending = false;
  }

  /** The document as Markdown, as saving would write it. */
  markdown(): string {
    return this.editor?.markdown() ?? "";
  }

  /** The editable element. */
  get element(): HTMLElement {
    return this.host;
  }

  /** The engine's selection and the composition state, for the input event log. */
  debugState(): string {
    const ed = this.editor;
    if (!ed) return "no document";
    const s = selection(ed);
    const at = (p: Position): string => `${p.block}:${p.offset}`;
    const sel = at(s.anchor) === at(s.head) ? at(s.head) : `${at(s.anchor)}–${at(s.head)}`;
    const text = s.head.block >= 0 ? JSON.stringify(this.data.get(s.head.block)?.text.slice(0, 24) ?? "") : "";
    return `engine ${sel} block ${text}${this.composing ? " composing" : ""}${this.caret.hidden ? " caret hidden" : ""}`;
  }

  /**
   * Puts the caret at the start of the first text block, in the middle of the
   * middle one, or at the end of the last one (for the timing harness).
   */
  placeCaret(where: CaretPlace): void {
    const ed = this.editor;
    if (!ed) return;
    const order = Array.from(this.host.children)
      .filter((c) => c.hasAttribute(BLOCK_ATTR) && !isAtomic(c as HTMLElement))
      .map((c) => blockId(c));
    if (order.length === 0) return;
    const index = where === "start" ? 0 : where === "end" ? order.length - 1 : Math.floor(order.length / 2);
    const block = order[index] as number;
    const text = this.data.get(block)?.text ?? "";
    let offset = where === "start" ? 0 : where === "end" ? text.length : Math.floor(text.length / 2);
    if (isLowSurrogate(text, offset)) offset--;
    const pos = { block, offset };
    setSelection(ed, { anchor: pos, head: pos });
    this.caretHint = null;
    this.host.focus();
    this.syncDomSelection();
    this.updateCaret();
    this.elements.get(block)?.scrollIntoView({ block: "center" });
  }

  destroy(): void {
    for (const stop of this.cleanup) stop();
    clearTimeout(this.idleTimer);
    clearTimeout(this.finishTimer);
    this.editor?.free();
    this.editor = undefined;
  }

  // Input

  private onBeforeInput(e: InputEvent): void {
    const ed = this.editor;
    if (!ed) return;
    // Composition is left to the webview and reconciled when it ends.
    if (e.inputType === "insertCompositionText" || e.inputType === "deleteCompositionText" || e.inputType === "insertFromComposition") {
      // Some setups send no compositionstart: WebKitGTK with Fcitx under WSLg sends
      // only insertFromComposition and compositionend when the text is committed.
      // Start tracking here, before the webview writes, so that compositionend
      // applies the text to the engine.
      if (!this.composing) this.onCompositionStart();
      return;
    }
    if (this.composing) return;
    e.preventDefault();

    const t0 = performance.now();
    const target = e.getTargetRanges()[0];
    const useTarget = (): boolean => {
      if (!target) return false;
      const anchor = toEnginePosition(this.host, target.startContainer, target.startOffset);
      const head = toEnginePosition(this.host, target.endContainer, target.endOffset);
      if (!anchor || !head) return false;
      setSelection(ed, { anchor, head });
      return !target.collapsed;
    };

    this.run(t0, () => {
      const type = e.inputType;
      if (type === "insertText" || type === "insertReplacementText") {
        useTarget();
        ed.insertText(e.data ?? e.dataTransfer?.getData("text/plain") ?? "", t0);
        // The caret follows the text just typed, even where the line wraps after it.
        this.caretHint = { upstream: true };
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

  private onKeyDown(e: KeyboardEvent): void {
    const ed = this.editor;
    if (!ed || this.composing || e.isComposing) return;
    const ctrl = e.ctrlKey || e.metaKey;
    if (e.key === "End" && !ctrl) this.caretHint = { upstream: true };
    else if (!MODIFIER_KEYS.has(e.key) && !(ctrl && e.key.length === 1)) this.caretHint = null;
    if (!ctrl || e.altKey) return;
    const key = e.key.toLowerCase();
    if (key === "arrowup" || key === "arrowdown") {
      e.preventDefault();
      this.moveByParagraph(key === "arrowup" ? "up" : "down", e.shiftKey);
      return;
    }
    const t0 = performance.now();
    const command: Record<string, () => unknown> = {
      z: () => (e.shiftKey ? ed.redo() : ed.undo()),
      y: () => ed.redo(),
      b: () => ed.toggleMark("bold", t0),
      i: () => ed.toggleMark("italic", t0),
      u: () => ed.toggleMark("underline", t0),
    };
    const run = command[key];
    if (!run) return;
    e.preventDefault();
    this.run(t0, run);
  }

  /** Ctrl+Up / Ctrl+Down: WebKitGTK has no paragraph movement, so the view does it. */
  private moveByParagraph(direction: "up" | "down", extend: boolean): void {
    const ed = this.editor;
    if (!ed) return;
    const s = selection(ed);
    const order = Array.from(this.host.children)
      .filter((c) => c.hasAttribute(BLOCK_ATTR))
      .map((c) => blockId(c));
    const target = paragraphTarget(order, s.head, direction, (id) => {
      const el = this.elements.get(id);
      return !el || isAtomic(el) ? 0 : (this.data.get(id)?.text.length ?? 0);
    });
    try {
      setSelection(ed, { anchor: extend ? s.anchor : target, head: target });
    } catch (error) {
      console.warn("lexi: selection not taken", error);
      return;
    }
    this.caretHint = null;
    this.syncDomSelection();
    this.updateCaret();
    const shown = this.caret.hidden ? this.elements.get(target.block) : this.caret;
    shown?.scrollIntoView({ block: "nearest" });
  }

  private onPaste(e: ClipboardEvent): void {
    const ed = this.editor;
    if (!ed) return;
    e.preventDefault();
    const text = e.clipboardData?.getData("text/plain") ?? "";
    const t0 = performance.now();
    this.run(t0, () => ed.pasteText(text, t0));
  }

  private onCopy(e: ClipboardEvent, cut: boolean): void {
    const ed = this.editor;
    const sel = document.getSelection();
    if (!ed || !sel || sel.isCollapsed) return;
    e.preventDefault();
    // The engine's text, one line per block, so that pasting it back gives the
    // same paragraphs (the webview's own text puts blank lines between them).
    e.clipboardData?.setData("text/plain", ed.selectedText());
    if (cut) {
      const t0 = performance.now();
      this.run(t0, () => ed.deleteSelection(t0));
    }
  }

  private onCompositionStart(): void {
    const ed = this.editor;
    if (!ed) return;

    if (this.finishTimer !== undefined) {
      // The last composition ended but is not applied yet: some input methods
      // (Korean) end one syllable and start the next in the same keystroke. In the
      // same block, one reconcile at the end covers both; elsewhere, apply it now.
      clearTimeout(this.finishTimer);
      this.finishTimer = undefined;
      const here = blockElementOf(this.host, document.getSelection()?.focusNode ?? null);
      if (!this.compositionAtomic && here && blockId(here) === this.compositionBlock) return;
      this.finishComposition();
    }

    // Delete a selection through the engine first, so that the composition only
    // writes inside one block instead of deleting across blocks in the DOM.
    const s = selection(ed);
    if (s.anchor.block !== s.head.block || s.anchor.offset !== s.head.offset) {
      const t0 = performance.now();
      this.run(t0, () => ed.deleteSelection(t0));
    }

    const head = selection(ed).head;
    const el = this.elements.get(head.block);
    this.composing = true;
    this.compositionBlock = head.block;
    // On a scene break or raw block the text lands outside every block; it is
    // taken from the compositionend event instead.
    this.compositionAtomic = !el || isAtomic(el);
    this.compositionData = "";
    this.host.classList.add("composing");
    this.updateCaret();
  }

  private onCompositionEnd(e: CompositionEvent): void {
    if (!this.composing && this.editor) {
      // No compositionstart and no composition input before it: the webview has
      // already written. The block the caret is in is compared with the engine's.
      const here = blockElementOf(this.host, document.getSelection()?.focusNode ?? null);
      if (here) {
        this.composing = true;
        this.compositionBlock = blockId(here);
        this.compositionAtomic = isAtomic(here);
      }
    }
    this.compositionData = e.data ?? "";
    // Some webviews send the last input after compositionend: let it land first.
    this.finishTimer = setTimeout(() => this.finishComposition(), 0);
  }

  /** Applies a composition to the engine and redraws what the webview changed. */
  private finishComposition(): void {
    clearTimeout(this.finishTimer);
    this.finishTimer = undefined;
    const ed = this.editor;
    const id = this.compositionBlock;
    const atomic = this.compositionAtomic;
    const data = this.compositionData;
    this.composing = false;
    this.compositionBlock = undefined;
    this.compositionAtomic = false;
    this.compositionData = "";
    this.host.classList.remove("composing");
    if (!ed || id === undefined) return;

    const t0 = performance.now();
    this.run(t0, () => {
      const el = this.elements.get(id);
      const before = this.data.get(id);
      const neighbours = el ? [el.previousElementSibling, el.nextElementSibling] : [];
      this.removeStrayNodes();
      if (atomic || !el || !before || !el.isConnected) {
        // Typing on a scene break adds a paragraph after it, as for any key.
        if (data) ed.insertText(data, t0);
      } else {
        const change = diffText(before.text, domText(el));
        if (change) {
          setSelection(ed, {
            anchor: { block: id, offset: change.start },
            head: { block: id, offset: change.endOld },
          });
          if (change.text) ed.insertText(change.text, t0);
          else ed.deleteSelection(t0);
        }
        // Redraw the block either way: the webview's DOM edits are discarded.
        this.redraw(id);
      }
      // A webview may have written next door, for example at the end of the block
      // before a scene break.
      for (const n of neighbours) {
        if (n instanceof HTMLElement && n.hasAttribute(BLOCK_ATTR)) this.redrawIfChanged(blockId(n));
      }
      for (const other of this.elements.values()) {
        if (!other.isConnected) {
          this.rebuildPending = true;
          break;
        }
      }
    });
  }

  /** Removes nodes the webview put in the host outside the blocks drawn by the view. */
  private removeStrayNodes(): void {
    for (const child of Array.from(this.host.childNodes)) {
      const own =
        child instanceof HTMLElement && child.hasAttribute(BLOCK_ATTR) && this.elements.get(blockId(child)) === child;
      if (!own) child.remove();
    }
  }

  /** Redraws a text block whose DOM text no longer matches the engine's. */
  private redrawIfChanged(id: number): void {
    const el = this.elements.get(id);
    const block = this.data.get(id);
    if (el && block && !isAtomic(el) && domText(el) !== block.text) this.redraw(id);
  }

  private onSelectionChange(): void {
    const ed = this.editor;
    if (!ed || this.composing) return;
    const sel = document.getSelection();
    if (!sel || !sel.anchorNode || !sel.focusNode) return;
    if (!this.host.contains(sel.anchorNode) || !this.host.contains(sel.focusNode)) return;
    const anchor = toEnginePosition(this.host, sel.anchorNode, sel.anchorOffset);
    const head = toEnginePosition(this.host, sel.focusNode, sel.focusOffset);
    if (anchor && head) {
      try {
        setSelection(ed, { anchor, head });
      } catch (error) {
        console.warn("lexi: selection not taken", error);
      }
    }
    this.updateCaret();
  }

  // Applying changes

  /** Runs an engine command, then redraws and measures. */
  private run(t0: number, command: () => unknown): void {
    try {
      command();
    } catch (error) {
      console.error("lexi: command failed", error);
    }
    this.applyChanges();
    this.syncDomSelection();
    this.updateCaret();
    this.afterFrame(t0, (ms) => (this.lastInputMs = ms));
  }

  private applyChanges(): void {
    const ed = this.editor;
    if (!ed) return;
    const changes = takeChanges(ed);
    if (this.rebuildPending) {
      this.renderAll();
      this.revision++;
      return;
    }
    for (const id of changes.removed) {
      this.elements.get(id)?.remove();
      this.elements.delete(id);
      this.data.delete(id);
    }
    for (const block of changes.updated) {
      const el = renderBlock(document, block);
      this.elements.get(block.id)?.replaceWith(el);
      this.elements.set(block.id, el);
      this.data.set(block.id, block);
    }
    if (changes.order) {
      let prev: Element | null = null;
      for (const id of changes.order) {
        const el = this.elements.get(id);
        if (!el) continue;
        const wanted: ChildNode | null = prev ? prev.nextSibling : this.host.firstChild;
        if (wanted !== el) this.host.insertBefore(el, wanted);
        prev = el;
      }
    }
    this.revision++;
  }

  /** Redraws one block from the engine's data (after a composition). */
  private redraw(id: number): void {
    const block = this.data.get(id);
    const old = this.elements.get(id);
    if (!block || !old) return;
    const el = renderBlock(document, block);
    old.replaceWith(el);
    this.elements.set(id, el);
  }

  private domPoint(pos: Position) {
    const el = this.elements.get(pos.block);
    return el ? toDomPoint(this.host, el, pos.offset) : null;
  }

  /** Sets the webview's selection from the engine's. */
  private syncDomSelection(): void {
    const ed = this.editor;
    const sel = document.getSelection();
    if (!ed || !sel) return;
    const s = selection(ed);
    const anchor = this.domPoint(s.anchor);
    const head = this.domPoint(s.head);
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

  // The caret

  private updateCaret(): void {
    const ed = this.editor;
    for (const el of this.host.querySelectorAll(".caret-on")) el.classList.remove("caret-on");
    const focused = document.activeElement === this.host;
    const s = ed ? selection(ed) : undefined;
    const collapsed = s && s.anchor.block === s.head.block && s.anchor.offset === s.head.offset;
    if (!ed || !s || !focused || !collapsed || this.composing) {
      this.caret.hidden = true;
      this.emitStats();
      return;
    }
    const el = this.elements.get(s.head.block);
    if (!el) return;
    if (isAtomic(el)) {
      // The caret on a scene break or raw block stands for the whole block.
      el.classList.add("caret-on");
      this.caret.hidden = true;
      this.emitStats();
      return;
    }

    const rect = this.caretRect(el, s.head);
    // The caret is positioned in its parent (the frame around the page).
    const frame = (this.caret.parentElement ?? this.host).getBoundingClientRect();
    this.caret.hidden = false;
    this.caret.style.left = `${rect.left - frame.left}px`;
    this.caret.style.top = `${rect.top - frame.top}px`;
    this.caret.style.height = `${rect.height}px`;

    // Solid while the user works; a slow flash once idle.
    this.caret.classList.remove("idle");
    clearTimeout(this.idleTimer);
    this.idleTimer = setTimeout(() => this.caret.classList.add("idle"), CARET_IDLE_MS);
    this.emitStats();
  }

  /** Where to draw the caret for a position in a text block. */
  private caretRect(el: HTMLElement, pos: Position): CaretBox {
    // From the characters on either side; a line break counts as no character.
    const text = this.data.get(pos.block)?.text ?? domText(el);
    const o = pos.offset;
    let before: DOMRect | null = null;
    let after: DOMRect | null = null;
    if (o > 0 && text[o - 1] !== "\n") {
      const start = o >= 2 && isLowSurrogate(text, o - 1) ? o - 2 : o - 1;
      before = this.charRect(el, start, o, "last");
    }
    if (o < text.length && text[o] !== "\n") {
      const end = isLowSurrogate(text, o + 1) ? o + 2 : o + 1;
      after = this.charRect(el, o, end, "first");
    }
    const chosen = chooseCaretBox(before, after, this.caretHint);
    if (chosen) return chosen;

    // No character on this line: an empty block, or an empty line after a break.
    const style = getComputedStyle(el);
    const line = parseFloat(style.lineHeight) || parseFloat(style.fontSize) * 1.5;
    const placeholder = el.querySelector("br[data-placeholder]");
    if (placeholder && o === text.length) {
      // The placeholder holds the last line of a block that ends in a break.
      const box = placeholder.getBoundingClientRect();
      return { left: box.left, top: box.top, height: line };
    }
    if (o > 0 && text[o - 1] === "\n") {
      // Between two breaks: the line below the break before the caret. (A collapsed
      // range here reports the line above in WebKit and Blink.)
      const br = this.charRect(el, o - 1, o, "last");
      if (br) return { left: lineStart(el, style), top: br.top + line, height: br.height };
    } else {
      const point = toDomPoint(this.host, el, pos.offset);
      const range = document.createRange();
      range.setStart(point.node, point.offset);
      range.collapse(true);
      const rects = range.getClientRects();
      const r = rects[rects.length - 1] ?? range.getBoundingClientRect();
      if (r && r.height > 0) return { left: r.left, top: r.top, height: r.height };
    }

    // Nothing measurable: the block's first line.
    const box = el.getBoundingClientRect();
    return {
      left: lineStart(el, style),
      top: box.top + parseFloat(style.paddingTop || "0"),
      height: line,
    };
  }

  /** The rectangle of the characters `start..end` of a block (one text node). */
  private charRect(el: HTMLElement, start: number, end: number, which: "first" | "last"): DOMRect | null {
    const point = toDomPoint(this.host, el, start);
    if (point.node.nodeType !== Node.TEXT_NODE) return null;
    const node = point.node as Text;
    const range = document.createRange();
    range.setStart(node, point.offset);
    range.setEnd(node, Math.min(point.offset + (end - start), node.length));
    const rects = range.getClientRects();
    const r = which === "first" ? rects[0] : rects[rects.length - 1];
    return r && r.height > 0 ? r : null;
  }

  // Statistics

  private afterFrame(t0: number, record: (ms: number) => void): void {
    requestAnimationFrame(() => {
      // Reading layout here forces it, so the time includes it.
      void this.host.offsetHeight;
      record(performance.now() - t0);
      this.emitStats();
    });
  }

  private emitStats(): void {
    const ed = this.editor;
    this.onStats({
      blocks: this.elements.size,
      lastInputMs: this.lastInputMs,
      openMs: this.openMs,
      canUndo: ed?.canUndo() ?? false,
      canRedo: ed?.canRedo() ?? false,
      revision: this.revision,
    });
  }

  private listen(target: EventTarget, type: string, handler: (e: Event) => void): void {
    target.addEventListener(type, handler);
    this.cleanup.push(() => target.removeEventListener(type, handler));
  }
}

const MODIFIER_KEYS = new Set(["Shift", "Control", "Alt", "Meta", "AltGraph", "CapsLock"]);

/** Where an empty line of the block starts, from its alignment. */
function lineStart(el: HTMLElement, style: CSSStyleDeclaration): number {
  const box = el.getBoundingClientRect();
  const left = box.left + (parseFloat(style.borderLeftWidth) || 0) + (parseFloat(style.paddingLeft) || 0);
  const right = box.right - (parseFloat(style.borderRightWidth) || 0) - (parseFloat(style.paddingRight) || 0);
  switch (style.textAlign) {
    case "center":
      return (left + right) / 2;
    case "right":
    case "end":
      return right;
    default:
      return left;
  }
}

function isLowSurrogate(text: string, i: number): boolean {
  const c = text.charCodeAt(i);
  return c >= 0xdc00 && c <= 0xdfff;
}

const FORMAT_MARKS: Record<string, MarkName> = {
  formatBold: "bold",
  formatItalic: "italic",
  formatUnderline: "underline",
  formatStrikeThrough: "strikethrough",
};
