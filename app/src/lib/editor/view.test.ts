/// <reference types="node" />
// @vitest-environment happy-dom
// The view with the real engine; needs the package built first (`pnpm wasm`). What
// depends on a real webview is in app/e2e.

import { readFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { Editor, loadEngineFromBytes } from "../engine";
import { EditorView } from "./view";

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
