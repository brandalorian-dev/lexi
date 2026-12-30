/// <reference types="node" />
// @vitest-environment happy-dom
// The view with the real engine; needs the package built first (`pnpm wasm`). What
// depends on a real webview is in app/e2e.

import { bondOf } from "../details";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { Editor, loadEngineFromBytes, selection, styleFrom, type FindQuery } from "../engine";
import { OpenDocument } from "./document";
import { EditorView, NO_STATS, type ViewStats } from "./view";

let host: HTMLElement;
let view: EditorView;

beforeAll(() => {
  loadEngineFromBytes(readFileSync(join(process.cwd(), "src/lib/engine/pkg/lexi_wasm_bg.wasm")));
});

beforeEach(() => {
  document.body.innerHTML = '<div><div id="host" contenteditable="true" tabindex="0"></div><div id="caret"></div></div>';
  host = document.getElementById("host") as HTMLElement;
  view = new EditorView(host, document.getElementById("caret") as HTMLElement, () => {});
  view.load("one\n");
});

afterEach(() => {
  vi.restoreAllMocks();
  view.destroy();
});

describe("the word count", () => {
  it("follows the text and the selection", () => {
    let stats: ViewStats = NO_STATS;
    view.destroy();
    view = new EditorView(host, document.getElementById("caret") as HTMLElement, (s) => (stats = s));
    expect(stats.words).toBeNull();
    view.load("one two\n\nthree\n");
    expect(stats.words).toEqual({ total: 3, selected: null });
    view.selectAll();
    expect(stats.words).toEqual({ total: 3, selected: 3 });
    view.paste({ html: "", text: "a—b" });
    expect(stats.words).toEqual({ total: 2, selected: null });
    view.undo();
    expect(stats.words).toEqual({ total: 3, selected: 3 });
    view.show(null);
    expect(stats.words).toBeNull();
  });
});

describe("the style of a project", () => {
  it("shows where the file has none of its own, and is no change", () => {
    const shown = (name: string): string => host.style.getPropertyValue(name);
    const doc = new OpenDocument("---\nstyle:\n  size: 10pt\n---\n\none\n");
    const { revision } = doc;
    doc.setDefaults({ size: "14pt", indent: "1in" });
    view.show(doc);
    expect([shown("--size"), shown("--indent")]).toEqual(["10pt", "72pt"]);
    doc.setDefaults({ size: "15pt" });
    expect([shown("--size"), shown("--indent")]).toEqual(["10pt", "14.4pt"]);
    expect(doc.revision).toBe(revision);
    expect(view.resetStyle()).toBeNull();
    expect(shown("--size")).toBe("15pt");
    expect(view.markdown()).toBe("one\n");
    // Another version of the text goes on following it.
    doc.reload("two\n");
    expect(shown("--size")).toBe("15pt");
    expect(styleFrom({ size: "15pt" })).toMatchObject({ size: 15, lineSpacing: 1.25, isDefault: true });
  });
});

