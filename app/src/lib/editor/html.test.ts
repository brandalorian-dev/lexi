/// <reference types="node" />
// @vitest-environment happy-dom
// The samples in ./fixtures are written after what each program puts on the clipboard.
// Real ones can be taken with the debug panel's "Show last paste". That the webviews
// read them the same way is tested in app/e2e.

import { readFileSync } from "node:fs";
import { join } from "node:path";
import { beforeAll, describe, expect, it } from "vitest";
import { Editor, loadEngineFromBytes, selectedBlocks, type BlockContent, type Marks } from "../engine";
import { fromHtml, toFragment, toHtml } from "./html";

const here = join(process.cwd(), "src/lib");

beforeAll(() => {
  loadEngineFromBytes(readFileSync(join(here, "engine/pkg/lexi_wasm_bg.wasm")));
});

const sample = (name: string): string => readFileSync(join(here, "editor/fixtures", `${name}.html`), "utf8");

/** Blocks as short text, with the formatting as in Markdown and `_` for underline. */
function show(blocks: readonly BlockContent[]): string[] {
  const signs = (m: Marks): string =>
    `${m.bold ? "**" : ""}${m.italic ? "*" : ""}${m.underline ? "_" : ""}${m.strikethrough ? "~" : ""}`;
  return blocks.map((block) => {
    let text = "";
    let at = 0;
    for (const run of block.runs) {
      const sign = signs(run);
      const shown = `${sign}${block.text.slice(run.start, run.end)}${[...sign].reverse().join("")}`;
      text += block.text.slice(at, run.start) + (run.link === null ? shown : `[${run.link}|${shown}]`);
      at = run.end;
    }
    text += block.text.slice(at);
    const kind = { paragraph: "", heading: `${"#".repeat(block.level)} `, quote: "> ", sceneBreak: "---", raw: "raw " };
    return `${block.align === "left" ? "" : `${block.align}: `}${kind[block.kind]}${text}`;
  });
}

const read = (html: string, plain?: string): string[] => show(fromHtml(html, plain));

/** All of a document, copied and pasted into an empty one. */
function throughClipboard(markdown: string): string {
  const from = Editor.fromMarkdown(markdown);
  const all = JSON.parse(from.blocks()) as Array<BlockContent & { id: number }>;
  const last = all[all.length - 1]!;
  const end = last.kind === "raw" || last.kind === "sceneBreak" ? 0 : last.text.length;
  from.setSelection(all[0]!.id, 0, last.id, end);
  const to = Editor.fromMarkdown("");
  to.pasteBlocks(toFragment(fromHtml(toHtml(selectedBlocks(from)))), 0);
  return to.markdown();
}

describe("copied text", () => {
  it("comes back from Lexi's HTML as it was", () => {
    const text = [
      "# A *title*",
      "Two  spaces, **bold *and italic***, <u>under</u> and ~~struck~~.",
      "<!-- center -->\nLine one\\\nline *two*",
      "<!-- justify -->\nJustified & 5 \\< 6, [[Anna|her]] name",
      "> Quoted\n>\n> <!-- right -->\n> twice",
      "***",
      "- a list\n  - with <b>tags</b>",
      "```\ncode\n\n  more\n```",
      "Last",
    ].join("\n\n");
    expect(throughClipboard(`${text}\n`)).toBe(`${text}\n`);
    // Ending on a raw block or scene break.
    expect(throughClipboard("One\n\n| a |\n|---|\n")).toBe("One\n\n| a |\n|---|\n");
    expect(throughClipboard("***\n")).toBe("***\n");
  });

  it("keeps spaces and line breaks at its ends", () => {
    const block = (text: string): BlockContent => ({ kind: "paragraph", level: 0, align: "left", text, runs: [] });
    for (const blocks of [[block(" a ")], [block("a\n")], [block("a"), block("")], [block("a\n"), block(" b")]]) {
      expect(fromHtml(toHtml(blocks))).toEqual(blocks);
    }
    const raw: BlockContent = { kind: "raw", level: 0, align: "left", text: "- a", runs: [] };
    expect(fromHtml(toHtml([raw, block("")]))).toEqual([raw, block("")]);
  });

  it("is ordinary HTML for other programs", () => {
    const ed = Editor.fromMarkdown("## One\n\n> **a** < b\n>\n> c\n\n***\n");
    ed.setSelection(1, 0, 4, 0);
    const html = toHtml(selectedBlocks(ed)).replace(/ (data-lexi|style)(="[^"]*")?/g, "");
    expect(html).toBe("<h2>One</h2><blockquote><p><b>a</b> &lt; b</p><p>c</p></blockquote><hr>");
    // A part of a paragraph is no paragraph.
    ed.setSelection(1, 1, 1, 3);
    expect(toHtml(selectedBlocks(ed))).toMatch(/^<span [^>]*>ne<\/span>$/);
  });
});

describe("pasted HTML", () => {
  it("from Word", () => {
    expect(read(sample("word"))).toEqual([
      "center: # The Lighthouse",
      "She *never* went ***there***  _again_, ~he~ they said.",
      "",
      "> Dear Anna,\ncome home.",
      "---",
      "First item",
      "right: Right",
      "Name\t**Age**",
    ]);
  });

  it("from LibreOffice", () => {
    expect(read(sample("libreoffice"))).toEqual([
      "# Chapter One",
      "She *never* **went** _there_ ~again~.",
      "",
      "center: Middle",
      "> Quoted text",
      "One",
      "Two",
    ]);
  });

  it("from Google Docs", () => {
    expect(read(sample("googledocs"))).toEqual([
      "## Harbour",
      "The ***tide*** turned, slowly~ now~",
      "",
      "center: * * *",
    ]);
  });

  it("from a browser, without its scripts and pictures", () => {
    expect(read(sample("browser"))).toEqual([
      "## On keepers",
      "A keeper's *first* duty is to the light.",
      "One",
      "Two",
      "**Name**\tRange",
      "Long",
      "cell",
      "20\u00a0nm",
    ]);
  });

  it("keeps a space that was copied at an end", () => {
    expect(read("<p>word </p>", "word ")).toEqual(["word "]);
    expect(read("<p><b>word</b></p>", " word\r\n")).toEqual([" **word**"]);
    expect(read("<p>word </p>", "word\r\n")).toEqual(["word"]);
  });

  it("gives nothing for a picture alone", () => {
    expect(read('<img src="x.png">')).toEqual([]);
    expect(read("<p> </p>\n<div></div>")).toEqual([]);
  });

  it("does not take raw blocks or links from other programs' marks", () => {
    // Only what Markdown reads as a raw block becomes one.
    const ed = Editor.fromMarkdown("");
    ed.pasteBlocks(toFragment(fromHtml('<pre data-lexi="raw">just text</pre>')), 0);
    expect((JSON.parse(ed.blocks()) as BlockContent[])[0]?.kind).toBe("paragraph");
    expect(read('<span data-lexi-link="A">x</span>')).toEqual(["x"]);
  });
});
