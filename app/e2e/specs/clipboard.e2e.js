// The clipboard with formatting and the right-click menu (M2_PLAN section 3.7), with the
// system's clipboard and real key presses.

import fs from "node:fs";
import { $, browser, expect } from "@wdio/globals";
import { editor, emptyDocument, expectMarkdown, Key, press, showPart, type } from "../helpers.js";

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
      document.querySelector('.current .editor').dispatchEvent(e);
    },
    html,
    text,
  );

/** The middle of the first word of a block in the half that is used. */
const pointIn = (selector) =>
  browser.execute((selector) => {
    const el = document.querySelector(`.current ${selector}`);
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

/** Puts only plain text on the system's clipboard, as a plain text editor does. */
async function copyPlain(text) {
  await browser.execute((text) => {
    const onCopy = (e) => {
      e.preventDefault();
      e.stopPropagation();
      e.clipboardData.setData("text/plain", text);
    };
    window.addEventListener("copy", onCopy, { capture: true, once: true });
  }, text);
  await press("c", { ctrl: true });
}

const item = (label) => $(`//*[@role="menuitem"][span[1]="${label}"]`);

/** The menu's items that can be chosen, or null without a menu. */
const usable = () =>
  browser.execute(() => {
    const menu = document.querySelector('[role="menu"]');
    return menu && [...menu.querySelectorAll("button:enabled")].map((b) => b.firstElementChild.textContent);
  });

const selectedText = () => browser.execute(() => document.getSelection().toString());

before(() => showPart("style"));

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

  it("takes the settings of paragraphs along", async () => {
    await type("Dear Anna,");
    await press("r", { ctrl: true });
    await $("label=Selected paragraphs").click();
    for (const [name, value] of [["indent", "-0.5"], ["left-indent", "1"], ["line-spacing", "1"]]) {
      await browser.execute(
        (name, value) => {
          const field = document.querySelector(`#style-${name}`);
          field.focus();
          field.value = value;
          field.dispatchEvent(new Event("change", { bubbles: true }));
        },
        name,
        value,
      );
    }
    await expectMarkdown(/line-spacing: 1 -->/);
    const written = await markdown();
    await $("label=This file").click();
    await editor().click();
    await press("a", { ctrl: true });
    await press("c", { ctrl: true });
    // For LibreOffice, no style that the webview adds may stand before them.
    const style = await browser.execute(async () => {
      const { html } = await window.__TAURI_INTERNALS__.invoke("read_clipboard");
      const { body } = new DOMParser().parseFromString(html, "text/html");
      return body.querySelector("[data-lexi-settings]").getAttribute("style");
    });
    expect(style).toMatch(/margin-left: 1(in|cm)/);
    expect(style).not.toMatch(/(^|; ?)-/);
    await start();
    await press("v", { ctrl: true });
    await expectMarkdown(written);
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
        // Word's own blank paragraph.
        "&nbsp;",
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
        "&nbsp;",
        "<!-- center -->\nMiddle",
        "> Quoted text",
        "One",
        "Two\n",
      ].join("\n\n"),
    );
    await emptyDocument();
    await pasteEvent(sample("googledocs"));
    await expectMarkdown(
      "## Harbour\n\nThe <b><i>tide</i></b> turned, slowly<s> now</s>\n\n&nbsp;\n\n<!-- center -->\n\\* \\* \\*\n",
    );
    await emptyDocument();
    await pasteEvent(sample("browser"));
    await expectMarkdown(
      "## On keepers\n\nA keeper's *first* duty is to the light.\n\nOne\n\nTwo\n\n**Name**\tRange\n\nLong\n\ncell\n\n20\u00a0nm\n",
    );
  });

  it("keeps the spaces of other programs that the webview lost", async () => {
    // As WebKitGTK gives it for text from LibreOffice, where a line ended at the space.
    await pasteEvent("<p>one, <b>two</b>three</p>", "one, two three");
    await expectMarkdown("one, **two** three\n");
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
    expect(await usable()).toEqual(["Cut", "Copy", "Paste", "Paste as plain text", "Link to…", "Select all"]);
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
    expect(await usable()).toEqual(["Paste", "Paste as plain text", "Link to…", "Select all"]);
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

  it("pastes plain text when there is nothing else", async () => {
    await type("ab");
    await press("a", { ctrl: true });
    await copyPlain("one");
    await rightClick("p.block");
    await item("Paste").click();
    await expectMarkdown("one\n");
    await press("v", { ctrl: true, shift: true });
    await expectMarkdown("oneone\n");
  });

  it("keeps the selection when another field had the focus", async () => {
    await type("word");
    await press(Key.Enter);
    await type("two");
    await press(Key.ArrowLeft, { shift: true, times: 3 });
    await $("#style-size").click();
    await rightClick("p.block + p.block");
    expect(await usable()).toEqual(["Cut", "Copy", "Paste", "Paste as plain text", "Link to…", "Select all"]);
    await item("Cut").click();
    await expectMarkdown("word\n\n&nbsp;\n");
  });

  it("keeps the repeats of the key that chose from the page", async () => {
    // Whether a key press sent to the page is taken before it gets there.
    const taken = (key) =>
      browser.execute((key) => {
        const e = new KeyboardEvent("keydown", { key, repeat: true, bubbles: true, cancelable: true });
        let reached = false;
        const host = document.querySelector('.current .editor');
        host.addEventListener("keydown", () => (reached = true), { once: true });
        host.dispatchEvent(e);
        return e.defaultPrevented && !reached;
      }, key);
    await type("word");
    for (const key of [Key.Enter, Key.Space]) {
      const name = key === Key.Enter ? "Enter" : " ";
      await rightClick("p.block");
      await press(Key.ArrowUp);
      await browser.action("key").down(key).perform(true);
      expect(await usable()).toBeNull();
      expect(await taken(name)).toBe(true);
      await browser.action("key").up(key).perform();
      expect(await taken(name)).toBe(false);
    }
    await expectMarkdown("word\n");
  });

  it("opens in the window when the caret is scrolled out of it", async () => {
    await type("top");
    await press(Key.Enter, { times: 60 });
    const openByKey = () =>
      browser.execute(async () => {
        const host = document.querySelector('.current .editor');
        host.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true }));
        await new Promise((r) => setTimeout(r, 100));
        const box = document.querySelector('[role="menu"]').getBoundingClientRect();
        return box.top >= 0 && box.bottom <= window.innerHeight;
      });
    const scrollTo = (selector) =>
      browser.execute((s) => document.querySelector(`.current ${s}`).scrollIntoView(), selector);
    await scrollTo("p.block:first-of-type");
    expect(await openByKey()).toBe(true);
    await press(Key.Escape);
    await press(Key.Home, { ctrl: true });
    await scrollTo("p.block:last-of-type");
    expect(await openByKey()).toBe(true);
    await press(Key.Escape);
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