describe("what a file says about itself", () => {
  it("changes in one step each, without a page too", () => {
    let stats: ViewStats = NO_STATS;
    view.destroy();
    view = new EditorView(host, document.getElementById("caret") as HTMLElement, (s) => (stats = s));
    const text = "---\ntags:\n  - a\n---\n\n[[Mara]] [[Tom|he]] [[Mara]]\n";
    const doc = new OpenDocument(text);
    view.show(doc);
    expect(stats.metadata).toMatchObject({ summary: null, tags: ["a"], links: [], problem: null });
    expect(view.textLinks()).toEqual(["Mara", "Tom"]);
    const { metadata } = stats;
    view.paste({ html: "", text: "x" });
    // The same one, so that nothing is worked out again for a key press.
    expect(stats.metadata).toBe(metadata);
    view.undo();
    expect(view.changeMetadata((ed, now) => ed.setSummary("One\ntwo", now))).toBeNull();
    expect(view.changeMetadata((ed, now) => ed.setWords("tags", ["a", "b"], now))).toBeNull();
    for (const name of ["Mara", "Tom", "Mara"]) view.changeMetadata((ed, now) => ed.addLink(name, undefined, now));
    expect(stats.metadata).toMatchObject({ summary: "One\ntwo", tags: ["a", "b"] });
    expect(doc.changeLinks(["Mara"], bondOf("near"), { into: null })).toBeNull();
    expect(stats.metadata?.links).toHaveLength(3);
    expect(doc.changeLinks(["Mara"], bondOf(null), { into: null })).toBeNull();
    expect(stats.metadata?.links).toEqual([{ target: "Tom", kind: null, note: null, after: null, until: null }]);
    view.undo();
    expect(stats.metadata?.links).toHaveLength(3);

    view.show(null);
    let changes = 0;
    doc.onChange = () => changes++;
    const { revision } = doc;
    expect(doc.changeLinks(["Tom"], bondOf(null), { into: null })).toBeNull();
    expect([changes, doc.revision > revision]).toEqual([1, true]);
    expect(doc.metadata?.links.map((l) => l.target)).toEqual(["Mara", "Mara"]);
    expect(doc.changeLinks(["Mara"], bondOf(null), { note: "kind" })).toBeNull();
    expect(doc.metadata?.links.map((l) => l.note)).toEqual(["kind", "kind"]);
    expect(doc.changeLinks(["Mara"], bondOf(null), { note: "" })).toBeNull();
    doc.followLinks([["Mara", "Nora"]]);
    expect(doc.metadata?.links[0]?.target).toBe("Nora");
    view.show(doc);
    for (let i = 0; i < 8; i++) view.undo();
    expect(view.markdown()).toBe(text.replaceAll("[[Mara]]", "[[Nora|Mara]]"));
  });

  it("says why it cannot change", () => {
    const text = "---\na: b: c\n---\n\none\n";
    view.load(text);
    expect(view.changeMetadata((ed, now) => ed.setSummary("x", now))).toMatch(/header cannot be read/);
    const doc = new OpenDocument(text);
    expect(doc.metadata?.problem).toBe("invalid");
    expect(view.markdown()).toBe(text);
  });
});

describe("links that follow a file", () => {
  it("change in the page, in the undo history and in a document behind", () => {
    const doc = new OpenDocument("[[Mara]] ran.\n\nShe _and_ [[Mara|her]].\n");
    view.show(doc);
    view.paste({ html: "", text: "x" });
    view.show(new OpenDocument("other\n"));
    const links: Array<[string, string]> = [["Mara", "Nora"]];
    expect(doc.linkNames()).toEqual(["Mara"]);
    const { revision } = doc;
    doc.followLinks(links);
    expect(doc.revision).not.toBe(revision);
    view.show(doc);
    expect(view.markdown()).toBe("x[[Nora|Mara]] ran.\n\nShe _and_ [[Nora|her]].\n");
    doc.followLinks([["Nora", "Mara"]]);
    expect(view.markdown()).toBe("x[[Mara]] ran.\n\nShe _and_ [[Mara|her]].\n");
    view.undo();
    expect(host.textContent).toBe("Mara ran.She and her.");
    expect(view.markdown()).toBe("[[Mara]] ran.\n\nShe _and_ [[Mara|her]].\n");
    expect(doc.explains("[[Mara]] a\n", "[[Nora|Mara]] a\n", links)).toBe(true);
    expect(doc.explains("[[Mara]] a\n", "[[Nora|Mara]] b\n", links)).toBe(false);
    // Two that were alike get their own back, and what can be undone stays.
    const before = view.markdown();
    view.paste({ html: "", text: "y" });
    expect(doc.takeLinks(before, "x\n")).toBe(false);
    expect(doc.takeLinks(before, "[[Mara]] ran.\n\nShe _and_ [[Other|her]].\n")).toBe(true);
    expect(view.markdown()).toContain("She _and_ [[Other|her]].\n");
    view.undo();
    expect(view.markdown()).toBe("[[Mara]] ran.\n\nShe _and_ [[Other|her]].\n");
  });
});

