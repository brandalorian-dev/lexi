// The tabs above the page (M3_PLAN section 3.3). Lexi starts with a file, as for
// files.e2e.js; the other tabs are untitled, as a driver cannot use the file dialog.

import fs from "node:fs";
import { browser, expect, $ } from "@wdio/globals";
import { editor, expectMarkdown, insertText, Key, press, showPart, type } from "../helpers.js";

const START = "\ufeffFirst\r\n\r\nSecond\r\n";
const tab = (name) => $(`[data-tab]*=${name}`);
const onDisk = () => fs.readFileSync(process.env.LEXI_OPEN ?? "", "utf8");

/** The names in the row, the shown one in brackets. */
const row = () =>
  browser.execute(() =>
    Array.from(document.querySelectorAll("[data-tab-row] [role=tab]"), (t) => {
      const name = t.lastChild?.textContent?.trim() ?? "";
      return t.getAttribute("aria-selected") === "true" ? `[${name}]` : name;
    }).join(" "),
  );

async function expectRow(expected) {
  let last;
  await browser.waitUntil(async () => (last = await row()) === expected, {
    timeoutMsg: `the tabs did not become ${expected}`,
  }).catch((error) => {
    throw new Error(`${error.message}, but were ${last}`);
  });
}

const scrollTop = () => browser.execute(() => document.querySelector(".current .desk").scrollTop);

before(() => showPart("style"));

