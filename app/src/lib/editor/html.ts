// Formatted text on the clipboard: blocks to HTML for copying, and HTML from Lexi or any
// other program to blocks for pasting (M2_PLAN section 3.7).
//
// Pasted HTML is parsed into a document that is never shown, so nothing in it runs or
// loads. Only text and the formatting Lexi knows are taken from it.

import { Fragment, type BlockContent, type Marks, type ParagraphSetting, type Run } from "../engine";
import { fontName } from "./render";

/**
 * Marks HTML that Lexi wrote, which reads back exactly. Its value is "raw" on a raw
 * block, and "ended" where the selection went on to the start of the next paragraph.
 */
const LEXI = "data-lexi";
const LINK = "data-lexi-link";
/** The settings of a paragraph, as in the file: `font: Arial; indent: 0.5in`. */
const SETTINGS = "data-lexi-settings";

// Writing

function escape(text: string): string {
  return text
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/\u00a0/g, "&nbsp;");
}

/** The text of a block cut into pieces of the same formatting. */
function pieces(block: BlockContent): Array<{ text: string; marks: Marks }> {
  const plain: Marks = { bold: false, italic: false, underline: false, strikethrough: false, link: null, web: null };
  const out: Array<{ text: string; marks: Marks }> = [];
  let at = 0;
  for (const run of block.runs) {
    if (run.start > at) out.push({ text: block.text.slice(at, run.start), marks: plain });
    out.push({ text: block.text.slice(run.start, run.end), marks: run });
    at = run.end;
  }
  if (at < block.text.length) out.push({ text: block.text.slice(at), marks: plain });
  return out;
}

function inline(block: BlockContent): string {
  const html = pieces(block)
    .map(({ text, marks }) => {
      let piece = escape(text).replace(/\n/g, "<br>");
      if (marks.strikethrough) piece = `<s>${piece}</s>`;
      if (marks.underline) piece = `<u>${piece}</u>`;
      if (marks.italic) piece = `<i>${piece}</i>`;
      if (marks.bold) piece = `<b>${piece}</b>`;
      if (marks.link !== null) piece = `<span ${LINK}="${escape(marks.link)}">${piece}</span>`;
      if (marks.web) {
        const { address, title } = marks.web;
        piece = `<a href="${escape(address)}"${title && ` title="${escape(title)}"`}>${piece}</a>`;
      }
      return piece;
    })
    .join("");
  // A line break at the end of a block shows only if another one follows.
  return block.text === "" || block.text.endsWith("\n") ? `${html}<br>` : html;
}

/** The settings of a block as attributes: for Lexi, and in CSS for other programs. */
function settingsOf({ settings = {} }: BlockContent): { css: string; attribute: string } {
  const entries = Object.entries(settings);
  if (entries.length === 0) return { css: "", attribute: "" };
  const css: Record<ParagraphSetting, (value: string) => string> = {
    font: (v) => `font-family: ${fontName(v)}`,
    size: (v) => `font-size: ${v}`,
    indent: (v) => `text-indent: ${v}`,
    "left-indent": (v) => `margin-left: ${v}`,
    "right-indent": (v) => `margin-right: ${v}`,
    "line-spacing": (v) => `line-height: ${Math.round(Number(v) * 120) / 100}`,
    "paragraph-spacing": (v) => `margin-bottom: ${v}`,
  };
  return {
    css: escape(entries.map(([name, value]) => `; ${css[name as ParagraphSetting](value)}`).join("")),
    attribute: ` ${SETTINGS}="${escape(entries.map(([name, value]) => `${name}: ${value}`).join("; "))}"`,
  };
}

function readSettings(text: string): BlockContent["settings"] {
  // The name of a font can have a colon in it.
  return Object.fromEntries(
    text.split(";").map((part) => {
      const [name = "", ...value] = part.split(":");
      return [name.trim(), value.join(":").trim()];
    }),
  );
}

/**
 * Blocks as HTML. Text without a block of its own goes in without one. The others are in a
 * `div`: WebKitGTK adds styles of its own to the outermost elements, and LibreOffice reads
 * nothing in a style after the first name that starts with a dash.
 */