describe("the view", () => {
  it("draws the file's style and changes it", () => {
    const shown = (name: string): string => host.style.getPropertyValue(name);
    view.load('---\nstyle:\n  font: "A \\"B\\""\n  indent: 1in\n---\n\none\n');
    expect(shown("--font")).toBe('"A \\"B\\""');
    expect(shown("--indent")).toBe("72pt");
    expect(shown("--size")).toBe("12pt");
    expect(view.setStyle("size", "14pt")).toBeNull();
    expect(shown("--size")).toBe("14pt");
    expect(view.setStyle("size", "500pt")).toMatch(/cannot use/);
    expect(shown("--size")).toBe("14pt");
    view.undo();
    expect(shown("--size")).toBe("12pt");
    expect(view.resetStyle()).toBeNull();
    expect(view.markdown()).toBe("one\n");
    // The next document has its own style.
    view.load("two\n");
    expect(shown("--indent")).toBe("14.4pt");
  });

  it("says why a style cannot be changed", () => {
    const text = "---\na: b: c\n---\n\none\n";
    view.load(text);
    expect(view.setStyle("size", "14pt")).toMatch(/header cannot be read/);
    expect(view.markdown()).toBe(text);
  });

  it("stays at the caret when another version of the text is loaded, without taking the focus", () => {
    const doc = new OpenDocument("one\n\ntwo\n\nthree\n\nfour\n");
    view.show(doc);
    doc.comeBackTo({ caret: { block: 2, offset: 3 }, top: null });
    view.show(null);
    view.show(doc);
    host.blur();
    doc.reload("new\n\none\n\nchanged\n\nthree\n\nfour\n");
    expect(document.activeElement).not.toBe(host);
    expect(doc.spot?.caret).toEqual({ block: 3, offset: 3 });
    view.paste({ html: "", text: "!" });
    expect(view.markdown()).toBe("new\n\none\n\nchanged\n\nthr!ee\n\nfour\n");
    view.undo();
    view.undo();
    expect(view.markdown()).toBe("new\n\none\n\nchanged\n\nthree\n\nfour\n");
    // Also while it does not show.
    view.show(null);
    doc.reload("three\n");
    view.show(doc);
    expect(doc.spot?.caret.block).toBe(0);
  });

  it("takes the focus without an error after the engine crashed", () => {
    vi.spyOn(Editor.prototype, "selection").mockImplementation(() => {
      throw new Error("recursive use of an object");
    });
    const logged = vi.spyOn(console, "error").mockImplementation(() => {});
    expect(() => view.focus()).not.toThrow();
    expect(logged).toHaveBeenCalled();
  });

  it("improves what is typed, but not what a spelling correction or a paste puts in", () => {
    const input = (inputType: string, data: string): void => {
      const e = new InputEvent("beforeinput", { inputType, data, bubbles: true, cancelable: true });
      // happy-dom does not have it.
      e.getTargetRanges = () => [];
      host.dispatchEvent(e);
    };
    view.load("");
    host.focus();
    input("insertText", '"');
    input("insertText", "a--");
    expect(view.markdown()).toBe("“a—\n");
    view.undo();
    expect(view.markdown()).toBe("“a--\n");
    input("insertReplacementText", "'");
    expect(view.markdown()).toBe("“a--'\n");
    view.paste({ html: "", text: "..." });
    expect(view.markdown()).toBe("“a--'...\n");
    view.typingAids = false;
    input("insertText", '"');
    expect(view.markdown()).toBe("“a--'...\"\n");
  });

  it("keeps the selected text when the clipboard has no text to paste", () => {
    const paste = (text: string): void => {
      const e = new Event("paste", { bubbles: true, cancelable: true });
      Object.assign(e, { clipboardData: { getData: () => text } });
      host.dispatchEvent(e);
    };
    host.focus();
    view.selectAll();
    paste("");
    expect(view.markdown()).toBe("one\n");
    paste("two");
    expect(view.markdown()).toBe("two\n");
  });

  it("ignores Enter held down since before it had the focus", () => {
    const enter = (repeat: boolean): boolean => {
      const e = new KeyboardEvent("keydown", { key: "Enter", repeat, bubbles: true, cancelable: true });
      host.dispatchEvent(e);
      return e.defaultPrevented;
    };
    expect(enter(true)).toBe(true);
    expect(enter(false)).toBe(false);
    expect(enter(true)).toBe(false);
    host.dispatchEvent(new FocusEvent("blur"));
    expect(enter(true)).toBe(true);
  });
});

