// Helpers for the input tests. Keys go through WebDriver actions, so the webview
// receives them as trusted key presses, the same kind a person typing produces.

import { browser, $ } from "@wdio/globals";
import { Key } from "webdriverio";

export { Key };

export const editor = () => $('.current .editor');

/** Shows a part of the Information pane: "details", "style" or "moments". */
export async function showPart(part) {
  await $(`#information-${part}`).waitForDisplayed({ timeout: 30_000 });
  await $(`#information-${part}`).click();
}

/** Waits for the engine, opens an empty document and puts the caret in it. */
export async function emptyDocument() {
  const empty = await $("button=Empty");
  await empty.waitForClickable({ timeout: 30_000 });
  if (process.env.LEXI_E2E_HALF === "right") await splitWindow();
  await empty.click();
  await editor().click();
  await expectMarkdown("");
}

/** The label of what has the focus; "Document" for the page of either half. */
export const focused = () =>
  browser.execute(() => document.activeElement?.getAttribute("aria-label")?.replace(/^(Document) in .*/, "$1") ?? null);

/** Goes on in the right half of the window, for the suites in specs/right. */
async function splitWindow() {
  const isSplit = () => browser.execute(() => document.querySelector('.half.current[data-half="1"]') !== null);
  if (await isSplit()) return;
  const tabs = () => browser.execute(() => document.querySelectorAll("[data-tab]").length);
  for (const count of [1, 2]) {
    await press("n", { ctrl: true });
    await browser.waitUntil(async () => (await tabs()) === count);
  }
  await press(Key.F4);
  await browser.waitUntil(isSplit);
  // Room for the page. Not to be kept for the suites after this one.
  const isHidden = () => browser.execute(() => document.querySelector(".explorer").getClientRects().length === 0);
  if (!(await isHidden())) await press(Key.F8);
  await browser.waitUntil(isHidden);
  await browser.execute(() => localStorage.removeItem("lexi.pane.explorer"));
}

const graphemes = new Intl.Segmenter("en", { granularity: "grapheme" });

/**
 * Types text as one key press (down, then up) per character. `browser.keys` is
 * not used: it presses all the keys before releasing any, so a repeated letter
 * arrives while the key is still down and the webview ignores it.
 */
export async function type(text) {
  let action = browser.action("key");
  for (const { segment } of graphemes.segment(text)) action = action.down(segment).up(segment);
  await action.perform();
}

/**
 * Inserts text the way an emoji picker or an input method commits it: a
 * `beforeinput` of type `insertText` at the selection. For emoji the drivers
 * do not accept as a key press: WebKitWebDriver drops characters outside the
 * Basic Multilingual Plane and refuses sequences joined with zero-width joiners.
 */
export async function insertText(text) {
  await browser.execute((data) => {
    const host = document.querySelector('.current .editor');
    host?.dispatchEvent(
      new InputEvent("beforeinput", { inputType: "insertText", data, bubbles: true, cancelable: true }),
    );
  }, text);
}

/**
 * Presses one key, with modifiers held down around it. `ctrl` is Ctrl on
 * Windows and Linux, the only systems the tests run on.
 */
export async function press(key, { shift = false, ctrl = false, alt = false, times = 1 } = {}) {
  for (let i = 0; i < times; i++) {
    let action = browser.action("key");
    if (ctrl) action = action.down(Key.Ctrl);
    if (alt) action = action.down(Key.Alt);
    if (shift) action = action.down(Key.Shift);
    action = action.down(key).up(key);
    if (shift) action = action.up(Key.Shift);
    if (alt) action = action.up(Key.Alt);
    if (ctrl) action = action.up(Key.Ctrl);
    await action.perform();
  }
}

/** The webview's selected text. */
export async function selectedText() {
  return browser.execute(() => document.getSelection()?.toString() ?? "");
}

/**
 * The engine's Markdown from the debug panel, or null while it is not yet made
 * from the document's latest revision (it is refreshed 250 ms after a change).
 * Without the revision check, an expectation that matches the text from before
 * the last key presses would pass before they took effect.
 */
async function shownMarkdown() {
  return browser.execute(() => {
    const box = Array.from(document.querySelectorAll("label"))
      .find((l) => l.textContent?.includes("Show Markdown"))
      ?.querySelector("input");
    if (box instanceof HTMLInputElement && !box.checked) box.click();
    const panel = document.querySelector('[aria-label="Debug panel"]');
    const output = document.querySelector('[aria-label="Document Markdown"]');
    if (!(panel instanceof HTMLElement) || !(output instanceof HTMLElement)) return null;
    if (output.dataset.revision !== panel.dataset.revision) return null;
    return output.textContent;
  });
}

/**
 * Waits until the document's Markdown is `expected`, or matches it if it is a
 * regular expression, and fails with the last one seen.
 */
export async function expectMarkdown(expected) {
  // Not browser.waitUntil: it reads the wall clock, which WSL sets back or forward by
  // seconds now and then, so it could give up at once.
  const end = performance.now() + 3_000;
  const matches = (text) => (expected instanceof RegExp ? text !== null && expected.test(text) : text === expected);
  let last = await shownMarkdown();
  while (!matches(last)) {
    if (performance.now() > end) {
      const wanted = expected instanceof RegExp ? String(expected) : JSON.stringify(expected);
      throw new Error(`Markdown was ${JSON.stringify(last)}, expected ${wanted}`);
    }
    await new Promise((resolve) => setTimeout(resolve, 100));
    last = await shownMarkdown();
  }
}

/**
 * Plays a committed composition as an input method sends it, and writes the
 * text at the caret as the webview would. No test driver can drive a real input
 * method, so the events are synthetic; the view's handling of them is real.
 *
 * - `start`: send compositionstart first (most input methods).
 * - `beforeinput`: send `beforeinput` of type insertFromComposition before the
 *   text is written. WebKitGTK with Fcitx under WSLg sends only that and
 *   compositionend (M1 gate, row 5).
 */
export async function commitComposition(data, { start = false, beforeinput = true } = {}) {
  await browser.execute(
    (data, start, beforeinput) => {
      const host = document.querySelector('.current .editor');
      if (!host) throw new Error("no editor");
      if (start) host.dispatchEvent(new CompositionEvent("compositionstart", { data: "", bubbles: true }));
      if (beforeinput) {
        host.dispatchEvent(
          new InputEvent("beforeinput", {
            inputType: "insertFromComposition",
            data,
            isComposing: true,
            bubbles: true,
            cancelable: false,
          }),
        );
      }
      const sel = document.getSelection();
      const node = sel?.focusNode;
      const offset = sel?.focusOffset ?? 0;
      if (!sel || !node) throw new Error("no caret");
      if (node.nodeType === Node.TEXT_NODE) {
        node.insertData(offset, data);
        sel.collapse(node, offset + data.length);
      } else {
        const text = document.createTextNode(data);
        node.insertBefore(text, node.childNodes[offset] ?? null);
        sel.collapse(text, data.length);
      }
      host.dispatchEvent(new CompositionEvent("compositionend", { data, bubbles: true }));
    },
    data,
    start,
    beforeinput,
  );
}
