// A folder with many files (M3_PLAN, step 11): the Explorer has only the rows
// near what shows in the page, and still every one of them can be reached. Lexi starts with a
// project (wdio.conf.js); Node puts the files into it.

import fs from "node:fs";
import path from "node:path";
import { browser, expect } from "@wdio/globals";
import { become, choose, field, focused, item, root, row } from "../explorer.js";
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
    expect(await room()).toBeGreaterThan(COUNT);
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

  it("can be opened and renamed wherever they are", async () => {
    const far = name(COUNT / 2);
    await scrollTo(0.5);
    await item(far).click();
    await browser.waitUntil(async () => (await row()).includes(`[${far}]`));
    // The keys are for the page now: the name is changed from the menu.
    await choose(far, "Rename…");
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
