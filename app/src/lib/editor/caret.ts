// Draws the caret. The native one is hidden; this one flashes slowly once idle.

import { selection, type Editor, type Position } from "../engine";
import { chooseCaretBox, type CaretBox } from "./navigation";
import type { Page } from "./page";
import { toDomPoint } from "./positions";
import { domText, isAtomic, isLowSurrogate } from "./render";

/** How long the caret stays solid after an edit or move before it starts flashing. */
const IDLE_MS = 600;

/** Which line the caret belongs on at a soft wrap (see `chooseCaretBox`). */
export type CaretHint = { upstream: true } | { pointerY: number } | null;

export class Caret {
  hint: CaretHint = null;
  /** Where Up and Down aim after a block without lines, as an x on the screen. */
  column: number | null = null;
  private idleTimer: ReturnType<typeof setTimeout> | undefined;

  constructor(
    private readonly host: HTMLElement,
    readonly element: HTMLElement,
    private readonly page: Page,
  ) {}

  get hidden(): boolean {
    return Boolean(this.element.hidden);
  }

  destroy(): void {
    clearTimeout(this.idleTimer);
  }

  /** Draws the caret at the engine's selection, or hides it. */
  update(ed: Editor | undefined, composing: boolean): void {
    for (const el of this.host.querySelectorAll(".caret-on, .selected")) el.classList.remove("caret-on", "selected");
    const focused = document.activeElement === this.host;
    const s = ed ? selection(ed) : undefined;
    const collapsed = s && s.anchor.block === s.head.block && s.anchor.offset === s.head.offset;
    if (s && !collapsed) this.markSelected(s.anchor, s.head);
    if (!ed || !s || !focused || !collapsed || composing) {
      this.element.hidden = true;
      return;
    }
    const el = this.page.element(s.head.block);
    if (!el) return;
    if (isAtomic(el)) {
      // The caret on a scene break or raw block stands for the whole block.
      el.classList.add("caret-on");
      this.element.hidden = true;
      return;
    }

    const rect = this.boxAt(el, s.head);
    // The caret is positioned in its parent (the frame around the page).
    const frame = (this.element.parentElement ?? this.host).getBoundingClientRect();
    this.element.hidden = false;
    this.element.style.left = `${rect.left - frame.left}px`;
    this.element.style.top = `${rect.top - frame.top}px`;
    this.element.style.height = `${rect.height}px`;

    // Solid while the user works; a slow flash once idle.
    this.element.classList.remove("idle");
    clearTimeout(this.idleTimer);
    this.idleTimer = setTimeout(() => this.element.classList.add("idle"), IDLE_MS);
  }

  /** Marks the scene breaks and raw blocks in the selection: the webview may not. */
  private markSelected(anchor: Position, head: Position): void {
    const [from, to] = this.page.inOrder(anchor, head).map((p) => this.page.element(p.block));
    if (!from || !to) return;
    const isBefore = (a: Element, b: Element): boolean =>
      a === b || Boolean(a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING);
    for (const el of this.host.querySelectorAll("[data-atomic]")) {
      if (isBefore(from, el) && isBefore(el, to)) el.classList.add("selected");
    }
  }

  /** Where the caret is drawn for a position in a text block. */
  boxAt(el: HTMLElement, pos: Position): CaretBox {
    // From the characters on either side; a line break counts as no character.
    const text = this.page.block(pos.block)?.text ?? domText(el);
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
    const chosen = chooseCaretBox(before, after, this.hint);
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
      left: lineStart(el, style, true),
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
    const all = Array.from(range.getClientRects());
    // At the start of a line WebKit also gives a box without width at the end of the
    // line above.
    const wide = all.filter((r) => r.width > 0);
    const rects = wide.length > 0 ? wide : all;
    const r = which === "first" ? rects[0] : rects[rects.length - 1];
    return r && r.height > 0 ? r : null;
  }
}

/** Where an empty line of the block starts, from its alignment and first-line indent. */
function lineStart(el: HTMLElement, style: CSSStyleDeclaration, isFirst = false): number {
  const box = el.getBoundingClientRect();
  const left = box.left + (parseFloat(style.borderLeftWidth) || 0) + (parseFloat(style.paddingLeft) || 0);
  const right = box.right - (parseFloat(style.borderRightWidth) || 0) - (parseFloat(style.paddingRight) || 0);
  const indent = isFirst ? parseFloat(style.textIndent) || 0 : 0;
  switch (style.textAlign) {
    case "center":
      return (left + indent + right) / 2;
    case "right":
    case "end":
      return right;
    default:
      return left + indent;
  }
}
