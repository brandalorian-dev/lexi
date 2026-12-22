// The clipboard with formatting and the right-click menu (M2_PLAN section 3.7), with the
// system's clipboard and real key presses.

import fs from "node:fs";
import { $, browser, expect } from "@wdio/globals";
import { editor, emptyDocument, expectMarkdown, Key, press, type } from "../helpers.js";

/** WebView2's test driver gives a paste event no data until it has clicked in the window. */
async function start() {
  await emptyDocument();
  await editor().click();
}

const sample = (name) =>
  fs.readFileSync(new URL(`../../src/lib/editor/fixtures/${name}.html`, import.meta.url), "utf8");

/** Opens the sample document of the debug panel and selects it all. */
async function selectSample() {
  await $("button=Sample").click();
  await press("a", { ctrl: true });
}

/** The document's Markdown, from the debug panel. */
async function markdown() {
  await expectMarkdown(/./s);
  return browser.execute(() => document.querySelector('[aria-label="Document Markdown"]').textContent);
}

/** Pastes as another program would leave the clipboard. */
const pasteEvent = (html, text = "") =>
  browser.execute(
    (html, text) => {
      const clipboardData = new DataTransfer();
      if (html) clipboardData.setData("text/html", html);
      if (text) clipboardData.setData("text/plain", text);
      const e = new ClipboardEvent("paste", { clipboardData, bubbles: true, cancelable: true });
      document.querySelector('[aria-label="Document"]').dispatchEvent(e);
    },
    html,
    text,
  );

/** The middle of the first word of a block. */
const pointIn = (selector) =>
  browser.execute((selector) => {
    const el = document.querySelector(selector);
    el.scrollIntoView({ block: "center" });
    const range = document.createRange();
    range.selectNodeContents(el);
    const { x, y } = range.getClientRects()[0];
    return { x: Math.round(x + 12), y: Math.round(y + 8) };
  }, selector);

async function rightClick(selector) {
  await browser.action("pointer").move(await pointIn(selector)).down({ button: 2 }).up({ button: 2 }).perform();
  await $('[role="menu"]').waitForExist();
}

const item = (label) => $(`//*[@role="menuitem"][span[1]="${label}"]`);

/** The menu's items that can be chosen, or null without a menu. */
const usable = () =>
  browser.execute(() => {
    const menu = document.querySelector('[role="menu"]');
    return menu && [...menu.querySelectorAll("button:enabled")].map((b) => b.firstElementChild.textContent);
  });

const selectedText = () => browser.execute(() => document.getSelection().toString());