export function toHtml(blocks: readonly BlockContent[]): string {
  const [only] = blocks;
  if (blocks.length === 1 && only?.kind === "paragraph" && only.align === "left" && !only.settings) {
    return `<span ${LEXI} style="white-space: pre-wrap">${inline(only)}</span>`;
  }
  const last = blocks[blocks.length - 1];
  const ended = blocks.length > 1 && last?.text === "" && last.kind !== "sceneBreak";
  const shown = ended ? blocks.slice(0, -1) : blocks;
  let html = "";
  shown.forEach((block, i) => {
    const mark = ended && i === shown.length - 1 ? `${LEXI}="ended"` : LEXI;
    const align = block.align === "left" ? "" : `; text-align: ${block.align}`;
    const { css, attribute } = settingsOf(block);
    const attributes = `${mark}${attribute} style="white-space: pre-wrap${align}${css}"`;
    const quoted = (at: number): boolean => shown[at]?.kind === "quote";
    if (quoted(i) && !quoted(i - 1)) html += "<blockquote>";
    if (block.kind === "sceneBreak") html += `<hr ${mark}>`;
    else if (block.kind === "raw") html += `<pre ${LEXI}="raw">${escape(block.text)}</pre>`;
    else {
      const tag = block.kind === "heading" ? `h${block.level}` : "p";
      html += `<${tag} ${attributes}>${inline(block)}</${tag}>`;
    }
    if (quoted(i) && !quoted(i + 1)) html += "</blockquote>";
  });
  // A raw block has its own mark, so the end of the selection needs another place.
  if (ended && shown[shown.length - 1]?.kind === "raw") html += `<span ${LEXI}="ended"></span>`;
  return `<div>${html}</div>`;
}

// Reading

/** Elements whose content is not text of the document. */
const SKIPPED = new Set(
  (
    "script style template noscript title meta link iframe object embed applet audio video canvas svg img picture " +
    "map input select textarea button progress datalist rt rp"
  ).split(" "),
);

const BLOCKS = new Set(
  (
    "address article aside blockquote body caption center dd details dialog dir div dl dt fieldset figcaption figure " +
    "footer form h1 h2 h3 h4 h5 h6 header legend li main menu nav ol p pre section summary ul"
  ).split(" "),
);

/** What the elements around a text say about it. */
interface Context extends Marks {
  align: BlockContent["align"];
  settings?: BlockContent["settings"];
  quote: boolean;
  /** Level of the heading around it, or 0. */
  level: number;
  /** Inside a link of another program, whose underline is not the author's. */
  linked: boolean;
  /** How spaces and line breaks in the source count, as in CSS. */
  space: "collapse" | "keep" | "lines";
}

const START: Context = {
  bold: false,
  italic: false,
  underline: false,
  strikethrough: false,
  link: null,
  web: null,
  align: "left",
  quote: false,
  level: 0,
  linked: false,
  space: "collapse",
};

function sameMarks(a: Marks, b: Marks): boolean {
  return (
    a.bold === b.bold &&
    a.italic === b.italic &&
    a.underline === b.underline &&
    a.strikethrough === b.strikethrough &&
    a.link === b.link &&
    a.web?.address === b.web?.address &&
    a.web?.title === b.web?.title
  );
}

/** A part of a block's text, with its formatting. */
function slice(block: BlockContent, start: number, end: number): BlockContent {
  const runs = block.runs
    .map((r) => ({ ...r, start: Math.max(r.start, start) - start, end: Math.min(r.end, end) - start }))
    .filter((r) => r.start < r.end);
  return { ...block, text: block.text.slice(start, end), runs };
}

/** Replaces matches by text of the same length, so that the formatting stays in place. */
function replaceInPlace(block: BlockContent, pattern: RegExp, by: string): void {
  block.text = block.text.replace(pattern, (match) => by.repeat(match.length));
}

/**
 * Finds spaces that are in the copied plain text and not in the HTML. WebKitGTK lays out
 * HTML from other programs in a hidden page and gives only what showed there, so a space
 * between two pieces of formatting is lost where a line happened to end.
 */
