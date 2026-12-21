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
    const box = document.querySelector('input[type="checkbox"]');
    if (box instanceof HTMLInputElement && !box.checked) box.click();
    const panel = document.querySelector('[aria-label="Debug panel"]');
    const output = document.querySelector('[aria-label="Document Markdown"]');
    if (!(panel instanceof HTMLElement) || !(output instanceof HTMLElement)) return null;
    if (output.dataset.revision !== panel.dataset.revision) return null;
    return output.textContent;
  });
}

/** Waits until the document's Markdown is `expected`, and fails with the last one seen. */
export async function expectMarkdown(expected) {
  let last = null;
  try {
    await browser.waitUntil(async () => (last = await shownMarkdown()) === expected, {
      timeout: 3_000,
      interval: 100,
    });
  } catch {
    throw new Error(
      `Markdown was ${JSON.stringify(last)}, expected ${JSON.stringify(expected)}`,
    );
  }
}
