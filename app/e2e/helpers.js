// Helpers for the input tests. Keys go through WebDriver actions, so the webview
// receives them as trusted key presses, the same kind a person typing produces.

import { browser, $ } from "@wdio/globals";
import { Key } from "webdriverio";

export { Key };

export const editor = () => $('[aria-label="Document"]');

/** Waits for the engine, opens an empty document and puts the caret in it. */
export async function emptyDocument() {
  const empty = await $("button=Empty");
  await empty.waitForClickable({ timeout: 30_000 });
  await empty.click();
  await editor().click();
  await expectMarkdown("");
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
    const host = document.querySelector('[aria-label="Document"]');
    host?.dispatchEvent(
      new InputEvent("beforeinput", { inputType: "insertText", data, bubbles: true, cancelable: true }),
    );
  }, text);
}

/**
 * Presses one key, with modifiers held down around it. `ctrl` is Ctrl on
 * Windows and Linux, the only systems the tests run on.
 */
export async function press(key, { shift = false, ctrl = false, times = 1 } = {}) {
  for (let i = 0; i < times; i++) {
    let action = browser.action("key");
    if (ctrl) action = action.down(Key.Ctrl);
    if (shift) action = action.down(Key.Shift);
    action = action.down(key).up(key);
    if (shift) action = action.up(Key.Shift);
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
  let last = null;
  const matches = (text) => (expected instanceof RegExp ? text !== null && expected.test(text) : text === expected);
  try {
    await browser.waitUntil(async () => matches((last = await shownMarkdown())), {
      timeout: 3_000,
      interval: 100,
    });
  } catch {
    const wanted = expected instanceof RegExp ? String(expected) : JSON.stringify(expected);
    throw new Error(`Markdown was ${JSON.stringify(last)}, expected ${wanted}`);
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
      const host = document.querySelector('[aria-label="Document"]');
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