describe("several documents", () => {
  const blocks = (): string[] => Array.from(host.children, (el) => el.textContent ?? "");

  it("come back with their undo history, selection and style", () => {
    const first = new OpenDocument("---\nstyle:\n  size: 9pt\n---\n\none\n");
    const second = new OpenDocument("two\n");
    let changes = 0;
    first.onChange = () => changes++;
    view.show(first);
    expect(changes).toBe(0);
    view.selectAll();
    view.paste({ html: "", text: "changed" });
    view.selectAll();
    expect(changes).toBe(1);
    const { revision } = view;

    view.show(second);
    expect(blocks()).toEqual(["two"]);
    expect(host.style.getPropertyValue("--size")).toBe("12pt");
    expect(view.revision).not.toBe(revision);
    view.paste({ html: "", text: "2 " });
    expect(second.markdown()).toBe("2 two\n");
    expect(changes).toBe(1);
    // A document that is not shown can still be saved.
    expect(first.markdown()).toContain("changed");

    view.show(first);
    expect(view.revision).toBe(revision);
    expect(blocks()).toEqual(["changed"]);
    expect(host.style.getPropertyValue("--size")).toBe("9pt");
    expect(view.findable).toBe("changed");
    view.undo();
    expect(blocks()).toEqual(["one"]);
    second.destroy();
  });

  it("can be loaded again while another one is shown", () => {
    const first = new OpenDocument("one\n");
    const second = new OpenDocument("two\n");
    view.show(first);
    view.show(second);
    first.load("new\n");
    expect(blocks()).toEqual(["two"]);
    view.show(first);
    expect(blocks()).toEqual(["new"]);
    second.destroy();
  });

  it("come back to the caret after Lexi was closed", () => {
    const first = new OpenDocument("one\n\ntwo 😀\n\n***\n");
    view.show(first);
    const ids = view.blockElements().map((el) => Number(el.dataset.blockId));
    first.editor?.setSelection(ids[1]!, 6, ids[1]!, 6);
    const spot = first.spot;
    expect(spot).toEqual({ caret: { block: 1, offset: 6 }, top: null });
    view.show(null);
    expect(first.spot).toEqual(spot);

    const back = (text: string, caret: { block: number; offset: number }) => {
      const doc = new OpenDocument(text);
      doc.comeBackTo({ caret, top: null });
      expect(doc.spot?.caret).toEqual(caret);
      view.show(doc);
      return doc.spot?.caret;
    };
    expect(back("one\n\ntwo 😀\n", { block: 1, offset: 6 })).toEqual({ block: 1, offset: 6 });
    // The text changed meanwhile: as near as it goes, and not inside a character.
    expect(back("one\n\ntwo 😀\n", { block: 1, offset: 5 })).toEqual({ block: 1, offset: 4 });
    expect(back("one\n", { block: 7, offset: 9 })).toEqual({ block: 0, offset: 3 });
    expect(back("one\n\n***\n", { block: 1, offset: 9 })).toEqual({ block: 1, offset: 0 });
  });

  it("leave an empty page when none is shown", () => {
    let stats: ViewStats = NO_STATS;
    view.destroy();
    view = new EditorView(host, document.getElementById("caret") as HTMLElement, (s) => (stats = s));
    const doc = new OpenDocument("one\n");
    view.show(doc);
    expect(host.hidden).toBe(false);
    view.show(null);
    expect(host.hidden).toBe(true);
    expect(blocks()).toEqual([]);
    expect(stats).toMatchObject({ blocks: 0, selection: null, style: null, revision: 0 });
    view.selectAll();
    view.undo();
    doc.destroy();
  });

  it("still show their text after the engine crashed", () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    const crashed = new OpenDocument("one\n");
    const other = new OpenDocument("two\n");
    view.show(crashed);
    view.show(other);
    const selection = vi.spyOn(Editor.prototype, "selection").mockImplementation(() => {
      throw new Error("recursive use of an object");
    });
    view.show(crashed);
    expect(blocks()).toEqual(["one"]);
    selection.mockRestore();
    view.show(other);
    expect(blocks()).toEqual(["two"]);
    crashed.destroy();
  });

  it("are each searched for what the find bar looks for", () => {
    let stats: ViewStats = NO_STATS;
    view.destroy();
    view = new EditorView(host, document.getElementById("caret") as HTMLElement, (s) => (stats = s));
    const first = new OpenDocument("one one\n");
    const second = new OpenDocument("one\n");
    view.show(first);
    view.find({ text: "one", matchCase: false, wholeWords: false });
    expect(stats.find?.count).toBe(2);
    view.show(second);
    expect(stats.find?.count).toBe(1);
    first.destroy();
  });

  it("keep their caret when they are shown without the focus", () => {
    const [first, second] = [new OpenDocument("one\n"), new OpenDocument("another\n")];
    second.editor!.setSelection(1, 4, 1, 4);
    view.show(first);
    // As Chromium leaves it when the focus goes to the Explorer.
    host.blur();
    const sel = document.getSelection()!;
    sel.collapse(host.querySelector("p")!.firstChild, 2);
    // It moves to the start of the page, which the webview then reports.
    const attached = vi.spyOn(host, "replaceChildren");
    attached.mockImplementation((...nodes) => {
      while (host.firstChild) host.firstChild.remove();
      host.append(...nodes);
      sel.collapse(host, 0);
    });
    view.show(second, false);
    document.dispatchEvent(new Event("selectionchange"));
    expect(selection(second.editor!).head).toEqual({ block: 1, offset: 4 });
    expect(document.activeElement).not.toBe(host);
    view.focus();
    expect(sel.anchorOffset).toBe(4);
  });
});

