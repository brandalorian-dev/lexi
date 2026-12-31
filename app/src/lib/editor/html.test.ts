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

describe("characters nobody sees", () => {
  it("go, but page breaks and the like keep the words apart", () => {
    expect(read("<p>end.\fChapter\u000btwo well\u001eknown a\u0001b</p>")).toEqual(["end. Chapter two well-known ab"]);
  });
});

describe("copied text", () => {
  it("comes back from Lexi's HTML as it was", () => {
    const text = [
      "# A *title*",
      "Two  spaces, **bold *and italic***, <u>under</u> and ~~struck~~.",
      "<!-- center -->\nLine one\\\nline *two*",
      "<!-- justify -->\nJustified & 5 \\< 6, [[Anna|her]] name",
      "> Quoted\n>\n> <!-- right -->\n> twice",
      "<!-- left-indent: 0.5in; line-spacing: 1.15 -->\nDear Anna,",
      '<!-- font: The "Lamp": <1> & Co.; size: 11pt; indent: 0in -->\nTYPED',
      "> <!-- center; indent: -1cm; right-indent: 5mm; paragraph-spacing: 6pt -->\n> in a quote",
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

  it("keeps footnotes and reference links whose definition stayed behind", () => {
    const from = Editor.fromMarkdown("He left.[^1]\n\nSee [the\nmap][m] now.\n\n[^1]: A note.\n\n[m]: map.png\n");
    const [first, second] = JSON.parse(from.blocks()) as Array<{ id: number }>;
    from.setSelection(first!.id, 0, second!.id, 0);
    const to = Editor.fromMarkdown("");
    to.pasteBlocks(toFragment(fromHtml(toHtml(selectedBlocks(from)))), 0);
    expect(to.markdown()).toBe("He left.[^1]\n\nSee [the\nmap][m] now.\n");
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
    expect(html).toBe("<div><h2>One</h2><blockquote><p><b>a</b> &lt; b</p><p>c</p></blockquote><hr></div>");
    // A part of a paragraph is no paragraph.
    ed.setSelection(1, 1, 1, 3);
    expect(toHtml(selectedBlocks(ed))).toMatch(/^<span [^>]*>ne<\/span>$/);
  });
});

describe("the settings of a paragraph", () => {
  it("are CSS for other programs", () => {
    const ed = Editor.fromMarkdown("<!-- indent: -0.5in; left-indent: 1in; line-spacing: 1.5 -->\nDear\n");
    ed.setSelection(1, 0, 1, 4);
    const html = toHtml(selectedBlocks(ed));
    expect(html).toContain("text-indent: -0.5in; margin-left: 1in; line-height: 1.8");
    // A part of the paragraph is only text.
    ed.setSelection(1, 0, 1, 3);
    expect(toHtml(selectedBlocks(ed))).not.toContain("indent");
  });

  it("have the font and size in CSS, whatever the font is called", () => {
    const ed = Editor.fromMarkdown('<!-- font: A "B" \\ C; size: 11pt -->\nDear\n');
    ed.setSelection(1, 0, 1, 4);
    const { body } = new DOMParser().parseFromString(toHtml(selectedBlocks(ed)), "text/html");
    const style = body.querySelector("p")?.getAttribute("style");
    expect(style).toContain('font-family: "A \\"B\\" \\\\ C"; font-size: 11pt');
  });

  it("stay behind when they come from another program", () => {
    const settings = 'data-lexi-settings="indent: 1in" style="text-indent: 1in; margin-left: 1in; line-height: 3"';
    expect(fromHtml(`<p ${settings}>a</p>`)[0]).not.toHaveProperty("settings");
    expect(fromHtml(`<p data-lexi ${settings}>a</p>`)[0]?.settings).toEqual({ indent: "1in" });
  });

  it("do no harm if they were tampered with", () => {
    const html = '<p data-lexi data-lexi-settings="indent: 99in; x; :; left-indent: 1in">a</p>';
    const ed = Editor.fromMarkdown("");
    ed.pasteBlocks(toFragment(fromHtml(html)), 0);
    expect(ed.markdown()).toBe("<!-- left-indent: 1in -->\na\n");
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
    // It breaks its lines at any space, also between two pieces of formatting.
    expect(read("<p>\nnot <u>one</u>,\n<strike>two</strike>, <i><b>three</b></i>\nfour. \n</p>")).toEqual([
      "not _one_, ~two~, ***three*** four.",
    ]);
  });

  it("from Excel, as WebKitGTK gives it", () => {
    expect(read(sample("excel"), "1\t4\t7\n2\t5\t8\n3\t6\t9\n")).toEqual(["1\t4\t7", "2\t5\t8", "3\t6\t9"]);
  });

  it("gets back the spaces that WebKitGTK loses between two pieces of formatting", () => {
    const html =
      "<h1>A <i>lamp</i></h1><p>not <u>one</u>,<strike>two</strike>, <i><b>three</b></i><span>four</span>" +
      "<span>s.</span><span>Then</span></p><ul><li><b>One</b>more</li></ul><p><b>a</b><i>b</i>, <b>a</b><i>b</i></p>";
    const plain = "A lamp\nnot one, two, three fours. Then\n\u2022 One more\nab, a\u00a0b";
    expect(read(html, plain)).toEqual([
      "# A *lamp*",
      "not _one_, ~two~, ***three*** fours. Then",
      "**One** more",
      "**a***b*, **a** *b*",
    ]);
    const table = "<table><tr><td><b>a</b>b</td><td>c</td></tr></table>";
    expect(read(table, "a b\tc")).toEqual(["**a** b\tc"]);
    // Only where the plain text has one, and not for a line break or a tab.
    expect(read(html, "")[1]).toBe("not _one_,~two~, ***three***fours.Then");
    expect(read("<p><b>a</b>b <b>c</b>d <b>e</b>f</p>", "a\nb c\td ef")).toEqual(["**a**b **c**d **e**f"]);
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

  it("keeps formatting that a style inherits", () => {
    expect(read('<p><b><span style="font-weight: inherit">a</span></b> <i><em style="font-style: unset">b</em></i></p>')).toEqual(
      ["**a** *b*"],
    );
    expect(read('<p><b style="font-weight: inherit">a</b></p>')).toEqual(["a"]);
    expect(read('<div style="text-align: center"><p style="text-align: inherit">a</p></div>')).toEqual(["center: a"]);
    expect(read('<pre>a\n<span style="white-space: inherit">b\nc</span></pre>')).toEqual(["a\nb\nc"]);
  });

  it("keeps the columns of a table with empty cells", () => {
    const row = (...cells: string[]): string => `<tr>${cells.map((c) => `<td>${c}</td>`).join("")}</tr>`;
    const table = `<table>${row("Name", "Age", "City")}${row("Anna", " ", "Oslo")}${row("", "20", "")}${row("", "", "")}</table>`;
    expect(read(table)).toEqual(["Name\tAge\tCity", "Anna\t\tOslo", "\t20\t"]);
    // One that only lays out a page.
    expect(read(`<table>${row("", "Text", "")}${row("", "More", "")}</table>`)).toEqual(["Text", "More"]);
  });

  it("leaves out what a table hides", () => {
    const hidden = '<tr style="display: none"><td>secret</td><td>x</td></tr><tr hidden><td>secret</td></tr>';
    const cells = '<td>a</td><td style="mso-hide: all">secret</td><td hidden>secret</td><td>b</td>';
    expect(read(`<table><tbody>${hidden}<tr>${cells}</tr></tbody><tbody hidden><tr><td>secret</td></tr></tbody></table>`)).toEqual(
      ["a\tb"],
    );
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
    const page = fromHtml('<a href="https://a.example" title="A">x</a>');
    expect(page[0]?.runs).toEqual([]);
  });

  it("keeps the web addresses of links that Lexi copied, which other programs see too", () => {
    const text = 'See [the *tides*](https://a.example/?a=1&b=2 "Of \\"May\\"") and [[Mara|her]].\n';
    expect(throughClipboard(text)).toBe(text);
    const ed = Editor.fromMarkdown("[a](https://a.example)\n");
    const [block] = JSON.parse(ed.blocks()) as Array<BlockContent & { id: number }>;
    ed.setSelection(block!.id, 0, block!.id, 1);
    expect(toHtml(selectedBlocks(ed))).toContain('<a href="https://a.example">a</a>');
  });
});
