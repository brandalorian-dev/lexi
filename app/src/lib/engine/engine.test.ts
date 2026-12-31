/// <reference types="node" />
// Loads the real WebAssembly engine in Node and drives it through the wrapper.
// Needs the package built first: `pnpm wasm`.

import { readFileSync } from "node:fs";
import { beforeAll, describe, expect, it } from "vitest";
import {
  Editor,
  blocks,
  engineVersion,
  loadEngineFromBytes,
  selection,
  selectionState,
  setSelection,
  takeChanges,
  typingMarks,
} from "./index";

beforeAll(() => {
  loadEngineFromBytes(readFileSync(new URL("./pkg/lexi_wasm_bg.wasm", import.meta.url)));
});

describe("engine", () => {
  it("reports its version", () => {
    expect(engineVersion()).toMatch(/^\d+\.\d+\.\d+/);
  });

  it("loads text as paragraphs", () => {
    const ed = Editor.fromText("One.\n\nTwo.");
    expect(blocks(ed).map((b) => [b.kind, b.text])).toEqual([
      ["paragraph", "One."],
      ["paragraph", "Two."],
    ]);
  });

  it("types, formats and undoes with UTF-16 offsets", () => {
    const ed = Editor.fromText("a🙂");
    const id = blocks(ed)[0]!.id;
    takeChanges(ed);

    // "a🙂" is 3 UTF-16 units: the caret goes after the emoji.
    setSelection(ed, { anchor: { block: id, offset: 3 }, head: { block: id, offset: 3 } });
    ed.insertText("b", 0);
    expect(selection(ed).head).toEqual({ block: id, offset: 4 });

    const changes = takeChanges(ed);
    expect(changes.updated.map((b) => b.text)).toEqual(["a🙂b"]);
    expect(changes.order).toBeNull();

    setSelection(ed, { anchor: { block: id, offset: 1 }, head: { block: id, offset: 4 } });
    ed.toggleMark("bold", 100);
    expect(blocks(ed)[0]!.runs).toEqual([
      { start: 1, end: 4, bold: true, italic: false, underline: false, strikethrough: false, link: null, web: null },
    ]);
    // Text typed over the selection keeps its formatting.
    expect(typingMarks(ed).bold).toBe(true);

    expect(ed.undo()).toBe(true);
    expect(ed.undo()).toBe(true);
    expect(ed.plainText()).toBe("a🙂");
    expect(ed.canUndo()).toBe(false);
  });

  it("splits blocks and reports the new order", () => {
    const ed = Editor.fromText("onetwo");
    const id = blocks(ed)[0]!.id;
    takeChanges(ed);
    setSelection(ed, { anchor: { block: id, offset: 3 }, head: { block: id, offset: 3 } });
    ed.splitBlock(0);
    const changes = takeChanges(ed);
    expect(changes.order).toHaveLength(2);
    expect(blocks(ed).map((b) => b.text)).toEqual(["one", "two"]);
  });

  it("reads and writes Markdown", () => {
    const text = "# Title\n\n<!-- center -->\n*Centred* text\n\n- a list\n";
    const ed = Editor.fromMarkdown(text);
    expect(blocks(ed).map((b) => [b.kind, b.align, b.text])).toEqual([
      ["heading", "left", "Title"],
      ["paragraph", "center", "Centred text"],
      ["raw", "left", "- a list"],
    ]);
    expect(ed.markdown()).toBe(text);
    const title = blocks(ed)[0]!.id;
    setSelection(ed, { anchor: { block: title, offset: 5 }, head: { block: title, offset: 5 } });
    ed.insertText("!", 0);
    expect(ed.markdown()).toBe(text.replace("# Title", "# Title!"));
  });

  it("inserts a scene break and reports the state of the selection", () => {
    const ed = Editor.fromMarkdown("## One**two**\n");
    const id = blocks(ed)[0]!.id;
    setSelection(ed, { anchor: { block: id, offset: 3 }, head: { block: id, offset: 6 } });
    expect(selectionState(ed)).toEqual({
      bold: "all",
      italic: "none",
      underline: "none",
      strikethrough: "none",
      kinds: [{ kind: "heading", level: 2 }],
      aligns: ["left"],
      paragraphs: [],
      canUndo: false,
      canRedo: false,
    });
    setSelection(ed, { anchor: { block: id, offset: 3 }, head: { block: id, offset: 3 } });
    ed.insertSceneBreak(0);
    expect(blocks(ed).map((b) => b.kind)).toEqual(["heading", "sceneBreak", "heading"]);
    expect(selectionState(ed).canUndo).toBe(true);
  });

  it("copies the selection as one line per block", () => {
    const ed = Editor.fromText("one\rtwo🙂\r\nthree");
    const [a, b] = blocks(ed);
    setSelection(ed, { anchor: { block: a!.id, offset: 1 }, head: { block: b!.id, offset: 5 } });
    expect(ed.selectedText()).toBe("ne\ntwo🙂");
  });

  it("throws on bad input", () => {
    const ed = Editor.fromText("a🙂");
    const id = blocks(ed)[0]!.id;
    // Offset 2 is inside the emoji's surrogate pair.
    expect(() => ed.setSelection(id, 2, id, 2)).toThrow(/inside a character/);
    expect(() => ed.toggleMark("shiny", 0)).toThrow(/unknown mark/);
  });
});
