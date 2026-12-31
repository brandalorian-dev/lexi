// A folder with many files (M3_PLAN, step 11): the Explorer has only the rows
// near what shows in the page, and still every one of them can be reached. Lexi starts with a
// project (wdio.conf.js); Node puts the files into it.

import fs from "node:fs";
import path from "node:path";
import { browser, expect } from "@wdio/globals";
import { become, clickWith, field, focused, item, root, row } from "../explorer.js";
import { Key, press, type } from "../helpers.js";

const COUNT = 400;
const name = (i) => `note ${String(i).padStart(3, "0")}`;
const inPage = () => browser.execute(() => document.querySelectorAll("[role=treeitem]").length);

/** How many rows the tree is high. */
const room = () =>
  browser.execute(() => {
    const tree = document.querySelector("[role=tree]");
    return Math.round(tree.offsetHeight / tree.querySelector("[role=treeitem]").getBoundingClientRect().height);
  });

/** Scrolls the Explorer to a part of its height, from 0 to 1, and waits until that is drawn. */
const scrollTo = (part) =>
  browser.execute(async (part) => {
    const pane = document.querySelector("[role=tree]").closest(".pane");
    pane.scrollTop = part * (pane.scrollHeight - pane.clientHeight);
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(done))));
  }, part);

/** The names of the rows that show in the pane. */
const shown = () =>
  browser.execute(() => {
    const pane = document.querySelector("[role=tree]").closest(".pane").getBoundingClientRect();
    return Array.from(document.querySelectorAll("[role=treeitem]"))
      .filter((row) => {
        const box = row.getBoundingClientRect();
        return box.bottom > pane.top && box.top < pane.bottom;
      })
      .map((row) => row.querySelector(".name").textContent);
  });

describe("Many files", () => {
  it("are not all in the page, and the keys still reach the last one", async () => {
    await item("start").waitForDisplayed({ timeout: 30_000 });
    // The watcher starts right after the project shows.
    await browser.pause(500);
    const many = path.join(root, "Research", "many");
    fs.mkdirSync(many, { recursive: true });
    for (let i = 0; i < COUNT; i++) fs.writeFileSync(path.join(many, `${name(i)}.md`), `Note ${i}\n`);
    await item("Research").click();
    await item("many").waitForExist({ timeout: 10_000 });
    await item("many").click();
    await item(name(0)).waitForExist();
    // Lexi can have read the folder while the files were still being written.
    await browser.waitUntil(async () => (await room()) > COUNT, { timeout: 30_000 });
    expect(await inPage()).toBeLessThan(COUNT / 2);
    await expect(item(name(COUNT - 1))).not.toBeExisting();

    await press(Key.End);
    await become(focused, "Archive");
    expect(await shown()).toContain("Archive");
    expect(await shown()).toContain(name(COUNT - 1));
    await expect(item("start")).not.toBeExisting();
    await press(Key.ArrowUp, { times: 3 });
    await become(focused, name(COUNT - 3));
    await press(Key.Home);
    await become(focused, "Publications");
    expect(await shown()).toContain("Publications");
    expect(await inPage()).toBeLessThan(COUNT / 2);
  });

  it("show what is scrolled to, and keep the row with the focus", async () => {
    await scrollTo(0.5);
    const middle = await shown();
    expect(middle.length).toBeGreaterThan(5);
    expect(middle).toContain(name(COUNT / 2));
    await scrollTo(1);
    expect(await shown()).toContain(name(COUNT - 1));
    await expect(item("Book")).not.toBeExisting();
    expect(await inPage()).toBeLessThan(COUNT / 2);
    // The first row is far away, and still has the focus: the keys go on from it.
    await become(focused, "Publications");
    await press(Key.ArrowDown);
    await become(focused, "Book");
    expect(await shown()).toContain("Book");
  });

  it("are all as high as each other, whatever script their names are in", async () => {
    const other = path.join(root, "Research", "many", "zz物語.md");
    fs.writeFileSync(other, "Note\n");
    await scrollTo(1);
    await item("zz物語").waitForExist({ timeout: 10_000 });
    const [here, all] = await browser.execute(() => {
      const height = (row) => row.getBoundingClientRect().height;
      const rows = Array.from(document.querySelectorAll("[role=treeitem]"));
      return [height(rows.find((r) => r.textContent.includes("物語"))), rows.map(height)];
    });
    expect(here).toBeGreaterThan(10);
    expect(all.every((h) => h === here)).toBe(true);
    fs.rmSync(other);
    await item("zz物語").waitForExist({ timeout: 10_000, reverse: true });
  });

  it("are where they were when the Explorer shows again", async () => {
    await scrollTo(0.5);
    const before = await shown();
    const isGone = () => browser.execute(() => document.querySelector("[role=tree]").offsetHeight === 0);
    for (const key of ["F8", "F11"]) {
      if (key === "F11") {
        await item(name(COUNT / 2)).click();
        await browser.waitUntil(async () => (await row()).includes(name(COUNT / 2)));
      }
      await press(Key[key]);
      await browser.waitUntil(isGone);
      await press(Key[key]);
      await browser.waitUntil(async () => !(await isGone()));
      await browser.pause(300);
      expect(await shown()).toEqual(before);
      expect(await room()).toBeGreaterThan(COUNT);
    }
  });

  it("keep the focus on a row that is dragged far away and let go of", async () => {
    await scrollTo(0.5);
    const [first, last] = [name(COUNT / 2), name(COUNT / 2 + 4)];
    await item(first).click();
    await clickWith(Key.Shift, last);
    await become(focused, last);
    const at = await browser.execute((path) => {
      const pane = document.querySelector("[role=tree]").closest(".pane").getBoundingClientRect();
      const row = document.querySelector(`[data-path="${path}"]`).getBoundingClientRect();
      return { x: Math.round(row.x + 40), y: Math.round(row.y + row.height / 2), edge: Math.round(pane.bottom - 8) };
    }, `Research/many/${first}.md`);
    const mouse = () => browser.action("pointer", { id: "mouse", parameters: { pointerType: "mouse" } });
    await mouse()
      .move({ x: at.x, y: at.y })
      .down()
      .move({ x: at.x + 3, y: at.y + 8, duration: 30 })
      .move({ x: at.x, y: at.edge, duration: 100 })
      .perform(true);
    // At the edge the tree scrolls, until the row is far away.
    await browser.waitUntil(async () => (await shown()).includes(name(COUNT - 1)), { timeout: 30_000 });
    await press(Key.Escape);
    await mouse().up().perform();
    await become(focused, first);
    await press(Key.ArrowDown);
    await become(focused, name(COUNT / 2 + 1));
    expect(await shown()).toContain(name(COUNT / 2 + 1));
  });

  it("can be opened and renamed wherever they are", async () => {
    const far = name(COUNT / 2);
    await scrollTo(0.5);
    await item(far).click();
    await browser.waitUntil(async () => (await row()).includes(`[${far}]`));
    await press(Key.F2);
    await expect(field()).toBeFocused();
    await expect(field()).toHaveValue(far);
    await type("zz");
    await press(Key.Enter);
    await browser.waitUntil(async () => (await row()).includes("[zz]"));
    // Wherever it is now, the tree shows it.
    await become(focused, "zz");
    expect(await shown()).toContain("zz");
    expect(fs.existsSync(path.join(root, "Research", "many", "zz.md"))).toBe(true);
  });
});
