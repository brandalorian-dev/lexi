// Typing aids (M2_PLAN section 3.8), with real key presses, and writing before a block
// that starts the text.

import { $, browser, expect } from "@wdio/globals";
import { commitComposition, editor, emptyDocument, expectMarkdown, Key, press, type } from "../helpers.js";

const aids = () => $('[role="switch"][aria-label^="Smart punctuation"]');

/** The drivers press no Shift for a character: the key that types it needs it held down. */
const doubleQuote = () => press('"', { shift: true });

describe("Typing aids", () => {
  beforeEach(emptyDocument);

  it("curl quotes, and make dashes and ellipses", async () => {
    await type("'Don't,' she said--");
    await doubleQuote();
    await type("why...");
    await doubleQuote();
    await expectMarkdown("‘Don’t,’ she said—”why…”\n");
    await press(Key.Enter);
    await doubleQuote();
    await type("a");
    await expectMarkdown("‘Don’t,’ she said—”why…”\n\n“a\n");
  });

  it("give back what was typed with Ctrl+Z", async () => {
    await type("a--");
    await expectMarkdown("a—\n");
    await press("z", { ctrl: true });
    await expectMarkdown("a--\n");
    await type("b");
    await expectMarkdown("a--b\n");
  });

  it("work for a dead key", async () => {
    await type("don");
    await commitComposition("'", { start: true });
    await type("t");
    await expectMarkdown("don’t\n");
  });

  it("are switched off and on in the status bar, which is kept", async () => {
    await type("a");
    await aids().click();
    // The focus stays in the page.
    await type("'--...");
    await expectMarkdown("a'--...\n");
    await browser.refresh();
    await editor().waitForExist({ timeout: 30_000 });
    await emptyDocument();
    expect(await aids().getAttribute("aria-checked")).toBe("false");
    await aids().click();
    expect(await aids().getAttribute("aria-checked")).toBe("true");
    await type("'");
    await expectMarkdown("‘\n");
  });
});

describe("A scene break or raw block that starts the text", () => {
  beforeEach(async () => {
    await emptyDocument();
    await press(Key.Enter, { ctrl: true });
    await type("b");
    await expectMarkdown("***\n\nb\n");
  });

  const onBreak = () => browser.execute(() => document.querySelector(".caret-on")?.getAttribute("aria-label") ?? null);

  for (const key of ["ArrowUp", "ArrowLeft"]) {
    it(`gets text before it with ${key}`, async () => {
      await press(Key.Home, { ctrl: true });
      expect(await onBreak()).toBe("Scene break");
      await press(Key[key]);
      expect(await onBreak()).toBeNull();
      await type("a");
      await expectMarkdown("a\n\n***\n\nb\n");
      await press("z", { ctrl: true, times: 2 });
      await expectMarkdown("***\n\nb\n");
      // Only the block that starts the text does this.
      await press(Key.ArrowDown);
      await type("c");
      await expectMarkdown(/^\*\*\*\n\n(cb|bc)\n$/);
    });
  }

  /** A point above the scene break, and one at the end of the text below it. */
  const places = () =>
    browser.execute(() => {
      const el = document.querySelector(".current .block.sceneBreak");
      el.scrollIntoView({ block: "center" });
      const { x, y, width } = el.getBoundingClientRect();
      const text = el.nextElementSibling.getBoundingClientRect();
      return {
        above: { x: Math.round(x + width / 2), y: Math.round(y - 20) },
        end: { x: Math.round(text.right - 10), y: Math.round(text.y + text.height / 2) },
      };
    });
  const blocks = () => browser.execute(() => document.querySelectorAll(".current .block").length);

  it("gets text before it with a click above it", async () => {
    const { above } = await places();
    await browser.action("pointer").move(above).down().up().perform();
    await type("a");
    await expectMarkdown("a\n\n***\n\nb\n");
  });

  it("is selected by dragging from above it", async () => {
    const { above, end } = await places();
    await browser.action("pointer").move(above).down().move({ ...end, duration: 100 }).up().perform();
    expect(await blocks()).toBe(2);
    await type("x");
    await expectMarkdown("x\n");
  });

  it("stays when Backspace or Delete removes the empty paragraph before it", async () => {
    for (const key of [Key.Backspace, Key.Delete]) {
      await press(Key.Home, { ctrl: true });
      await press(Key.ArrowUp);
      expect(await blocks()).toBe(3);
      // Not saved while nothing is written in it.
      await expectMarkdown("***\n\nb\n");
      // Backspace held down since before stops here.
      await browser.execute(() => {
        const e = { key: "Backspace", repeat: true, bubbles: true, cancelable: true };
        document.querySelector('.current .editor').dispatchEvent(new KeyboardEvent("keydown", e));
      });
      expect(await blocks()).toBe(3);
      await press(key);
      expect(await blocks()).toBe(2);
      expect(await onBreak()).toBe("Scene break");
      await expectMarkdown("***\n\nb\n");
    }
  });

  it("does not lose what can be redone when a paragraph is added before it", async () => {
    await press("z", { ctrl: true });
    await expectMarkdown("***\n");
    await press(Key.Home, { ctrl: true });
    await press(Key.ArrowUp);
    expect(await blocks()).toBe(3);
    await press("y", { ctrl: true });
    await expectMarkdown("***\n\nb\n");
    expect(await blocks()).toBe(2);
  });

  it("adds nothing while the key is held down, or with Shift", async () => {
    await press(Key.Home, { ctrl: true });
    await browser.execute(() => {
      const e = { key: "ArrowUp", repeat: true, bubbles: true, cancelable: true };
      document.querySelector('.current .editor').dispatchEvent(new KeyboardEvent("keydown", e));
    });
    await press(Key.ArrowUp, { shift: true });
    expect(await onBreak()).toBe("Scene break");
    expect(await blocks()).toBe(2);
  });
});