class CopiedSpaces {
  /** The plain text without its white space. */
  private readonly text: string;
  /** The places in `text` that had only spaces before them, no line break or tab. */
  private readonly spaced = new Set<number>();
  /** Where the last one was found: the HTML has the text in the same order. */
  private from = 0;

  constructor(plain: string) {
    let text = "";
    for (const [, gap, word] of plain.matchAll(/(\s*)(\S+)/g)) {
      if (gap && /^[ \u00a0]+$/.test(gap)) this.spaced.add(text.length);
      text += word;
    }
    this.text = text;
  }

  /** Whether the copied text has a space at a place in a block's text that has none. */
  isMissing(block: string, at: number): boolean {
    // Enough of the text on both sides to find the place by.
    const REACH = 24;
    const near = (part: string): string => part.replace(/\s+/g, "");
    const before = near(block.slice(Math.max(0, at - 3 * REACH), at)).slice(-REACH);
    const after = near(block.slice(at, at + 3 * REACH)).slice(0, REACH);
    let found = this.text.indexOf(before + after, this.from);
    if (found < 0) found = this.text.indexOf(before + after);
    if (found < 0) return false;
    this.from = found;
    return this.spaced.has(found + before.length);
  }
}

class Reader {
  readonly blocks: BlockContent[] = [];
  private current: BlockContent | null = null;
  /** Places in the current block where two pieces of the HTML meet without a space. */
  private seams: number[] = [];
  /** The last character is a space that goes if the line ends after it. */
  private looseSpace = false;

  /** `own`: Lexi wrote the HTML. `spaces`: those of the plain text, if they are needed. */
  constructor(
    private readonly own: boolean,
    private readonly spaces: CopiedSpaces | null,
  ) {}

  children(parent: Node, context: Context): void {
    for (const node of Array.from(parent.childNodes)) {
      if (node.nodeType === Node.TEXT_NODE) this.text(node.nodeValue ?? "", context);
      else if (node.nodeType === Node.ELEMENT_NODE) this.element(node as HTMLElement, context);
    }
  }

  private element(el: HTMLElement, outer: Context): void {
    const tag = el.tagName.toLowerCase();
    if (SKIPPED.has(tag) || isHidden(el)) return;

    if (tag === "br") {
      // Browsers end what they copy with one of these.
      if (!el.classList.contains("Apple-interchange-newline")) this.lineBreak(outer);
      return;
    }
    if (tag === "hr") {
      this.endBlock();
      this.blocks.push({ kind: "sceneBreak", level: 0, align: "left", text: "", runs: [] });
      return;
    }
    if (this.own && el.getAttribute(LEXI) === "raw") {
      this.endBlock();
      this.blocks.push({ kind: "raw", level: 0, align: "left", text: el.textContent ?? "", runs: [] });
      return;
    }
    const context = this.contextOf(el, tag, outer);
    if (tag === "table") {
      this.endBlock();
      this.table(el, context);
      return;
    }
    if (el.classList.contains("Apple-converted-space")) {
      this.text((el.textContent ?? "").replace(/\u00a0/g, " "), { ...context, space: "keep" });
      return;
    }
    if (/mso-tab-count/i.test(el.getAttribute("style") ?? "")) {
      // Word writes a tab as a row of spaces.
      this.text("\t", { ...context, space: "keep" });
      return;
    }
    const isBlock = BLOCKS.has(tag) || /^(block|flex|grid|list-item)$/.test(el.style.display);
    if (isBlock) this.endBlock();
    this.children(el, context);
    if (isBlock) this.endBlock();
  }

