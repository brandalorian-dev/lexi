// Draws engine blocks as page elements (M1_PLAN section 3.4).
//
// One element per block, marked with data-block-id. Text keeps its exact
// characters: blocks use `white-space: pre-wrap`, so spaces and line breaks
// ("\n") are text in the DOM, and a UTF-16 offset in the engine is the same
// offset in the block's text nodes. An empty block, or one ending in a line break,
// gets a placeholder <br> so it has a line to put the caret on; the placeholder
// holds no text and does not count in offsets.

import type { BlockData, ParagraphSettings, RawKind, Run } from "../engine";

export const BLOCK_ATTR = "data-block-id";

const RAW_LABELS: Record<RawKind, string> = {
  list: "List",
  table: "Table",
  code: "Code",
  image: "Image",
  other: "Other",
};

function tagFor(block: BlockData): string {
  switch (block.kind) {
    case "heading":
      return `h${Math.min(Math.max(block.level, 1), 6)}`;
    case "quote":
      return "blockquote";
    case "raw":
      return "pre";
    case "sceneBreak":
      return "div";
    default:
      return "p";
  }
}

/** Scene breaks and raw blocks are atomic: the caret can only stand on them whole. */
export function isAtomic(el: Element): boolean {
  return el.getAttribute("data-atomic") === "true";
}

/** On what is in a link: what it says in its brackets, or its web address. */
export const LINK_ATTR = "data-link";

/** What is wrong with a link: no file has the name, or several do. */
export type LinkTrouble = "nowhere" | "unclear";

/** By what the links say; the others lead to a file, or that is not known yet. */
export type LinkTroubles = ReadonlyMap<string, LinkTrouble>;

export const NO_TROUBLES: LinkTroubles = new Map();

/** Lets everything that is in links in an element show whether they lead somewhere. */
export function markLinks(el: ParentNode, troubles: LinkTroubles): void {
  for (const link of el.querySelectorAll(`.link:not(.web)[${LINK_ATTR}]`)) {
    const trouble = troubles.get(link.getAttribute(LINK_ATTR) ?? "");
    link.classList.toggle("nowhere", trouble === "nowhere");
    link.classList.toggle("unclear", trouble === "unclear");
  }
}

export function blockId(el: Element): number {
  return Number(el.getAttribute(BLOCK_ATTR));
}

function span(doc: Document, text: string, run: Run): HTMLElement {
  const el = doc.createElement("span");
  if (run.bold) el.classList.add("b");
  if (run.italic) el.classList.add("i");
  if (run.underline) el.classList.add("u");
  if (run.strikethrough) el.classList.add("s");
  const to = run.link ?? run.web?.address;
  if (to !== undefined) {
    el.classList.add("link");
    if (run.web) el.classList.add("web");
    el.setAttribute(LINK_ATTR, to);
  }
  el.textContent = text;
  return el;
}

/** The name of a font as CSS has it. */
export function fontName(name: string): string {
  return `"${name.replace(/["\\]/g, "\\$&")}"`;
}

/** The settings of a paragraph in place of those of the file (Editor.svelte), with the zoom. */
function layOut(el: HTMLElement, settings: ParagraphSettings): void {
  const zoomed = (length: string): string => `calc(${length} * var(--zoom, 1))`;
  if (settings.font) el.style.fontFamily = `${fontName(settings.font)}, Gelasio, serif`;
  if (settings.size) el.style.fontSize = zoomed(settings.size);
  if (settings.indent) {
    // To the edge of the paper at most: text beyond it could not be read.
    const edge = `calc(-1 * ${zoomed(settings["left-indent"] ?? "0in")} - var(--margin, 0in))`;
    el.style.textIndent = `max(${zoomed(settings.indent)}, ${edge})`;
  }
  // Inside, as a quote has indents of its own outside.
  if (settings["left-indent"]) el.style.paddingLeft = zoomed(settings["left-indent"]);
  if (settings["right-indent"]) el.style.paddingRight = zoomed(settings["right-indent"]);
  if (settings["line-spacing"]) el.style.lineHeight = `calc(1.2 * ${settings["line-spacing"]})`;
  if (settings["paragraph-spacing"]) el.style.marginBottom = zoomed(settings["paragraph-spacing"]);
}

export function renderBlock(doc: Document, block: BlockData): HTMLElement {
  const el = doc.createElement(tagFor(block));
  el.setAttribute(BLOCK_ATTR, String(block.id));
  el.className = `block ${block.kind}`;
  if (block.align !== "left") el.style.textAlign = block.align;
  // The first-line indent would move the line off centre, or do nothing.
  if (block.align === "center" || block.align === "right") el.style.textIndent = "0";
  if (block.settings) layOut(el, block.settings);

  if (block.kind === "sceneBreak" || block.kind === "raw") {
    el.setAttribute("data-atomic", "true");
    el.contentEditable = "false";
    if (block.kind === "raw") {
      el.textContent = block.text;
      // Drawn by the style sheet, so that the label is not part of the text.
      const label = `${RAW_LABELS[block.raw ?? "other"]} · kept as it is`;
      el.setAttribute("data-label", label);
      el.setAttribute("role", "group");
      el.setAttribute("aria-label", label);
      el.title = "Lexi cannot edit this part. It is saved exactly as it is.";
    } else el.setAttribute("aria-label", "Scene break");
    return el;
  }

  let at = 0;
  for (const run of block.runs) {
    if (run.start > at) el.append(doc.createTextNode(block.text.slice(at, run.start)));
    el.append(span(doc, block.text.slice(run.start, run.end), run));
    at = run.end;
  }
  if (at < block.text.length) el.append(doc.createTextNode(block.text.slice(at)));
  if (block.text === "" || block.text.endsWith("\n")) {
    const br = doc.createElement("br");
    br.setAttribute("data-placeholder", "");
    el.append(br);
  }
  return el;
}

/** The block's text as the DOM holds it (during composition it may differ from the engine's). */
export function domText(el: Element): string {
  let text = "";
  const walker = el.ownerDocument.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  for (let n = walker.nextNode(); n; n = walker.nextNode()) text += n.nodeValue ?? "";
  return text;
}

/** Whether the UTF-16 unit at `i` is the second half of a character. */
export function isLowSurrogate(text: string, i: number): boolean {
  const c = text.charCodeAt(i);
  return c >= 0xdc00 && c <= 0xdfff;
}