describe("Tabs", () => {
  it("starts with the file in a tab", async () => {
    await editor().waitForDisplayed({ timeout: 30_000 });
    await expectRow("[chapter.md]");
    await expectMarkdown(START);
  });

  it("opens new text in a tab of its own, ready to be written in", async () => {
    await press("n", { ctrl: true });
    await expectRow("chapter.md [Untitled]");
    await type("one");
    await expectMarkdown("one\n");
  });

  it("keeps undo and the caret when switching with the keys", async () => {
    await press(Key.ArrowLeft);
    await press(Key.Tab, { ctrl: true });
    await expectRow("[chapter.md] Untitled");
    await expectMarkdown(START);
    await press(Key.End);
    await type("!");
    await press(Key.Tab, { ctrl: true, shift: true });
    await expectRow("chapter.md [Untitled]");
    // At the caret, before the "e".
    await type("x");
    await expectMarkdown("onxe\n");
    await press("z", { ctrl: true });
    await press("z", { ctrl: true });
    await expectMarkdown("");
    await press("y", { ctrl: true });
    await expectMarkdown("one\n");
    await press(Key.Tab, { ctrl: true });
    await expectMarkdown(START.replace("First", "First!"));
    await press("z", { ctrl: true });
    await expectMarkdown(START);
  });

  it("switches with the mouse and leaves the focus in the page", async () => {
    await tab("Untitled").click();
    await expectRow("chapter.md [Untitled]");
    await press(Key.End, { ctrl: true });
    await type(".");
    await expectMarkdown("one.\n");
    // Also after a press on the tab that is shown.
    await tab("Untitled").click();
    await type(".");
    await expectMarkdown("one..\n");
  });

  it("saves a file that is not shown", async () => {
    await tab("chapter.md").click();
    await press(Key.End, { ctrl: true });
    await type("?");
    await tab("Untitled").click();
    await browser.waitUntil(() => onDisk() === START.replace("Second", "Second?"), { timeout: 10_000 });
    await expectRow("chapter.md [Untitled]");
    await expectMarkdown("one..\n");
  });

  it("gives text of an input method to the document it was written in", async () => {
    await browser.execute(() => {
      const host = document.querySelector('.current .editor');
      host.dispatchEvent(new CompositionEvent("compositionstart", { data: "", bubbles: true }));
      host.querySelector(".current [data-block-id]").append(document.createTextNode("日本"));
    });
    await tab("chapter.md").click();
    await expectRow("[chapter.md] Untitled");
    await expectMarkdown(START.replace("Second", "Second?"));
    await tab("Untitled").click();
    await expectMarkdown("one..日本\n");
  });

  it("comes back to the same place in a long text", async () => {
    await tab("chapter.md").click();
    await $("button=50,000 words").click();
    await expectRow("chapter.md [Untitled 2] Untitled");
    await browser.waitUntil(async () => (await $('.current .editor').getText()).length > 1_000, {
      timeout: 20_000,
    });
    await browser.execute(() => (document.querySelector(".current .desk").scrollTop = 20_000));
    const before = await scrollTop();
    expect(before).toBe(20_000);
    await press(Key.Tab, { ctrl: true });
    await expectRow("chapter.md Untitled 2 [Untitled]");
    await press(Key.Tab, { ctrl: true, shift: true });
    await expectRow("chapter.md [Untitled 2] Untitled");
    expect(Math.abs((await scrollTop()) - before)).toBeLessThan(3);
    console.log(`\nLexi tabs, 50,000 words shown again: ${await $("span*=Open ").getText()}\n`);
  });

  it("comes back to the same place under a notice", async () => {
    await tab("chapter.md").click();
    await press(Key.End, { ctrl: true });
    await browser.execute(() => {
      const data = new DataTransfer();
      data.setData("text/plain", "\nA line".repeat(150));
      const host = document.querySelector('.current .editor');
      host.dispatchEvent(new ClipboardEvent("paste", { clipboardData: data, bubbles: true, cancelable: true }));
    });
    const text = onDisk();
    fs.writeFileSync(process.env.LEXI_OPEN, "Theirs\n");
    const choose = $("button=Choose what to do…");
    await choose.waitForDisplayed({ timeout: 10_000 });
    await browser.execute(() => (document.querySelector(".current .desk").scrollTop = 1_500));
    for (let i = 0; i < 3; i++) {
      await press(Key.Tab, { ctrl: true });
      await expectRow("chapter.md [Untitled 2] Untitled");
      await expect(choose).not.toBeExisting();
      await press(Key.Tab, { ctrl: true, shift: true });
      await expectRow("[chapter.md] Untitled 2 Untitled");
      await expect(choose).toBeExisting();
      expect(Math.abs((await scrollTop()) - 1_500)).toBeLessThan(3);
    }
    fs.writeFileSync(process.env.LEXI_OPEN, text);
    await choose.click();
    await $("button=Use the one on disk").click();
    await expectMarkdown(text);
    await tab("Untitled 2").click();
    await expectRow("chapter.md [Untitled 2] Untitled");
  });

  it("moves a tab by dragging", async () => {
    const from = await tab("Untitled 2").getLocation();
    const to = await tab("chapter.md").getLocation();
    await browser
      .action("pointer")
      .move({ x: Math.round(from.x + 20), y: Math.round(from.y + 10) })
      .down()
      .move({ x: Math.round(from.x), y: Math.round(from.y + 10), duration: 50 })
      .move({ x: Math.round(to.x + 5), y: Math.round(to.y + 10), duration: 100 })
      .up()
      .perform();
    await expectRow("[Untitled 2] chapter.md Untitled");
  });

  it("closes a tab with its button or a middle click, and asks if the text has no file", async () => {
    // Not with the driver: WebKitWebDriver lets go of the left button instead.
    await browser.execute(() => {
      const tab = Array.from(document.querySelectorAll("[data-tab]")).find((t) => t.textContent.includes("chapter.md"));
      tab.dispatchEvent(new MouseEvent("auxclick", { button: 1, bubbles: true, cancelable: true }));
    });
    await expectRow("[Untitled 2] Untitled");
    await $('button[aria-label="Close Untitled"]').click();
    const discard = await $("button=Don't save");
    await discard.waitForDisplayed();
    // The text that is asked about shows.
    await expectRow("Untitled 2 [Untitled]");
    await discard.click();
    await expectRow("[Untitled 2]");
  });

  it("shows no page without a tab, and starts again from there", async () => {
    await press("w", { ctrl: true });
    await expectRow("");
    await expect(editor()).not.toBeDisplayed();
    await expect($('[aria-label="Start"]')).toBeDisplayed();
    await expect($(".file-commands").$("button=Save")).toBeDisabled();
    await expect($("#style-size")).toBeDisabled();
    await press("n", { ctrl: true });
    await expectRow("[Untitled]");
    await insertText("new");
    await expectMarkdown("new\n");
  });

  it("offers a list when the row is full", async () => {
    const list = () => $('button[aria-label="All open files"]');
    await expect(list()).not.toBeExisting();
    for (let i = 2; i <= 16; i++) {
      await press("n", { ctrl: true });
      await browser.waitUntil(async () => (await row()).includes(`[Untitled ${i}]`));
    }
    await expect(list()).toBeDisplayed();
    // The new tab, at the end of the row, shows.
    const right = (selector) => browser.execute((s) => document.querySelector(s).getBoundingClientRect().right, selector);
    expect(await right('[data-tab-row] [role=tab][aria-selected="true"]')).toBeLessThanOrEqual(await right("[role=tablist]"));
    const menu = $('[role=menu][aria-label="All open files"]');
    // Closed without a choice, by a key or by its button: the next letters are for the text.
    await list().click();
    await expect(menu).toBeDisplayed();
    await press(Key.Escape);
    await expect(menu).not.toBeExisting();
    await type("un");
    await list().click();
    await expect(menu).toBeDisplayed();
    await list().click();
    await expect(menu).not.toBeExisting();
    await type("der");
    await browser.waitUntil(async () => (await row()).endsWith(" [Untitled 16]"));
    await expectMarkdown("under\n");
    // It starts at the file that is shown, and goes round.
    await list().click();
    await expect(menu).toBeDisplayed();
    await press(Key.ArrowDown);
    await press(Key.Enter);
    await browser.waitUntil(async () => (await row()).startsWith("[Untitled] "));
    await list().click();
    await $('//*[@role="menuitemradio"][span="Untitled 16, unsaved changes"]').click();
    await browser.waitUntil(async () => (await row()).endsWith(" [Untitled 16]"));
    await expectMarkdown("under\n");
  });
});