  private contextOf(el: HTMLElement, tag: string, outer: Context): Context {
    const { style } = el;
    const c: Context = { ...outer };

    if (tag === "b" || tag === "strong") c.bold = true;
    if (isInherited(style.fontWeight)) c.bold = outer.bold;
    else if (style.fontWeight) c.bold = /^bold/.test(style.fontWeight) || Number(style.fontWeight) >= 600;

    if (/^(i|em|cite|dfn|var)$/.test(tag)) c.italic = true;
    if (isInherited(style.fontStyle)) c.italic = outer.italic;
    else if (style.fontStyle) c.italic = /^(italic|oblique)/.test(style.fontStyle);

    // A line under text also shows under what is inside it, whatever that says.
    const lines = style.textDecorationLine || style.textDecoration;
    c.underline ||= lines ? lines.includes("underline") : tag === "u";
    c.strikethrough ||= lines ? lines.includes("line-through") : /^(s|strike|del)$/.test(tag);
    const address = tag === "a" ? el.getAttribute("href") : null;
    // A web page is full of links that the writer never chose.
    if (address !== null && this.own) c.web = { address, title: el.getAttribute("title") ?? "" };
    else if (address !== null) c.linked = true;
    if (c.linked) c.underline = false;
    // Those of other programs are not taken: the writer never chose them (ADR-0016).
    const settings = this.own ? el.getAttribute(SETTINGS) : null;
    if (settings) c.settings = readSettings(settings);
    if (this.own) c.link = el.getAttribute(LINK) ?? c.link;

    const level = /^h([1-6])$/.exec(tag);
    if (level) c.level = Number(level[1]);
    if (tag === "blockquote" || /^Mso(Intense)?Quote/.test(el.className)) c.quote = true;

    const align = style.textAlign || el.getAttribute("align")?.toLowerCase() || (tag === "center" ? "center" : "");
    if (isInherited(align)) c.align = outer.align;
    else if (align.includes("center")) c.align = "center";
    else if (align === "right") c.align = "right";
    // Elsewhere justified text is the look of the whole page, not the author's choice for
    // one paragraph.
    else if (align === "justify" && this.own) c.align = "justify";
    else if (align) c.align = "left";

    const space = style.whiteSpace || (tag === "pre" ? "pre" : "");
    if (isInherited(space)) c.space = outer.space;
    else if (space === "pre-line") c.space = "lines";
    else if (/^(pre|break-spaces)/.test(space)) c.space = "keep";
    else if (space) c.space = "collapse";
    return c;
  }

  private text(source: string, context: Context): void {
    // As clean_text in lexi-core does for plain text.
    let text = source
      .replace(/\r\n?|[\u000b\u000c]/g, "\n")
      .replace(/\u001e/g, "-")
      .replace(/[\u0000-\u0008\u000e-\u001f\u007f\ufeff]/g, "");
    if (context.space === "keep") {
      const lines = text.split("\n");
      lines.forEach((line, i) => {
        if (i > 0) this.lineBreak(context);
        if (line) this.add(line, context);
      });
      return;
    }
    if (context.space === "lines") {
      const lines = text.split("\n");
      lines.forEach((line, i) => {
        if (i > 0) this.lineBreak(context);
        this.text(line, { ...context, space: "collapse" });
      });
      return;
    }
    text = text.replace(/[ \t\n]+/g, " ");
    if (text.startsWith(" ") && this.atLineStart()) text = text.slice(1);
    if (!text) return;
    this.add(text, context);
    this.looseSpace = text.endsWith(" ");
  }

  /** Whether a space here would not show: at the start of a line or after another space. */
  private atLineStart(): boolean {
    return !this.current || this.current.text === "" || this.current.text.endsWith("\n") || this.looseSpace;
  }

  private add(text: string, context: Context): void {
    const block = this.open(context);
    const start = block.text.length;
    if (/\S$/.test(block.text) && /^\S/.test(text)) this.seams.push(start);
    block.text += text;
    this.looseSpace = false;
    const { bold, italic, underline, strikethrough, link, web } = context;
    const marks: Marks = { bold, italic, underline, strikethrough, link, web };
    if (!(bold || italic || underline || strikethrough || link !== null || web)) return;
    const last = block.runs[block.runs.length - 1];
    if (last && last.end === start && sameMarks(last, marks)) last.end = block.text.length;
    else block.runs.push({ start, end: block.text.length, ...marks });
  }

  private open(context: Context): BlockContent {
    this.current ??= {
      kind: context.level > 0 ? "heading" : context.quote ? "quote" : "paragraph",
      level: context.level,
      align: context.align,
      ...(context.settings && { settings: context.settings }),
      text: "",
      runs: [],
    };
    return this.current;
  }

  private lineBreak(context: Context): void {
    this.open(context);
    this.dropLooseSpace();
    this.add("\n", context);
  }

