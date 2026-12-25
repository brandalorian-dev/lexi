// Blocks Lexi keeps but cannot edit: lists, tables, code, pictures and the rest
// (M2_PLAN section 3.6). wdio.conf.js starts Lexi with a file, which each test fills
// with a note from another editor.

import fs from "node:fs";
import { browser, expect, $ } from "@wdio/globals";
import { commitComposition, editor, expectMarkdown, Key, press, type } from "../helpers.js";

const NOTE = fs.readFileSync(
  new URL("../../../crates/lexi-core/tests/fixtures/markdown/obsidian-note.md", import.meta.url),
  "utf8",
);
const LIST = "- Fresnel lens\n- [ ] check the date\n  1. nested";
const TABLE = "| Light | Range |\n|---|---|\n| Fixed | 20 nm |";

const file = () => process.env.LEXI_OPEN ?? "";

async function openNote() {
  fs.writeFileSync(file(), NOTE);
  await browser.refresh();
  await editor().waitForExist({ timeout: 30_000 });
  // Opening the file takes its time on a CI machine.
  await browser.waitUntil(
    () =>
      browser.execute(
        () => document.title === "chapter.md – Lexi" && !!document.querySelector('[aria-label="Debug panel"]'),
      ),
    { timeout: 30_000 },
  );
  await expectMarkdown(NOTE);
}

/** The label or name of the block the caret stands on whole, or null. */
const on = () =>
  browser.execute(() => {
    const el = document.querySelector(".caret-on");
    return el && (el.getAttribute("data-label") ?? el.getAttribute("aria-label"));
  });

/** The names of the blocks shown as selected. */
const selected = () =>
  browser.execute(() => [...document.querySelectorAll(".selected")].map((el) => el.getAttribute("aria-label")));

/** What the next copy or cut puts on the clipboard. */
async function clipboardOf(key) {
  await browser.execute(() => {
    window.copied = null;
    for (const type of ["copy", "cut"]) {
      window.addEventListener(type, (e) => (window.copied = e.clipboardData.getData("text/plain")), { once: true });
    }
  });
  await press(key, { ctrl: true });
  return browser.execute(() => window.copied);
}

/** The middle of a block on the screen, scrolled into view. */
const middleOf = (selector) =>
  browser.execute((selector) => {
    const el = document.querySelector(selector);
    el.scrollIntoView({ block: "center" });
    const { x, y, width, height } = el.getBoundingClientRect();
    return { x: Math.round(x + width / 2), y: Math.round(y + height / 2) };
  }, selector);

const LIST_BLOCK = '[data-label^="List"]';
const kept = (name) => `${name} · kept as it is`;

