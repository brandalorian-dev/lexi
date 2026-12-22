/// <reference types="node" />
// @vitest-environment happy-dom
// The view with the real engine; needs the package built first (`pnpm wasm`). What
// depends on a real webview is in app/e2e.

import { readFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { Editor, loadEngineFromBytes, type FindQuery } from "../engine";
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
