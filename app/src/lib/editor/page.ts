// Draws the document: one page element per block, kept in step with the engine.

import { blocks, takeChanges, type BlockData, type Changes, type Editor, type Position } from "../engine";
import type { Span } from "./marking";
import { toDomPoint, type DomPoint } from "./positions";
import { BLOCK_ATTR, blockId, domText, isAtomic, LINK_ATTR, markLinks, NO_TROUBLES, renderBlock, type LinkTroubles } from "./render";

/** The elements of a document that is not shown. */
export interface Drawing {
  nodes: readonly ChildNode[];
  elements: Map<number, HTMLElement>;
  data: Map<number, BlockData>;
  rebuildPending: boolean;
}

/** Whether two elements for a block differ at most in their style. */
function isSameText(old: HTMLElement, el: HTMLElement): boolean {
  return old.tagName === el.tagName && old.textContent === el.textContent && old.innerHTML === el.innerHTML;
}

export class Page {
  private elements = new Map<number, HTMLElement>();
  private data = new Map<number, BlockData>();
  /** The DOM lost a block element; redraw everything at the next change. */
  private rebuildPending = false;
  private troubles = NO_TROUBLES;
  /** The mouse was pressed in the page since the view last set the selection. */
  pressed = false;

  constructor(readonly host: HTMLElement) {}

  /** The number of blocks drawn. */
  get size(): number {
    return this.elements.size;
  }

  element(id: number): HTMLElement | undefined {
    return this.elements.get(id);
  }

  /** The engine's data for a block, as last drawn. */
  block(id: number): BlockData | undefined {
    return this.data.get(id);
  }

  /** Block elements in document order. */
  blockElements(): HTMLElement[] {
    return Array.from(this.host.children).filter((c): c is HTMLElement => c.hasAttribute(BLOCK_ATTR));
  }

  /** The blocks in document order, by id. */
  ids(): number[] {
    return this.blockElements().map(blockId);
  }

  /** The blocks that show between two heights on the screen, by id. */
  blocksBetween(top: number, bottom: number): number[] {
    const found: number[] = [];
    let el: Element | null | undefined = this.blockAt(top);
    for (; el && el.getBoundingClientRect().top < bottom; el = el.nextElementSibling) {
      if (el.hasAttribute(BLOCK_ATTR)) found.push(blockId(el));
    }
    return found;
  }

  /** A part of a block's text as a DOM range, or null if the block does not have it. */
  range(id: number, [start, end]: Span): Range | null {
    const el = this.elements.get(id);
    if (!el || isAtomic(el)) return null;
    const [from, to] = [toDomPoint(this.host, el, start), toDomPoint(this.host, el, end)];
    const range = document.createRange();
    range.setStart(from.node, from.offset);
    range.setEnd(to.node, to.offset);
    return range;
  }

  /** The first block that reaches below `y` on the screen. */
  blockAt(y: number): HTMLElement | undefined {
    const all = this.blockElements();
    let low = 0;
    let high = all.length;
    while (low < high) {
      const mid = (low + high) >> 1;
      if ((all[mid] as HTMLElement).getBoundingClientRect().bottom > y) high = mid;
      else low = mid + 1;
    }
    return all[low];
  }

  /** Whether a position is on a scene break or raw block, and so stands for all of it. */
  isAtomicAt(pos: Position): boolean {
    const el = this.elements.get(pos.block);
    return el !== undefined && isAtomic(el);
  }

  /**
   * Whether the webview can show a caret on a scene break or raw block: it needs text
   * right before it. Where two of them meet, or at the start of the page, WebKitGTK
   * passes on no typing.
   */
  hasPlaceFor(id: number): boolean {
    const before = this.elements.get(id)?.previousElementSibling;
    return !!before && before.hasAttribute(BLOCK_ATTR) && !isAtomic(before);
  }

  /** The position after the last character of a block; on an atomic block its only one. */
  endOf(id: number): Position {
    const at = { block: id, offset: 0 };
    return this.isAtomicAt(at) ? at : { block: id, offset: this.data.get(id)?.text.length ?? 0 };
  }

  /**
   * The DOM point of an engine position, or null if its block is not drawn. `after`
   * is for the end of a selection: it goes after an atomic block, not before it.
   */
  domPoint(pos: Position, after = false): DomPoint | null {
    const el = this.elements.get(pos.block);
    return el ? toDomPoint(this.host, el, pos.offset, after) : null;
  }

