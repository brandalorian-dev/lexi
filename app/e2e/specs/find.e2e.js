// The find bar and the marks over the text (M2_PLAN section 3.9).

import { browser, expect, $ } from "@wdio/globals";
import { editor, emptyDocument, expectMarkdown, Key, press, selectedText, type } from "../helpers.js";

const bar = () => $('[role="search"]');
const field = () => $('input[aria-label="Find"]');
const replacement = () => $('input[aria-label="Replace with"]');
const button = (name) => bar().$(`button=${name}`);

const expectMessage = (text) => expect(bar().$('[role="status"]')).toHaveText(text);

/** The marked texts of one kind, as the webview has them. */
const marked = (kind) =>
  browser.execute((kind) => Array.from(CSS.highlights.get(kind) ?? [], (range) => range.toString()), kind);

async function expectMarked(kind, texts) {
  await browser.waitUntil(async () => JSON.stringify(await marked(kind)) === JSON.stringify(texts), {
    timeoutMsg: `${kind}: expected ${JSON.stringify(texts)}`,
  });
}

const focused = () => browser.execute(() => document.activeElement?.getAttribute("aria-label"));

async function write(...paragraphs) {
  for (const [i, text] of paragraphs.entries()) {
    if (i > 0) await press(Key.Enter);
    await type(text);
  }
  await press(Key.Home, { ctrl: true });
}

/** The window once nothing in it changes any more. (WebKit's driver has none of one element.) */
async function picture() {
  let last;
  let now = await browser.takeScreenshot();
  for (let i = 0; i < 20 && now !== last; i++) {
    await browser.pause(150);
    last = now;
    now = await browser.takeScreenshot();
  }
  expect(now === last).toBe(true);
  return now;
}

describe("Find", () => {
  beforeEach(async () => {
    if (await bar().isExisting()) await bar().$('[aria-label="Close"]').click();
    await emptyDocument();
  });

  it("marks and counts matches while typing, and moves between them", async () => {
    await write("one two one", "One");
    await press("f", { ctrl: true });
    expect(await focused()).toBe("Find");
    await type("one");
    await expectMessage("1 of 3");
    await expectMarked("find", ["one", "one", "One"]);
    await expectMarked("find-current", ["one"]);
    await press(Key.Enter, { times: 2 });
    await expectMessage("3 of 3");
    await expectMarked("find-current", ["One"]);
    await press(Key.Enter, { shift: true });
    await expectMessage("2 of 3");
    await press(Key.F3);
    await press(Key.F3);
    await expectMessage("1 of 3");
    await press(Key.F3, { shift: true });
    await expectMessage("3 of 3");
    expect(await focused()).toBe("Find");
    await expectMarkdown("one two one\n\nOne\n");

    await button("Match case").click();
    await expectMessage("1 of 2");
    expect(await focused()).toBe("Find");
    await button("Match case").click();
  });

  it("closes with Escape, with the match selected in the page", async () => {
    await write("one two");
    await press("f", { ctrl: true });
    await type("two");
    await expectMessage("1 of 1");
    await press(Key.Escape);
    await expect(bar()).not.toBeExisting();
    expect(await focused()).toBe("Document");
    expect(await selectedText()).toBe("two");
    await expectMarked("find", []);
    await type("six");
    await expectMarkdown("one six\n");
  });

  it("starts with the selected text, and follows what is written in the page", async () => {
    await write("one two");
    await press(Key.ArrowRight, { shift: true, times: 3 });
    await press("f", { ctrl: true });
    await expect(field()).toHaveValue("one");
    await expectMessage("1 of 1");
    await editor().click();
    await press(Key.End, { ctrl: true });
    await type(" one");
    await expectMessage("2 matches");
    await expectMarked("find", ["one", "one"]);
    await press(Key.Backspace);
    await expectMessage("1 match");
    await press(Key.Escape);
    await expect(bar()).not.toBeExisting();
    expect(await focused()).toBe("Document");
  });

  it("replaces one match at a time, then all, as undo steps", async () => {
    await write("one two one", "One");
    await press("h", { ctrl: true });
    await type("one");
    await replacement().click();
    await type("six");
    await press(Key.Enter);
    await expectMarkdown("six two one\n\nOne\n");
    await expectMessage("1 of 2");
    expect(await focused()).toBe("Replace with");
    await button("Replace all").click();
    await expectMarkdown("six two six\n\nsix\n");
    await expectMessage("Replaced 2");
    expect(await focused()).toBe("Document");
    await press("z", { ctrl: true });
    await expectMarkdown("six two one\n\nOne\n");
    await press("z", { ctrl: true });
    await expectMarkdown("one two one\n\nOne\n");
  });

  // WebKitGTK leaves marks on the screen that were replaced, unless it is told to remove
  // them first. Only the picture shows it, and only in text that formatting splits up.
  it("draws no marks of an earlier search", async () => {
    await type("then a ");
    await press("b", { ctrl: true });
    await type("bold");
    await press("b", { ctrl: true });
    await type(" text to it");
    await press("f", { ctrl: true });
    // What changes by itself: the field's caret, and the scrollbar, which fades out.
    await browser.execute(() => {
      document.activeElement.style.caretColor = "transparent";
      document.querySelector(".main").style.overflow = "hidden";
    });
    // Draws the page from nothing, which must look the same.
    const redraw = () =>
      browser.execute(async () => {
        const page = document.querySelector('[aria-label="Document"]');
        const frames = () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
        page.style.visibility = "hidden";
        await frames();
        page.style.visibility = "";
        await frames();
      });
    await type("t");
    await expectMarked("find", ["t", "t", "t", "t", "t"]);
    const before = await picture();
    await type("he");
    await expectMarked("find", ["the"]);
    const after = await picture();
    expect(after === before).toBe(false);
    await redraw();
    expect((await picture()) === after).toBe(true);
    // The same when nothing is found any more.
    await type("x");
    await expectMessage("No matches");
    await expectMarked("find", []);
    const none = await picture();
    await redraw();
    expect((await picture()) === none).toBe(true);
    await browser.execute(() => (document.querySelector(".main").style.overflow = ""));
  });

  it("shows a match far down a long document, and marks only what is near", async () => {
    await $("button=100,000 words").click();
    await browser.waitUntil(async () => (await editor().getText()).length > 100_000, { timeout: 30_000 });
    await press("f", { ctrl: true });
    await type("the");
    await expectMessage(/^[\d,]+ of [\d,]+$/);
    await press(Key.Enter, { shift: true });
    const isShown = () =>
      browser.execute(() => {
        const [range] = CSS.highlights.get("find-current") ?? [];
        if (!range) return false;
        const { top, bottom } = range.getBoundingClientRect();
        const pane = document.querySelector('[role="search"]').getBoundingClientRect();
        return top > pane.bottom && bottom < innerHeight;
      });
    // The last match, far from the first: its mark comes with the next frame.
    await browser.waitUntil(isShown);
    // From the last to the first, and to one in between.
    await press(Key.Enter);
    await browser.waitUntil(isShown);
    await press(Key.Enter, { times: 40 });
    await browser.waitUntil(isShown);
    expect((await marked("find")).length).toBeLessThan(500);
  });
});