describe("Blocks Lexi cannot edit", () => {
  before(async () => {
    await editor().waitForExist({ timeout: 30_000 });
  });

  beforeEach(openNote);

  it("are labelled, and saved as they were", async () => {
    const labels = await browser.execute(() =>
      [...document.querySelectorAll("[data-label]")].map((el) => el.getAttribute("data-label").split(" ")[0]),
    );
    expect(labels.slice(0, 4)).toEqual(["List", "Table", "Code", "Code"]);
    expect(labels.filter((l) => l === "Image")).toHaveLength(1);
    // The middle of the page is another such block: Ctrl+Home leaves it.
    await editor().click();
    await press(Key.Home, { ctrl: true });
    await type("X");
    await press("s", { ctrl: true });
    const changed = NOTE.replace("# Research", "# XResearch");
    await browser.waitUntil(() => fs.readFileSync(file(), "utf8") !== NOTE);
    expect(fs.readFileSync(file(), "utf8")).toBe(changed);
  });

  it("take the caret whole, from every side", async () => {
    await press(Key.Home, { ctrl: true });
    await press(Key.End);
    await press(Key.ArrowRight);
    expect(await on()).toBe(kept("List"));
    await press(Key.ArrowRight);
    expect(await on()).toBe(kept("Table"));
    await press(Key.ArrowLeft, { times: 2 });
    expect(await on()).toBeNull();
    await type("!");
    await expectMarkdown(NOTE.replace("lighthouses", "lighthouses!"));
    await press(Key.ArrowDown);
    expect(await on()).toBe(kept("List"));
    await press(Key.ArrowDown);
    expect(await on()).toBe(kept("Table"));
    // Home and End have no line to go along.
    await press(Key.End);
    expect(await on()).toBe(kept("Table"));
    await press(Key.ArrowUp, { times: 2 });
    await type("?");
    await expectMarkdown(NOTE.replace("lighthouses", "lighthouses!?"));
  });

  it("keep the column of the caret when it passes with Up and Down", async () => {
    await $("button=Sample").click();
    await press(Key.ArrowDown, { ctrl: true, times: 6 });
    await press(Key.ArrowRight, { times: 9 });
    await press(Key.ArrowUp);
    expect(await on()).toBe("Scene break");
    await press(Key.ArrowUp);
    expect(await on()).toBeNull();
    await press(Key.ArrowDown, { times: 2 });
    await type("|");
    await expectMarkdown(/\n\nShe read \\\|it twice/);
  });

  it("go whole with Delete and Backspace, and come back with undo", async () => {
    const without = NOTE.replace(`${LIST}\n\n`, "");
    await press(Key.Home, { ctrl: true });
    await press(Key.End);
    // From the text before it, on it, and with a selection that ends on it.
    await press(Key.Delete);
    await expectMarkdown(without);
    await press("z", { ctrl: true });
    await expectMarkdown(NOTE);
    for (const key of [Key.Delete, Key.Backspace]) {
      await press(Key.Home, { ctrl: true });
      await press(Key.End);
      await press(Key.ArrowRight);
      await press(key);
      await expectMarkdown(without);
      await press("z", { ctrl: true });
      await expectMarkdown(NOTE);
      await press(Key.Home, { ctrl: true });
      await press(Key.End);
      await press(Key.ArrowRight, { shift: true });
      expect(await selected()).toEqual([kept("List")]);
      await press(key);
      await expectMarkdown(without);
      await press("z", { ctrl: true });
      await expectMarkdown(NOTE);
    }
  });

  it("are selected with Shift and the arrows, across several", async () => {
    await press(Key.Home, { ctrl: true });
    await press(Key.ArrowDown, { shift: true, times: 2 });
    expect(await selected()).toEqual([kept("List"), kept("Table")]);
    // They look different from the ones that are not selected.
    const [table, code] = await browser.execute(() =>
      ["Table", "Code"].map((n) => getComputedStyle(document.querySelector(`[data-label^="${n}"]`)).backgroundColor),
    );
    expect(table).not.toBe(code);
    await press(Key.ArrowUp, { shift: true });
    expect(await selected()).toEqual([kept("List")]);
    expect(await clipboardOf("c")).toBe(`Research: lighthouses\n${LIST}`);
    // Without Shift the caret goes to that end.
    await press(Key.ArrowRight);
    expect(await on()).toBe(kept("List"));
  });

  it("are copied and cut from a caret on them", async () => {
    await press(Key.Home, { ctrl: true });
    await press(Key.ArrowDown, { times: 2 });
    expect(await clipboardOf("c")).toBe(TABLE);
    await expectMarkdown(NOTE);
    expect(await clipboardOf("x")).toBe(TABLE);
    await expectMarkdown(NOTE.replace(`${TABLE}\n\n`, ""));
  });

  it("can be typed after where two of them meet", async () => {
    await press(Key.Home, { ctrl: true });
    await press(Key.ArrowDown, { times: 2 });
    expect(await on()).toBe(kept("Table"));
    await type("one");
    await press(Key.Enter);
    await type("two");
    await expectMarkdown(NOTE.replace(TABLE, `${TABLE}\n\none\n\ntwo`));
    await press("z", { ctrl: true, times: 3 });
    await expectMarkdown(NOTE);
    // Pasting goes there too. The click is for WebView2, which gives the page an empty
    // clipboard until the driver has clicked in the window once.
    await editor().click();
    await press(Key.Home, { ctrl: true });
    await press(Key.ArrowRight, { ctrl: true, shift: true });
    expect((await clipboardOf("c")).trim()).toBe("Research");
    await press(Key.Home, { ctrl: true });
    await press(Key.ArrowDown, { times: 2 });
    await press("v", { ctrl: true });
    await expectMarkdown(NOTE.replace(TABLE, `${TABLE}\n\nResearch`));
    await press("z", { ctrl: true });
    await expectMarkdown(NOTE);
    // An input method gets a paragraph before it writes. Key code 229 marks its keys.
    await press(Key.Home, { ctrl: true });
    await press(Key.ArrowDown, { times: 2 });
    await browser.execute(() => {
      const e = new KeyboardEvent("keydown", { key: "Process", bubbles: true, cancelable: true });
      Object.defineProperty(e, "keyCode", { value: 229 });
      document.querySelector('.current .editor').dispatchEvent(e);
    });
    await commitComposition("日本", { start: true });
    await expectMarkdown(NOTE.replace(TABLE, `${TABLE}\n\n日本`));
  });

  it("keep the caret when Lexi's window gets the focus back", async () => {
    await press(Key.Home, { ctrl: true });
    await press(Key.ArrowDown, { times: 2 });
    // What Chromium does then, as it sees no caret between two of them.
    await browser.execute(() => document.getSelection().collapse(document.querySelector("h1").firstChild, 0));
    await browser.pause(100);
    expect(await on()).toBe(kept("Table"));
    // With the mouse it is meant.
    const title = await browser.execute(() => {
      const { x, y, height } = document.querySelector("h1").getBoundingClientRect();
      return { x: Math.round(x + 1), y: Math.round(y + height / 2) };
    });
    await browser.action("pointer").move(title).down().up().perform();
    expect(await on()).toBeNull();
    await type("X");
    await expectMarkdown(NOTE.replace("# Research", "# XResearch"));
  });

  it("are all selected with Ctrl+A, also at the end of the text", async () => {
    await $("button=Sample").click();
    await press("a", { ctrl: true });
    expect(await selected()).toEqual(["Scene break", kept("List")]);
    const copied = await clipboardOf("c");
    expect(copied.startsWith("The lighthouse keeper's daughter\n")).toBe(true);
    expect(copied.endsWith("- (a raw block)")).toBe(true);
    await type("New");
    await expectMarkdown(/\n---\n\n(# )?New\n$/);
    await press("z", { ctrl: true });
    await expectMarkdown(/- \(a raw block\)\n$/);
    // Ctrl+End goes to it.
    await press(Key.Home, { ctrl: true });
    await press(Key.End, { ctrl: true });
    expect(await on()).toBe(kept("List"));
    await type("After");
    await expectMarkdown(/- \(a raw block\)\n\nAfter\n$/);
  });

  it("take the caret from a click, and are selected by dragging", async () => {
    const at = await middleOf(LIST_BLOCK);
    await browser.action("pointer").move(at).down().up().perform();
    expect(await on()).toBe(kept("List"));
    await press(Key.Enter);
    await type("new");
    await expectMarkdown(NOTE.replace(LIST, `${LIST}\n\nnew`));
    await openNote();

    // From the heading into the list.
    const list = await middleOf(LIST_BLOCK);
    const title = await browser.execute(() => {
      const { x, y, height } = document.querySelector("h1").getBoundingClientRect();
      return { x: Math.round(x + 2), y: Math.round(y + height / 2) };
    });
    const drag = (from, to) =>
      browser
        .action("pointer")
        .move(from)
        .down()
        .move({ ...to, duration: 100 })
        .up()
        .perform();
    await drag(title, list);
    expect(await selected()).toEqual([kept("List")]);
    expect(await clipboardOf("c")).toMatch(/lighthouses\n- Fresnel lens\n.*\n {2}1\. nested$/);
    // And from the list up into the heading.
    await drag(list, title);
    expect(await selected()).toEqual([kept("List")]);
    await press(Key.Delete);
    await expectMarkdown(/^#? ?R?\n*\| Light/);
  });

  it("stay when the paragraph above is selected with a triple click and deleted", async () => {
    await press(Key.Home, { ctrl: true });
    const title = await middleOf("h1");
    let action = browser.action("pointer").move(title);
    for (let i = 0; i < 3; i++) action = action.down().up();
    await action.perform();
    expect(await selected()).toEqual([]);
    await press(Key.Delete);
    await expectMarkdown(new RegExp(`^#?\\n*${LIST.slice(0, 14)}`));
  });

  it("leave the caret next to them when deleted, and get one paragraph from Enter", async () => {
    await press(Key.Home, { ctrl: true });
    await press(Key.ArrowDown);
    await press(Key.Delete);
    expect(await on()).toBe(kept("Table"));
    const blocks = () => browser.execute(() => document.querySelectorAll(".current [data-block-id]").length);
    const before = await blocks();
    await press(Key.Enter);
    expect(await blocks()).toBe(before + 1);
    await type("new");
    await expectMarkdown(NOTE.replace(`${LIST}\n\n`, "").replace(TABLE, `${TABLE}\n\nnew`));
  });

  it("are not selected with the paragraph above by Ctrl+Shift+Down", async () => {
    await $("button=Sample").click();
    await press(Key.ArrowDown, { ctrl: true, times: 6 });
    await press(Key.ArrowDown, { ctrl: true, shift: true });
    expect(await selected()).toEqual([]);
    expect(await clipboardOf("c")).toMatch(/^She read .* Tomas\.$/);
    await press(Key.ArrowDown, { ctrl: true, shift: true });
    expect(await selected()).toEqual([kept("List")]);
  });

  it("are reached line by line, and left to the first line", async () => {
    await $("button=Sample").click();
    // Make the last paragraph two lines long. A list comes after it.
    await press(Key.ArrowDown, { ctrl: true, times: 6 });
    await type("The rain had come back and so had the wind. ");
    await press(Key.Home);
    await press(Key.End);
    await press(Key.ArrowDown);
    expect(await on()).toBeNull();
    await press(Key.ArrowDown);
    expect(await on()).toBe(kept("List"));

    // From further right than the first line goes.
    await press(Key.Home, { ctrl: true });
    await press(Key.ArrowDown, { ctrl: true, times: 4 });
    await press("r", { ctrl: true });
    await press(Key.ArrowDown, { ctrl: true });
    await press(Key.ArrowLeft);
    await press(Key.ArrowDown);
    expect(await on()).toBe("Scene break");
    await press(Key.ArrowDown);
    const [caret, first] = await browser.execute(() => {
      const paragraph = document.querySelector(".sceneBreak + .paragraph").getBoundingClientRect();
      return [document.querySelector(".current .caret").getBoundingClientRect(), paragraph].map((box) => box.top);
    });
    expect(Math.abs(caret - first)).toBeLessThan(12);
  });

  it("are let go by End after Ctrl+A, and by a quick click", async () => {
    await $("button=Sample").click();
    await press("a", { ctrl: true });
    await press(Key.End);
    expect(await selected()).toEqual([]);
    expect(await on()).toBe(kept("List"));

    await press("a", { ctrl: true });
    // The button is released before the webview reports the new selection.
    const left = await browser.execute(() => {
      document.getSelection().collapse(document.querySelector("h1").firstChild, 3);
      document.dispatchEvent(new MouseEvent("mouseup", { bubbles: true }));
      return document.getSelection().isCollapsed;
    });
    expect(left).toBe(true);
    await type("X");
    await expectMarkdown(/\n# TheX lighthouse/);
  });

  it("stay in a selection that starts on them with Shift and a click", async () => {
    const list = await middleOf(LIST_BLOCK);
    await browser.action("pointer").move(list).down().up().perform();
    await press(Key.ArrowDown);
    expect(await on()).toBe(kept("Table"));
    const title = await middleOf("h1");
    await browser.actions([
      browser.action("key").down(Key.Shift).pause(150).pause(0).up(Key.Shift),
      browser.action("pointer").move(title).down().up(),
    ]);
    expect(await selected()).toEqual([kept("List"), kept("Table")]);
  });
});