  /** The two ends of a selection in document order. */
  inOrder(a: Position, b: Position): [Position, Position] {
    if (a.block === b.block) return a.offset <= b.offset ? [a, b] : [b, a];
    const [first, second] = [this.elements.get(a.block), this.elements.get(b.block)];
    const follows = first && second && first.compareDocumentPosition(second) & Node.DOCUMENT_POSITION_FOLLOWING;
    return follows ? [a, b] : [b, a];
  }

  /** What the links to files say, each once. */
  linkTargets(): string[] {
    const links = this.host.querySelectorAll(`.link:not(.web)[${LINK_ATTR}]`);
    return [...new Set(Array.from(links, (link) => link.getAttribute(LINK_ATTR) ?? ""))];
  }

  /** Lets the links show which of them lead nowhere. */
  setTroubles(troubles: LinkTroubles): void {
    this.troubles = troubles;
    markLinks(this.host, troubles);
  }

  private render(block: BlockData): HTMLElement {
    const el = renderBlock(document, block);
    if (this.troubles.size > 0) markLinks(el, this.troubles);
    return el;
  }

  /** Draws every block from the engine, replacing whatever the host holds. */
  renderAll(ed: Editor): void {
    this.host.replaceChildren();
    this.elements.clear();
    this.data.clear();
    for (const block of blocks(ed)) {
      const el = this.render(block);
      this.elements.set(block.id, el);
      this.data.set(block.id, block);
      this.host.append(el);
    }
    this.rebuildPending = false;
  }

  /** Empties the host, and gives what was in it to show again later. */
  detach(): Drawing {
    const { elements, data, rebuildPending } = this;
    const nodes = Array.from(this.host.childNodes);
    this.host.replaceChildren();
    this.elements = new Map();
    this.data = new Map();
    this.rebuildPending = false;
    this.troubles = NO_TROUBLES;
    return { nodes, elements, data, rebuildPending };
  }

  /** Shows a document again. It has not changed meanwhile, so the engine is not asked. */
  attach(drawing: Drawing): void {
    this.host.replaceChildren(...drawing.nodes);
    this.elements = drawing.elements;
    this.data = drawing.data;
    this.rebuildPending = drawing.rebuildPending;
  }

  /** Redraws the blocks the engine changed since the last call. */
  applyChanges(ed: Editor): Changes {
    const changes = takeChanges(ed);
    if (this.rebuildPending) {
      this.renderAll(ed);
      return changes;
    }
    for (const id of changes.removed) {
      this.elements.get(id)?.remove();
      this.elements.delete(id);
      this.data.delete(id);
    }
    for (const block of changes.updated) {
      const el = this.render(block);
      const old = this.elements.get(block.id);
      this.data.set(block.id, block);
      if (old && isSameText(old, el)) {
        // Only the format changed. A click that is on its way keeps its place in the text.
        old.style.cssText = el.style.cssText;
        continue;
      }
      old?.replaceWith(el);
      this.elements.set(block.id, el);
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
    return changes;
  }

  /** Redraws one block from the engine's data (after a composition). */
  redraw(id: number): void {
    const block = this.data.get(id);
    const old = this.elements.get(id);
    if (!block || !old) return;
    const el = this.render(block);
    old.replaceWith(el);
    this.elements.set(id, el);
  }

  /** Redraws a text block whose DOM text no longer matches the engine's. */
  redrawIfChanged(id: number): void {
    const el = this.elements.get(id);
    const block = this.data.get(id);
    if (el && block && !isAtomic(el) && domText(el) !== block.text) this.redraw(id);
  }

  /** Removes nodes the webview put in the host outside the blocks drawn here. */
  removeStrayNodes(): void {
    for (const child of Array.from(this.host.childNodes)) {
      const own =
        child instanceof HTMLElement && child.hasAttribute(BLOCK_ATTR) && this.elements.get(blockId(child)) === child;
      if (!own) child.remove();
    }
  }

  /** Plans a full redraw at the next change if the webview removed a block element. */
  checkForLostBlocks(): void {
    for (const el of this.elements.values()) {
      if (!el.isConnected) {
        this.rebuildPending = true;
        return;
      }
    }
  }
}
