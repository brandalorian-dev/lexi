// Typing in the real webview through trusted key presses (M1_PLAN section 3.6).
// Each test starts from an empty document and checks the engine's Markdown,
// which is what saving would write.

import { $, browser, expect } from "@wdio/globals";
import {
  commitComposition,
  emptyDocument,
  expectMarkdown,
  insertText,
  Key,
  press,
  selectedText,
  type,
} from "../helpers.js";

describe("Typing in the editor", () => {
  beforeEach(async () => {
    await emptyDocument();
  });

  it("types text", async () => {
    await type("Hello world");
    await expectMarkdown("Hello world\n");
  });

  it("deletes with Backspace and Delete", async () => {
    await type("abcdef");
    await press(Key.Backspace);
    await expectMarkdown("abcde\n");
    await press(Key.Home);
    await press(Key.Delete);
    await expectMarkdown("bcde\n");
    await press(Key.ArrowRight);
    await press(Key.Backspace);
    await press(Key.Delete);
    await expectMarkdown("de\n");
  });

  it("splits paragraphs with Enter at the end, middle and start", async () => {
    await type("one");
    await press(Key.Enter);
    await type("twothree");
    await press(Key.ArrowLeft, { times: 5 });
    await press(Key.Enter);
    await expectMarkdown("one\n\ntwo\n\nthree\n");
    // An empty paragraph is not saved, so fill it to see it.
    await press(Key.Home);
    await press(Key.Enter);
    await press(Key.ArrowUp);
    await type("gap");
    await expectMarkdown("one\n\ntwo\n\ngap\n\nthree\n");
  });

  it("joins paragraphs with Backspace and Delete", async () => {
    await type("one");
    await press(Key.Enter);
    await type("two");
    await press(Key.Home);
    await press(Key.Backspace);
    await expectMarkdown("onetwo\n");
    await press(Key.Enter);
    await press(Key.ArrowUp);
    await press(Key.End);
    await press(Key.Delete);
    await expectMarkdown("onetwo\n");
  });

  it("moves the caret with the arrow keys, Home and End", async () => {
    await type("acd");
    await press(Key.ArrowLeft, { times: 2 });
    await type("b");
    await expectMarkdown("abcd\n");
    await press(Key.End);
    await press(Key.Enter);
    await type("second");
    await press(Key.ArrowUp);
    await press(Key.End);
    await type("!");
    await press(Key.ArrowDown);
    await press(Key.Home);
    await type(">");
    await expectMarkdown("abcd!\n\n\\>second\n");
  });

  it("draws the caret on its own line at the ends of a line", async () => {
    const caret = () =>
      browser.execute(() => {
        const { left, top, height } = document.querySelector(".caret").getBoundingClientRect();
        return { left, top, height };
      });
    /** Presses the key and returns the caret, once the page has drawn it. */
    const after = async (key, options) => {
      await press(key, options);
      await browser.pause(100);
      return caret();
    };
    // A paragraph that wraps, and one with a line break in it.
    await insertText("word ".repeat(30).trim());
    const wrapped = await after(Key.End);
    const start = await after(Key.Home);
    expect(start.top).toBeCloseTo(wrapped.top, 0);
    expect(start.left).toBeLessThan(wrapped.left);
    const above = await after(Key.ArrowLeft);
    expect(above.top).toBeLessThan(start.top - start.height / 2);
    expect((await after(Key.End)).top).toBeCloseTo(above.top, 0);

    await press(Key.End, { ctrl: true });
    await press(Key.Enter);
    await type("one");
    const first = await after(Key.End);
    await press(Key.Enter, { shift: true });
    await type("two");
    const second = await after(Key.Home);
    expect(second.top).toBeGreaterThan(first.top + first.height / 2);
    expect((await after(Key.ArrowLeft)).top).toBeCloseTo(first.top, 0);
    expect((await after(Key.ArrowRight)).top).toBeCloseTo(second.top, 0);
  });

  it("selects with Shift+arrow and types over the selection", async () => {
    await type("Hello world");
    await press(Key.ArrowLeft, { shift: true, times: 5 });
    expect(await selectedText()).toBe("world");
    await type("there");
    await expectMarkdown("Hello there\n");
  });

  it("selects across paragraphs and replaces everything", async () => {
    await type("one");
    await press(Key.Enter);
    await type("two");
    await press(Key.ArrowUp, { shift: true });
    await press(Key.Delete);
    await expectMarkdown("one\n");
    await press(Key.Enter);
    await type("two");
    await press("a", { ctrl: true });
    await type("x");
    await expectMarkdown("x\n");
  });

  it("copies, cuts and pastes", async () => {
    await type("copy me");
    await press(Key.Home, { shift: true });
    await press("c", { ctrl: true });
    await press(Key.End);
    await type(" ");
    await press("v", { ctrl: true });
    await expectMarkdown("copy me copy me\n");

    await press(Key.Home, { shift: true });
    await press("x", { ctrl: true });
    await expectMarkdown("");
    await press("v", { ctrl: true });
    await press("v", { ctrl: true });
    await expectMarkdown("copy me copy mecopy me copy me\n");
  });

  it("copies and pastes paragraphs", async () => {
    await type("one");
    await press(Key.Enter);
    await type("two");
    await press("a", { ctrl: true });
    await press("c", { ctrl: true });
    await press(Key.End, { ctrl: true });
    await press(Key.Enter);
    await press("v", { ctrl: true });
    await expectMarkdown("one\n\ntwo\n\none\n\ntwo\n");
  });

  it("undoes and redoes text and selection", async () => {
    await type("Hello world");
    await press(Key.ArrowLeft, { shift: true, times: 5 });
    await type("there");
    await expectMarkdown("Hello there\n");
    // Typing over a selection is one undo step, as in Word (M2_PLAN section 3.3).
    await press("z", { ctrl: true });
    await expectMarkdown("Hello world\n");
    expect(await selectedText()).toBe("world");
    await press("y", { ctrl: true });
    await expectMarkdown("Hello there\n");
    await press("z", { ctrl: true });
    await press("z", { ctrl: true, shift: true });
    await expectMarkdown("Hello there\n");

    for (let i = 0; i < 10; i++) await press("z", { ctrl: true });
    await expectMarkdown("");
    for (let i = 0; i < 10; i++) await press("y", { ctrl: true });
    await expectMarkdown("Hello there\n");
  });

  it("inserts emoji as text and treats each as one character", async () => {
    // A face, a family (joined with zero-width joiners) and a flag, inserted as
    // text; the caret and deletion then use real key presses.
    await type("a");
    await insertText("😀");
    await insertText("👨‍👩‍👧");
    await insertText("🇯🇵");
    await type("b");
    await expectMarkdown("a😀👨‍👩‍👧🇯🇵b\n");
    await press(Key.ArrowLeft);
    await press(Key.Backspace);
    await expectMarkdown("a😀👨‍👩‍👧b\n");
    await press(Key.ArrowLeft);
    await press(Key.Delete);
    await expectMarkdown("a😀b\n");
    await press(Key.Backspace);
    await expectMarkdown("ab\n");
  });

  it("applies a composition with compositionstart", async () => {
    await type("ab");
    await press(Key.ArrowLeft);
    await commitComposition("日本語", { start: true });
    await expectMarkdown("a日本語b\n");
    await press(Key.ArrowLeft);
    await type("x");
    await expectMarkdown("a日本x語b\n");
  });

  it("applies a composition committed without compositionstart", async () => {
    // WebKitGTK with Fcitx under WSLg: only insertFromComposition and compositionend.
    await type("ab");
    await press(Key.ArrowLeft);
    await commitComposition("日本語");
    await expectMarkdown("a日本語b\n");
    await press(Key.ArrowLeft);
    await type("x");
    await expectMarkdown("a日本x語b\n");
    await press("z", { ctrl: true });
    await expectMarkdown("a日本語b\n");
    await press("z", { ctrl: true });
    await expectMarkdown("ab\n");
  });

  it("undoes a composition over a selection in one step", async () => {
    await type("one two");
    await press(Key.ArrowLeft, { shift: true, times: 3 });
    await browser.execute(() => {
      document
        .querySelector('[aria-label="Document"]')
        ?.dispatchEvent(new CompositionEvent("compositionstart", { data: "", bubbles: true }));
    });
    // Longer than the pause that ends an undo step.
    await browser.pause(1_200);
    await commitComposition("日本");
    await expectMarkdown("one 日本\n");
    await press("z", { ctrl: true });
    await expectMarkdown("one two\n");
    expect(await selectedText()).toBe("two");
  });

  it("undoes a composition over a selection in one step next to the same text", async () => {
    await insertText("日x日");
    await press(Key.ArrowLeft);
    await press(Key.ArrowLeft, { shift: true });
    await commitComposition("日", { start: true });
    await expectMarkdown("日日日\n");
    // The caret is after the new text, not after the one that was there.
    await type("a");
    await expectMarkdown("日日a日\n");
    await press(Key.Backspace);
    await press("z", { ctrl: true });
    await press("z", { ctrl: true });
    await expectMarkdown("日x日\n");
    expect(await selectedText()).toBe("x");
  });

  it("turns a heading or quote into a paragraph with Backspace, then joins it", async () => {
    await $("button=Sample").click();
    await expectMarkdown(/\n\n# The lighthouse/);
    // The caret starts in the heading, the first block: there is nothing to join.
    await press(Key.Backspace);
    await expectMarkdown(/\n\nThe lighthouse/);
    await press(Key.Backspace);
    await expectMarkdown(/\n\nThe lighthouse/);
    await press(Key.ArrowDown, { ctrl: true, times: 4 });
    await expectMarkdown(/nothing\.\n\n> "Café/);
    await press(Key.Backspace);
    await expectMarkdown(/nothing\.\n\n"Café/);
    await press(Key.Backspace);
    await expectMarkdown(/nothing\."Café/);
    await press("z", { ctrl: true });
    await expectMarkdown(/nothing\.\n\n> "Café/);
  });

  it("removes a scene break with Backspace after it", async () => {
    await $("button=Sample").click();
    await expectMarkdown(/\n\n\*\*\*\n\nShe read/);
    await press(Key.ArrowDown, { ctrl: true, times: 6 });
    await press(Key.Backspace);
    await expectMarkdown(/flag\.<\/u>\n\nShe read/);
    await type("Then ");
    await expectMarkdown(/\n\nThen She read/);
  });

  it("does nothing for Tab", async () => {
    await type("a");
    await press(Key.Tab);
    await press(Key.Tab, { shift: true });
    await type("b");
    await expectMarkdown("ab\n");
  });

  it("leaves Tab to an input method that handles it", async () => {
    // Key code 229 marks a key the input method has taken.
    const cancelled = await browser.execute(() => {
      const press = (keyCode) => {
        const e = new KeyboardEvent("keydown", { key: "Tab", code: "Tab", bubbles: true, cancelable: true });
        Object.defineProperty(e, "keyCode", { value: keyCode });
        document.querySelector('[aria-label="Document"]')?.dispatchEvent(e);
        return e.defaultPrevented;
      };
      return [press(9), press(229)];
    });
    expect(cancelled).toEqual([true, false]);
  });

  it("applies a composition that sends only compositionend", async () => {
    await commitComposition("私", { beforeinput: false });
    await expectMarkdown("私\n");
    await type("!");
    await expectMarkdown("私!\n");
  });
});