describe("find", () => {
  const query = (text: string, more = {}): FindQuery => ({ text, matchCase: false, wholeWords: false, ...more });
  const selected = (): string => view.findable;
  let stats: ViewStats = NO_STATS;

  beforeEach(() => {
    view.destroy();
    view = new EditorView(host, document.getElementById("caret") as HTMLElement, (s) => (stats = s));
    view.load("one two one\n\n- one\n\nOne\n");
  });

  it("counts the matches and goes round through them", () => {
    view.find(query("one"));
    expect(stats.find).toEqual({ count: 3, current: 1 });
    view.findNext("next");
    view.findNext("next");
    expect(stats.find).toEqual({ count: 3, current: 3 });
    expect(selected()).toBe("One");
    view.findNext("next");
    expect(stats.find?.current).toBe(1);
    view.findNext("previous");
    expect(stats.find?.current).toBe(3);
    view.findNext("previous");
    expect(stats.find?.current).toBe(2);
    view.find(query("one", { matchCase: true }), false);
    expect(stats.find).toEqual({ count: 2, current: 2 });
    view.find(query("none"));
    expect(stats.find).toEqual({ count: 0, current: null });
    view.findNext("next");
    view.find(null);
    expect(stats.find).toBeNull();
  });

  it("stays on the match while more of it is typed", () => {
    view.load("on one only\n");
    for (const text of ["o", "on", "onl"]) view.find(query(text));
    expect(selected()).toBe("onl");
    view.find(query("on"));
    expect(stats.find).toEqual({ count: 3, current: 3 });
  });

  it("keeps the matches up to date with the text", () => {
    view.find(query("one"), false);
    view.paste({ html: "", text: "one " });
    expect(stats.find?.count).toBe(4);
    view.undo();
    expect(stats.find?.count).toBe(3);
    view.selectAll();
    view.paste({ html: "", text: "x" });
    expect(stats.find?.count).toBe(0);
    view.load("one\n");
    expect(stats.find?.count).toBe(1);
  });

  it("replaces the selected match and goes on to the next", () => {
    view.find(query("one"), false);
    // Nothing is selected yet, so nothing is replaced.
    view.replace("six one");
    expect(stats.find?.current).toBe(1);
    view.replace("six one");
    expect(view.markdown()).toBe("six one two one\n\n- one\n\nOne\n");
    expect(stats.find).toEqual({ count: 3, current: 2 });
  });

  it("replaces all in one undo step", () => {
    view.find(query("one"));
    expect(view.replaceAll(query("one"), "1")).toBe(3);
    expect(view.markdown()).toBe("1 two 1\n\n- one\n\n1\n");
    view.undo();
    expect(view.markdown()).toBe("one two one\n\n- one\n\nOne\n");
    expect(stats.find?.count).toBe(3);
  });

  it("leaves the focus in the find bar", () => {
    const bar = document.createElement("div");
    bar.dataset.keepsFocus = "";
    const field = bar.appendChild(document.createElement("input"));
    document.body.append(bar);
    field.focus();
    view.find(query("one"));
    view.replace("two");
    view.replaceAll(query("one"), "three");
    expect(document.activeElement).toBe(field);
  });
});
