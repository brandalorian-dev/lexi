// Maps between DOM points (node + offset) and engine positions (block id + UTF-16
// offset in the block's text).

import type { Position } from "../engine";
import { BLOCK_ATTR, blockId, domText, isAtomic } from "./render";

export interface DomPoint {
  node: Node;
  offset: number;
}

/** The block element containing `node`, if it is inside one within `host`. */
export function blockElementOf(host: Element, node: Node | null): HTMLElement | null {
  for (let n = node; n && n !== host; n = n.parentNode) {
    if (n.nodeType === Node.ELEMENT_NODE && (n as Element).hasAttribute(BLOCK_ATTR)) {
      return n as HTMLElement;
    }
  }
  return null;
}

function blockElements(host: Element): HTMLElement[] {
  return Array.from(host.children).filter((c): c is HTMLElement => c.hasAttribute(BLOCK_ATTR));
}

/** The UTF-16 length of the text in `el` that comes before `target`. */
function textBefore(el: Element, target: Node): number {
  let sum = 0;
  const walker = el.ownerDocument.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    if (n === target || target.contains(n)) break;
    if (!(n.compareDocumentPosition(target) & Node.DOCUMENT_POSITION_FOLLOWING)) break;
    sum += n.nodeValue?.length ?? 0;
  }
  return sum;
}

function endPosition(el: HTMLElement): Position {
  return { block: blockId(el), offset: isAtomic(el) ? 0 : domText(el).length };
}

/** The engine position of a DOM point, or null if it is outside the blocks. */
export function toEnginePosition(host: Element, node: Node, offset: number): Position | null {
  if (node === host) {
    // Between blocks: the start of the block after the point, else the end of the last.
    const children = Array.from(host.childNodes);
    const after = children.slice(offset).find((c) => c.nodeType === Node.ELEMENT_NODE && (c as Element).hasAttribute(BLOCK_ATTR));
    if (after) return { block: blockId(after as Element), offset: 0 };
    const all = blockElements(host);
    const last = all[all.length - 1];
    return last ? endPosition(last) : null;
  }
  const el = blockElementOf(host, node);
  if (!el) return null;
  const id = blockId(el);
  if (isAtomic(el)) return { block: id, offset: 0 };
  if (node.nodeType === Node.TEXT_NODE) return { block: id, offset: textBefore(el, node) + offset };
  const child = node.childNodes[offset];
  if (child) return { block: id, offset: textBefore(el, child) };
  // After the last child of `node`: everything up to the end of `node`.
  return { block: id, offset: textBefore(el, node) + (node.textContent?.length ?? 0) };
}

/**
 * The engine positions of a DOM range, start first, or null if it is not in the blocks.
 *
 * A selection that ends on an atomic block includes it. A range that stops just before
 * one (a triple click on the paragraph above does) must therefore end in the block
 * before, and one that stops just after it, on it.
 */
export function toEngineRange(host: Element, start: DomPoint, end: DomPoint): [Position, Position] | null {
  const from = toEnginePosition(host, start.node, start.offset);
  const to = toEnginePosition(host, end.node, end.offset);
  if (!from || !to) return null;
  let previous: Element | null;
  if (end.node === host) {
    previous = end.offset > 0 ? (host.childNodes[end.offset - 1] as Element) : null;
    if (previous && isBlock(previous) && isAtomic(previous)) return [from, endPosition(previous)];
  } else {
    const el = blockElementOf(host, end.node);
    const atStart = end.offset === 0 && (end.node === el || end.node === el?.firstChild);
    previous = atStart ? el.previousElementSibling : null;
  }
  const el = host.querySelector(`:scope > [${BLOCK_ATTR}="${to.block}"]`);
  if (from.block === to.block || !el || !isAtomic(el) || !previous || !isBlock(previous)) return [from, to];
  return [from, endPosition(previous)];
}

function isBlock(el: Element): el is HTMLElement {
  return el.nodeType === Node.ELEMENT_NODE && el.hasAttribute(BLOCK_ATTR);
}

/**
 * The DOM point of an engine position. At a boundary between two text nodes it
 * chooses the start of the later one. Atomic blocks map to the point before them, or
 * the one `after` them, for a selection that ends there and includes them.
 */
export function toDomPoint(host: Element, el: HTMLElement, offset: number, after = false): DomPoint {
  if (isAtomic(el)) {
    const index = Array.prototype.indexOf.call(host.childNodes, el) as number;
    return { node: host, offset: after ? index + 1 : index };
  }
  let remaining = offset;
  let last: Text | null = null;
  const walker = el.ownerDocument.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  for (let n = walker.nextNode() as Text | null; n; n = walker.nextNode() as Text | null) {
    const len = n.length;
    if (remaining < len) return { node: n, offset: remaining };
    remaining -= len;
    last = n;
  }
  if (last) return { node: last, offset: last.length };
  return { node: el, offset: 0 };
}
