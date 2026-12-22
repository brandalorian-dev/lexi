// Shortcuts and the webview's own keys (M2_PLAN section 3.1).

import { browser, expect, $ } from "@wdio/globals";
import { emptyDocument, expectMarkdown, Key, press, type } from "../helpers.js";

const panel = () => $('[aria-label="Debug panel"]');

describe("Shortcuts", () => {
  beforeEach(async () => {
    await emptyDocument();
  });

  it("formats a selection with Ctrl+B, Ctrl+I and Ctrl+U", async () => {
    await type("word");
    await press(Key.Home, { shift: true });
    await press("b", { ctrl: true });
    await expectMarkdown("**word**\n");
    await press("b", { ctrl: true });
    await press("i", { ctrl: true });
    await expectMarkdown("*word*\n");
    await press("i", { ctrl: true });
    await press("u", { ctrl: true });
    await expectMarkdown("<u>word</u>\n");
  });

  it("sets styles, alignment and scene breaks", async () => {
    await type("one");
    await press("2", { ctrl: true, alt: true });
    await expectMarkdown("## one\n");
    await press("q", { ctrl: true, shift: true });
    await expectMarkdown("> one\n");
    await press("0", { ctrl: true, alt: true });
    await press("e", { ctrl: true });
    await expectMarkdown("<!-- center -->\none\n");
    await press("l", { ctrl: true });
    await press(Key.Enter, { ctrl: true });
    await type("two");
    await expectMarkdown("one\n\n***\n\ntwo\n");
    await press(Key.Home, { shift: true });
    await press("x", { ctrl: true, shift: true });
    await expectMarkdown("one\n\n***\n\n~~two~~\n");
  });

  it("shows and hides the debug panel without touching the document", async () => {
    await type("kept");
    await press("d", { ctrl: true, shift: true });
    await panel().waitForExist({ reverse: true });
    await type("!");
    await press("d", { ctrl: true, shift: true });
    await panel().waitForExist();
    await expectMarkdown("kept!\n");
  });

  it("stops the webview's own keys", async () => {
    await type("safe");
    // Cancelling is checked as well as the document: driver key presses may not
    // reach the webview's own shortcuts, so surviving them proves little alone.
    await browser.execute(() => {
      window.leaked = [];
      window.addEventListener("keydown", (e) => {
        if (!["Control", "Shift", "Alt"].includes(e.key)) window.leaked.push([e.key, e.defaultPrevented]);
      });
    });
    const keys = [
      [Key.F5],
      [Key.F7],
      ["r", { ctrl: true }],
      ["r", { ctrl: true, shift: true }],
      ["g", { ctrl: true }],
      ["p", { ctrl: true }],
      ["-", { ctrl: true }],
      ["=", { ctrl: true }],
      ["0", { ctrl: true }],
      // These open Lexi's own find bar, not the webview's.
      [Key.F3],
      ["f", { ctrl: true }],
      ["h", { ctrl: true }],
    ];
    for (const [key, modifiers] of keys) await press(key, modifiers);
    // Undefined if the page was reloaded.
    const seen = await browser.execute(() => window.leaked);
    expect(seen).toHaveLength(keys.length);
    expect(seen.filter(([, prevented]) => !prevented)).toEqual([]);
    await expect($('[role="search"]')).toBeExisting();
    await press(Key.Escape);
    await type("!");
    // Ctrl+R is Lexi's own key for aligning right.
    await expectMarkdown("<!-- right -->\nsafe!\n");
  });
});
