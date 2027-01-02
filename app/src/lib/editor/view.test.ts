/// <reference types="node" />
// @vitest-environment happy-dom
// The view with the real engine; needs the package built first (`pnpm wasm`). What
// depends on a real webview is in app/e2e.

import { bondOf, takeNow } from "../details";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { Editor, Keywords, loadEngineFromBytes, selection, styleFrom, type FindQuery } from "../engine";
import { OpenDocument } from "./document";
import { HOVER_MS, type PageLinks } from "./linking";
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
    expect(doc.textLinks()).toEqual(["Mara", "Tom"]);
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

  it("tells of its changes, and undoes them without a page", () => {
    const doc = new OpenDocument("one\n\ntwo\n");
    view.show(doc);
    view.placeCaret("end");
    view.paste({ html: "", text: "!" });
    view.show(null);
    let told = 0;
    const stop = doc.watch(() => told++);
    expect(doc.changeMetadata((ed, now) => ed.insertText(" Youth", now))).toBeNull();
    expect(doc.textBlocks().map((b) => b.text)).toEqual(["one", "two! Youth"]);
    expect(doc.changeMetadata((ed, now) => ed.setSummary("x", now))).toBeNull();
    expect(told).toBe(2);
    // Only what the user cannot see in a view has to be shown.
    expect(doc.undo()).toBe(false);
    expect(doc.metadata?.summary).toBeNull();
    expect(doc.undo()).toBe(true);
    expect(doc.markdown()).toBe("one\n\ntwo!\n");
    view.show(doc);
    expect(host.textContent).toContain("two!");
    expect(host.textContent).not.toContain("Youth");
    view.show(null);
    expect([doc.undo(), doc.canUndo, doc.undo()]).toEqual([true, false, false]);
    expect(doc.spot?.caret.block).toBe(1);
    expect(doc.redo()).toBe(true);
    stop();
    const before = told;
    doc.redo();
    expect(told).toBe(before);
  });

  it("has a change of the style shown that is undone without a page", () => {
    const doc = new OpenDocument("one\n\ntwo\n");
    view.show(doc);
    view.placeCaret("end");
    expect(view.setStyle("size", "14pt")).toBeNull();
    view.show(null);
    expect(doc.undo()).toBe(true);
    expect(doc.spot?.caret.block).toBe(1);
    view.show(doc);
    expect(host.style.getPropertyValue("--size")).toBe("12pt");
    view.show(null);
    expect(doc.redo()).toBe(true);
    view.show(doc);
    expect(host.style.getPropertyValue("--size")).toBe("14pt");
  });

  it("has nothing to undo after the engine crashed", () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    const doc = new OpenDocument("one\n");
    const crash = (): never => {
      throw new Error("recursive use of an object");
    };
    const crashed = (["canUndo", "canRedo", "undo", "redo"] as const).map((name) =>
      vi.spyOn(Editor.prototype, name).mockImplementation(crash),
    );
    expect([doc.canUndo, doc.canRedo, doc.undo(), doc.redo()]).toEqual([false, false, false, false]);
    for (const spy of crashed) spy.mockRestore();
  });

  it("takes a value from a field of its panels without a page, and from no other", () => {
    const doc = new OpenDocument("one\n");
    const panel = document.createElement("div");
    panel.dataset.typesOn = "";
    const field = panel.appendChild(document.createElement("input"));
    document.body.append(panel);
    let taken = 0;
    field.addEventListener("change", () => taken++);
    field.focus();
    doc.commitField();
    expect(taken).toBe(0);
    doc.watch(() => {}, panel);
    doc.commitField();
    expect(taken).toBe(1);
    // What Enter has taken already is not said again, until something else is typed.
    takeNow(field);
    doc.commitField();
    expect(taken).toBe(2);
    field.value = "x";
    field.dispatchEvent(new Event("input"));
    doc.commitField();
    expect(taken).toBe(3);
    panel.remove();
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

describe("links in the text", () => {
  /** What the page has told of, in order. */
  let told: string[];
  let keys: string[];
  /** The card is to go. */
  let left: boolean;
  const input = (data: string, inputType = "insertText"): void => {
    for (const char of inputType === "insertText" ? data : [data]) {
      const e = new InputEvent("beforeinput", { inputType, data: char, bubbles: true, cancelable: true });
      e.getTargetRanges = () => [];
      host.dispatchEvent(e);
    }
  };
  const press = (key: string, more: KeyboardEventInit = {}): boolean => {
    const e = new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...more });
    host.dispatchEvent(e);
    return e.defaultPrevented;
  };
  const links = (hasFiles = true): PageLinks => ({
    hasFiles,
    queried(q) {
      const text = q ? `${q.name}${q.place}${q.words === null ? "" : `|${q.words}`}` : "closed";
      // The page can say the same once more when the webview tells of the caret.
      if (told.at(-1) !== text) told.push(text);
    },
    key: (key) => keys.includes(key),
    follow: ({ link, web }) => told.push(`follow ${link ?? web?.address}`),
    hovered: ({ link, web }) => told.push(`card ${link ?? web?.address}`),
    followMention: ({ entries }, word) => told.push(`follow ${word} ${entries}`),
    hoveredMention: ({ entries }, word) => told.push(`card ${word} ${entries}`),
    left: () => (left = true),
  });
  const put = (to: string, words: string): void => {
    const spot = view.linkSpot;
    if (spot) view.putLink(spot, to, words);
  };

  beforeEach(() => {
    told = [];
    keys = ["Enter", "Escape", "ArrowDown", "Tab"];
    view.links = links();
    view.load("");
    host.focus();
    told = [];
  });

  it("begin with two brackets, and what is typed looks for a file", () => {
    input("a [");
    expect(told).toEqual([]);
    input("[Ma");
    expect(told).toEqual(["", "M", "Ma"]);
    expect(view.linkSpot).toMatchObject({ start: 2, end: 6, text: "[[Ma" });
    put("Mara Voss", "Mara Voss");
    expect(told.at(-1)).toBe("closed");
    expect(view.linkSpot).toBeNull();
    // What follows does not belong to the link.
    input(" b");
    expect(view.markdown()).toBe("a [[Mara Voss]] b\n");
    view.undo();
    view.undo();
    expect(view.markdown()).toBe("a \\[\\[Ma\n");
    // The brackets are typed long since.
    expect(told.at(-1)).toBe("closed");
  });

  it("take a place and words, and leave quotes as they are typed", () => {
    input("[[Mara's#Youth|the \"girl\"");
    expect(told.at(-1)).toBe("Mara's#Youth|the \"girl\"");
  });

  it("open no list where there are no files, and none for brackets that the caret comes to", () => {
    view.links = links(false);
    input("[[M");
    expect(told).toEqual([]);
    view.links = links();
    press("ArrowLeft");
    view.paste({ html: "", text: "[[Ma" });
    expect(told).toEqual([]);
  });

  it("end the list with Escape, a line break, or without the brackets, and keep the text", () => {
    input("[[M");
    expect(press("Escape")).toBe(true);
    input("a");
    expect(told).toEqual(["", "M", "closed"]);
    expect(view.linkSpot).toBeNull();
    input(" [[");
    input("", "insertParagraph");
    expect(told.at(-1)).toBe("closed");
    input("[[");
    input("", "deleteContentBackward");
    expect(told.at(-1)).toBe("closed");
    expect(view.markdown()).toBe("\\[\\[Ma \\[\\[\n\n\\[\n");
  });

  it("give the list its keys, except those of an input method or with others held", () => {
    expect(press("ArrowDown")).toBe(false);
    input("[[M");
    expect(press("ArrowDown")).toBe(true);
    expect(press("ArrowDown", { shiftKey: true })).toBe(false);
    expect(press("Enter", { isComposing: true })).toBe(false);
    expect(press("Enter", { keyCode: 229 })).toBe(false);
    expect(press("Enter")).toBe(true);
    // Held down until the list has gone.
    keys = [];
    expect(press("Enter", { repeat: true })).toBe(true);
    // The list has nothing to choose.
    expect(press("Enter")).toBe(false);
  });

  it("are made by typing both ends, as one step of their own", async () => {
    input("[[Mara#Youth|her]]!");
    await Promise.resolve();
    expect(view.markdown()).toBe("[[Mara#Youth|her]]!\n");
    view.load("");
    input("a [[Mara#Youth|her]]");
    await Promise.resolve();
    expect(view.markdown()).toBe("a [[Mara#Youth|her]]\n");
    view.undo();
    expect(view.markdown()).toBe("a \\[\\[Mara#Youth\\|her\\]\\]\n");
    // Nothing that a link could say.
    input(" [[]]");
    await Promise.resolve();
    expect(view.markdown()).toContain("\\[\\[\\]\\]");
  });

  it("come where they were chosen, and the caret stays where the user writes by then", () => {
    input("a [[Ma");
    const spot = view.linkSpot!;
    expect(press("Enter")).toBe(true);
    expect(told.at(-1)).toBe("closed");
    input(" b");
    expect(told.at(-1)).toBe("closed");
    view.putLink(spot, "Mara Voss", "Mara Voss");
    input("c");
    expect(view.markdown()).toBe("a [[Mara Voss]] bc\n");
    view.load("");
    input("[[Ma");
    const above = view.linkSpot!;
    press("Escape");
    input("", "insertParagraph");
    input("b");
    view.putLink(above, "Mara", "Mara");
    input("c");
    expect(view.markdown()).toBe("[[Mara]]\n\nbc\n");
  });

  it("are not put where the text has changed meanwhile", () => {
    input("[[Ma");
    const spot = view.linkSpot!;
    input("r");
    view.selectAll();
    view.paste({ html: "", text: "[[Xa" });
    view.putLink(spot, "Mara", "Mara");
    expect(view.markdown()).toBe("\\[\\[Xa\n");
  });

  it("keep the selected words, change at the caret, and go without them", () => {
    view.load("one\n");
    view.selectAll();
    expect(view.selectedName).toBe("one");
    view.linkTo("Mara", "Mara");
    expect(view.markdown()).toBe("[[Mara|one]]\n");
    press("End");
    expect(view.isInLink).toBe(true);
    view.linkTo("https://a.example", "");
    expect(view.markdown()).toBe("[one](https://a.example)\n");
    view.followLink();
    view.showLink();
    expect(told.filter((t) => /^(follow|card)/.test(t))).toEqual(["follow https://a.example", "card https://a.example"]);
    view.removeLinks();
    expect(view.markdown()).toBe("one\n");
    expect(view.isInLink).toBe(false);
  });

  it("can be words of the Compendium, except in links and in the entry itself", () => {
    const words = new Keywords(["Mara", "Tom", "Tom"], Uint32Array.of(0, 1, 2), Uint8Array.of(2, 2, 2));
    view.load("Tom, [[Mara]] and Mara\n");
    press("Home", { ctrlKey: true });
    view.underline({ words, own: undefined, choice: "all" });
    expect(view.isInMention).toBe(true);
    view.followLink();
    const go = (text: string): void => view.find({ text, matchCase: true, wholeWords: true });
    go("Mara");
    // The first one is a link.
    expect(view.isInMention).toBe(false);
    view.findNext("next");
    view.showLink();
    expect(told.filter((t) => /^(follow|card)/.test(t))).toEqual(["follow Tom 1,2", "card Mara 0"]);
    go("and");
    expect(view.isInMention).toBe(false);
    view.findNext("next");
    go("Mara");
    view.findNext("next");
    view.underline({ words, own: 0, choice: "all" });
    expect(view.isInMention).toBe(false);
    view.underline(null);
    words.free();
  });

  it("goes through the places that name an entry, and begins again", () => {
    const words = new Keywords(["Mara", "Tom", "Red"], Uint32Array.of(0, 1, 0), Uint8Array.of(2, 2, 2));
    view.load("Mara and Tom\n\nTom, [[Mara]], Red\n\nMara\n");
    press("Home", { ctrlKey: true });
    const look = { words, own: undefined };
    const go = () => {
      const place = view.showMention(look, 0);
      return [place?.at, place?.of, view.selectedName];
    };
    expect([go(), go(), go(), go()]).toEqual([[1, 3, "Mara"], [2, 3, "Red"], [3, 3, "Mara"], [1, 3, "Mara"]]);
    expect(view.showMention(look, 5)).toBeNull();
    // Nothing has changed.
    expect(view.markdown()).toBe("Mara and Tom\n\nTom, [[Mara]], Red\n\nMara\n");
    words.free();
  });

  it("show in the page which lead nowhere, also when it is drawn again", () => {
    view.load("[[Ada]] [[Tom|**t**o]] [[Mara]] [w](https://a.example)\n");
    const marked = (name: string): string[] => Array.from(host.querySelectorAll(`.${name}`), (el) => el.textContent ?? "");
    expect(view.linkTargets()).toEqual(["Ada", "Tom", "Mara"]);
    view.setLinkTroubles(new Map([["Ada", "nowhere"], ["Tom", "unclear"]]));
    expect([marked("nowhere"), marked("unclear"), marked("web")]).toEqual([["Ada"], ["t", "o"], ["w"]]);
    input("x");
    expect([marked("nowhere"), marked("unclear")]).toEqual([["Ada"], ["t", "o"]]);
    view.setLinkTroubles(new Map());
    expect(marked("nowhere")).toEqual([]);
  });

  it("are followed by a click with Ctrl, which leaves the caret alone", () => {
    view.load("[[Ada]] b\n");
    host.focus();
    const link = host.querySelector(".link")!;
    const mouse = (type: string, ctrlKey: boolean): boolean => {
      const e = new MouseEvent(type, { bubbles: true, cancelable: true, ctrlKey, button: 0 });
      link.dispatchEvent(e);
      return e.defaultPrevented;
    };
    told = [];
    expect(mouse("mousedown", false)).toBe(false);
    mouse("click", false);
    expect(told).toEqual([]);
    expect(mouse("mousedown", true)).toBe(true);
    mouse("click", true);
    expect(told.at(-1)).toBe("follow Ada");
  });

  it("show their card once the mouse rests on them", () => {
    vi.useFakeTimers();
    try {
      view.load("[[Ada]] b\n");
      const move = (target: Element): boolean => target.dispatchEvent(new MouseEvent("mousemove", { bubbles: true }));
      const link = host.querySelector(".link")!;
      told = [];
      move(link);
      vi.advanceTimersByTime(HOVER_MS - 1);
      expect(told).not.toContain("card Ada");
      move(link);
      vi.advanceTimersByTime(1);
      expect(told).toEqual(["card Ada"]);
      left = false;
      press("a");
      expect(left).toBe(true);
      move(link);
      move(host);
      vi.advanceTimersByTime(HOVER_MS);
      expect(told).toEqual(["card Ada"]);
    } finally {
      vi.useRealTimers();
    }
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

  it("come back with their caret in a page that has the focus and keeps it", () => {
    const first = new OpenDocument("one\n\ntwo\n");
    const second = new OpenDocument("three\n");
    view.show(first);
    host.focus();
    const id = Number(view.blockElements().at(-1)!.dataset.blockId);
    first.editor!.setSelection(id, 3, id, 3);
    view.show(second);
    view.show(first, false);
    // As the webview tells of its selection.
    document.dispatchEvent(new Event("selectionchange"));
    const sel = document.getSelection()!;
    expect(host.lastElementChild!.contains(sel.anchorNode)).toBe(true);
    view.paste({ html: "", text: "!" });
    expect(first.markdown()).toBe("one\n\ntwo!\n");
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