  private dropLooseSpace(): void {
    if (this.current && this.looseSpace) this.current = slice(this.current, 0, this.current.text.length - 1);
    this.looseSpace = false;
  }

  endBlock(): void {
    this.dropLooseSpace();
    const block = this.current;
    const seams = this.seams;
    this.current = null;
    this.seams = [];
    if (!block) return;
    const missing = seams.filter((at) => this.spaces?.isMissing(block.text, at));
    for (const at of missing.reverse()) insertSpace(block, at);
    // The line break that ends a block does not show.
    const end = block.text.endsWith("\n") ? block.text.length - 1 : block.text.length;
    const shown = slice(block, 0, end);
    if (this.own) this.blocks.push(shown);
    else this.blocks.push(...tidy(shown).map(trimmed));
  }

  /**
   * Each row becomes a paragraph, unless a cell holds several: then all stay as they are.
   * Empty cells keep their place in the row, except in a table with no more than one full
   * cell in any row, which only lays out a page.
   */
  private table(table: HTMLElement, context: Context): void {
    const rows = this.rows(table, context).map((row) => ({
      cells: row,
      full: row.filter((blocks) => blocks.length > 0).length,
    }));
    const isData = rows.some(({ full }) => full > 1);
    for (const { cells, full } of rows) {
      const simple = full > 0 && cells.every(([b, more]) => !more && b?.kind !== "sceneBreak");
      this.blocks.push(...(isData && simple && cells.length > 1 ? [joined(cells)] : cells.flat()));
    }
  }

  /** The blocks in each cell of each row. A caption goes before the table. */
  private rows(table: HTMLElement, context: Context): BlockContent[][][] {
    const rows: BlockContent[][][] = [];
    for (const part of Array.from(table.children) as HTMLElement[]) {
      const tag = part.tagName.toLowerCase();
      if (/^(thead|tbody|tfoot|tr)$/.test(tag)) {
        if (isHidden(part)) continue;
        const inner = this.contextOf(part, tag, context);
        if (tag === "tr") rows.push(this.cells(part, inner));
        else rows.push(...this.rows(part, inner));
      } else this.element(part, context);
    }
    return rows;
  }

  private cells(row: HTMLElement, context: Context): BlockContent[][] {
    return (Array.from(row.children) as HTMLElement[])
      .filter((cell) => /^t[dh]$/i.test(cell.tagName) && !isHidden(cell))
      .map((cell) => {
        const reader = new Reader(this.own, this.spaces);
        reader.children(cell, reader.contextOf(cell, cell.tagName.toLowerCase(), context));
        reader.endBlock();
        return reader.blocks.filter((b) => b.text !== "" || b.kind === "sceneBreak");
      });
  }
}

/** The cells of a row in one paragraph, with tabs between them. */
function joined(cells: BlockContent[][]): BlockContent {
  const row: BlockContent = { kind: "paragraph", level: 0, align: "left", text: "", runs: [] };
  cells.forEach(([cell], i) => {
    if (i > 0) row.text += "\t";
    if (!cell) return;
    const by = row.text.length;
    row.runs.push(...cell.runs.map((r) => ({ ...r, start: r.start + by, end: r.end + by })));
    row.text += cell.text.replace(/\n/g, " ");
  });
  return row;
}

/** Adds a space, which has formatting only if it is inside a piece of formatted text. */
function insertSpace(block: BlockContent, at: number): void {
  block.text = `${block.text.slice(0, at)} ${block.text.slice(at)}`;
  block.runs = block.runs.map((r) => ({
    ...r,
    start: r.start >= at ? r.start + 1 : r.start,
    end: r.end > at ? r.end + 1 : r.end,
  }));
}

/** Whether a style's value is that of the element around it. Only for those that CSS inherits. */
function isInherited(value: string): boolean {
  return value === "inherit" || value === "unset";
}

/** Whether an element does not show, or is a part of the page that is not its text. */
function isHidden(el: HTMLElement): boolean {
  const style = el.getAttribute("style") ?? "";
  return (
    el.hasAttribute("hidden") ||
    el.style.display === "none" ||
    // Word: the bullet or number of a list item, comments, hidden text.
    /mso-list:\s*ignore|mso-element:\s*comment|mso-hide:\s*all/i.test(style) ||
    el.classList.contains("MsoCommentReference")
  );
}

