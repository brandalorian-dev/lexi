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
  it("takes the focus without an error after the engine crashed", () => {
    vi.spyOn(Editor.prototype, "selection").mockImplementation(() => {
      throw new Error("recursive use of an object");
    });
    const logged = vi.spyOn(console, "error").mockImplementation(() => {});
    expect(() => view.focus()).not.toThrow();
    expect(logged).toHaveBeenCalled();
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