describe("The clipboard", () => {
  beforeEach(start);

  it("keeps the formatting from Lexi to Lexi", async () => {
    await selectSample();
    // Without the header, which belongs to the file, and with the lines of a paragraph
    // joined, as Lexi writes them.
    const all = (await markdown())
      .replace(/^---\n.*?\n---\n\n/s, "")
      .replace("as she had\nevery", "as she had every");
    await press("c", { ctrl: true });
    await emptyDocument();
    await press("v", { ctrl: true });
    await expectMarkdown(all);
    await press("z", { ctrl: true });
    await expectMarkdown("");
  });

  it("cuts and pastes a part of a paragraph into another", async () => {
    await type("one ");
    await press("b", { ctrl: true });
    await type("two");
    await press("b", { ctrl: true });
    await press(Key.Enter);
    await type("ab");
    await press(Key.ArrowUp);
    await press(Key.End);
    await press(Key.ArrowLeft, { shift: true, times: 5 });
    await press("x", { ctrl: true });
    await expectMarkdown("on\n\nab\n");
    await press(Key.ArrowDown);
    await press(Key.End);
    await press(Key.ArrowLeft);
    await press("v", { ctrl: true });
    await expectMarkdown("on\n\nae **two**b\n");
  });

  it("pastes without the formatting with Ctrl+Shift+V", async () => {
    await type("one ");
    await press("i", { ctrl: true });
    await type("two");
    await press("a", { ctrl: true });
    await press("c", { ctrl: true });
    await press(Key.ArrowRight);
    await press("i", { ctrl: true });
    await press(Key.Enter);
    await press("v", { ctrl: true, shift: true });
    await expectMarkdown("one *two*\n\none two\n");
  });

  it("keeps the essentials from other programs", async () => {
    await pasteEvent(sample("word"));
    await expectMarkdown(
      [
        "<!-- center -->\n# The Lighthouse",
        "She *never* went ***there***  <u>again</u>, ~~he~~ they said.",
        "> Dear Anna,\\\n> come home.",
        "***",
        "First item",
        "<!-- right -->\nRight",
        "Name\t**Age**\n",
      ].join("\n\n"),
    );
    await emptyDocument();
    await pasteEvent(sample("libreoffice"));
    await expectMarkdown(
      [
        "# Chapter One",
        "She *never* **went** <u>there</u> ~~again~~.",
        "<!-- center -->\nMiddle",
        "> Quoted text",
        "One",
        "Two\n",
      ].join("\n\n"),
    );
    await emptyDocument();
    await pasteEvent(sample("googledocs"));
    await expectMarkdown(
      "## Harbour\n\nThe <b><i>tide</i></b> turned, slowly<s> now</s>\n\n<!-- center -->\n\\* \\* \\*\n",
    );
    await emptyDocument();
    await pasteEvent(sample("browser"));
    await expectMarkdown(
      "## On keepers\n\nA keeper's *first* duty is to the light.\n\nOne\n\nTwo\n\n**Name**\tRange\n\nLong\n\ncell\n\n20\u00a0nm\n",
    );
  });

  it("shows the last paste in the debug panel", async () => {
    await pasteEvent("<p>a <b>b</b></p>", "a b");
    await $("label=Show last paste").click();
    expect(await $('[aria-label="Last pasted HTML"]').getText()).toBe("<p>a <b>b</b></p>");
    expect(await $('[aria-label="Last pasted text"]').getText()).toBe("a b");
    await $("label=Show last paste").click();
  });

  it("falls back to plain text, and leaves the selection for a picture", async () => {
    await type("one");
    await press("a", { ctrl: true });
    await pasteEvent('<img src="x.png">');
    await expectMarkdown("one\n");
    await pasteEvent('<img src="x.png">', "two");
    await expectMarkdown("two\n");
  });
});

describe("The right-click menu", () => {
  beforeEach(start);

  it("copies, cuts and pastes with formatting", async () => {
    await type("ab ");
    await press("b", { ctrl: true });
    await type("cd");
    await press("a", { ctrl: true });
    await rightClick("p.block");
    // The selection is still there, and the page takes the focus back.
    expect(await selectedText()).toBe("ab cd");
    expect(await usable()).toEqual(["Cut", "Copy", "Paste", "Paste as plain text", "Select all"]);
    await item("Copy").click();
    expect(await usable()).toBeNull();
    await press(Key.ArrowRight);
    await press(Key.Enter);
    await rightClick("p.block + p.block");
    await item("Paste").click();
    await expectMarkdown("ab **cd**\n\nab **cd**\n");
    await press("a", { ctrl: true });
    await rightClick("p.block");
    await item("Cut").click();
    await expectMarkdown("");
    await rightClick("p.block");
    await item("Paste as plain text").click();
    await expectMarkdown("ab cd\n\nab cd\n");
    await type("x");
    await expectMarkdown("ab cd\n\nab cdx\n");
  });

  it("puts the caret where it opens, unless the text there is selected", async () => {
    await $("button=Sample").click();
    await rightClick("p.block");
    expect(await usable()).toEqual(["Paste", "Paste as plain text", "Select all"]);
    await press(Key.Escape);
    expect(await usable()).toBeNull();
    expect(await editor().isFocused()).toBe(true);
    // On a raw block, which it takes whole.
    await rightClick('[data-label^="List"]');
    expect(await usable()).toEqual(["Cut", "Copy", "Paste", "Paste as plain text", "Select all"]);
    const list = await browser.execute(() => document.querySelector('[data-label^="List"]').textContent);
    await item("Copy").click();
    await emptyDocument();
    await rightClick("p.block");
    await item("Paste").click();
    await expectMarkdown(`${list}\n`);
  });

  it("works with the keyboard and closes with a click elsewhere", async () => {
    await type("word");
    await rightClick("p.block");
    await press(Key.ArrowUp);
    await press(Key.Enter);
    expect(await selectedText()).toBe("word");
    await rightClick("p.block");
    await press(Key.ArrowDown);
    await press(Key.Enter);
    await expectMarkdown("");
    await rightClick("p.block");
    await $('[aria-label="Debug panel"] .label').click();
    expect(await usable()).toBeNull();
  });
});