/**
 * A block from another program in the form Lexi's own text has: spaces that only laid out
 * the page go, and an empty line starts a new paragraph.
 */
function tidy(block: BlockContent): BlockContent[] {
  // Programs write several spaces, or one at an end, as no-break spaces to keep them.
  replaceInPlace(block, /[ \u00a0]{2,}|^\u00a0|\u00a0$/gm, " ");
  if (block.kind === "heading" && allBold(block)) {
    // The look of the heading, not formatting in it.
    const runs: Run[] = block.runs.map((r) => ({ ...r, bold: false }));
    block.runs = runs.filter((r) => r.italic || r.underline || r.strikethrough);
  }
  const out: BlockContent[] = [];
  const empty = (count: number): void => {
    for (let i = 0; i < count; i++) out.push({ ...block, text: "", runs: [] });
  };
  if (block.text.trim() === "") {
    empty(Math.max(1, block.text.split("\n").length));
    return out;
  }
  let at = 0;
  for (const gap of [...block.text.matchAll(/^\n+|\n{2,}|\n+$/g), null]) {
    const end = gap?.index ?? block.text.length;
    if (end > at) out.push(slice(block, at, end));
    if (!gap) break;
    const edge = end === 0 || end + gap[0].length === block.text.length;
    empty(edge ? gap[0].length : gap[0].length - 2);
    at = end + gap[0].length;
  }
  return out;
}

function allBold(block: BlockContent): boolean {
  return Array.from(block.text).length > 0 && pieces(block).every(({ text, marks }) => marks.bold || text.trim() === "");
}

/** Without the spaces, tabs and line breaks at its ends. */
function trimmed(block: BlockContent): BlockContent {
  const start = block.text.length - block.text.trimStart().length;
  return slice(block, start, Math.max(start, block.text.trimEnd().length));
}

/**
 * The blocks in clipboard HTML; none if it holds no text. `plain` is the same content as
 * plain text, which tells whether a space at an end was copied, or lost in between.
 */
export function fromHtml(html: string, plain = ""): BlockContent[] {
  const { body } = new DOMParser().parseFromString(html, "text/html");
  const own = body.querySelector(`[${LEXI}]`) !== null;
  const reader = new Reader(own, own || !plain ? null : new CopiedSpaces(plain));
  reader.children(body, START);
  reader.endBlock();
  const { blocks } = reader;
  if (own) {
    const last = blocks[blocks.length - 1];
    const ended = body.querySelector(`[${LEXI}="ended"]`) !== null;
    if (last && ended) blocks.push({ kind: "paragraph", level: 0, align: "left", text: "", runs: [] });
    return blocks;
  }
  const isEmpty = (block: BlockContent | undefined): boolean => block?.text === "" && block.kind !== "sceneBreak";
  while (isEmpty(blocks[0])) blocks.shift();
  while (isEmpty(blocks[blocks.length - 1])) blocks.pop();
  const [only] = blocks;
  if (blocks.length === 1 && only) {
    if (/^[ \u00a0]/.test(plain)) {
      only.text = ` ${only.text}`;
      only.runs = only.runs.map((r) => ({ ...r, start: r.start + 1, end: r.end + 1 }));
    }
    if (/[ \u00a0]$/.test(plain)) only.text += " ";
  }
  return blocks;
}

/** The blocks in the form the engine takes them in. The caller frees it. */
export function toFragment(blocks: readonly BlockContent[]): Fragment {
  const fragment = new Fragment();
  for (const block of blocks) {
    if (block.kind === "raw") {
      fragment.addRaw(block.text);
      continue;
    }
    fragment.startBlock(block.kind, block.level, block.align);
    for (const [name, value] of Object.entries(block.settings ?? {})) fragment.setSetting(name, value ?? "");
    for (const { text, marks } of pieces(block)) {
      const { bold, italic, underline, strikethrough, link, web } = marks;
      if (web) fragment.leadToWeb(web.address, web.title);
      fragment.addText(text, bold, italic, underline, strikethrough, link);
    }
  }
  return fragment;
}
