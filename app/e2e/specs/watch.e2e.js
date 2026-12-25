// Files changed behind Lexi's back (M3_PLAN section 3.6). Lexi starts with a project
// (wdio.conf.js); here Node is the other program.

import fs from "node:fs";
import path from "node:path";
import { browser, expect, $ } from "@wdio/globals";
import { become, book, field, focused, item, rest, root, row, tree } from "../explorer.js";
import { editor, expectMarkdown, Key, press, type } from "../helpers.js";

const file = (name) => path.join(book, `${name}.md`);
const news = () => browser.execute(() => document.querySelector(".news").textContent);
const conflict = (text) => $(`//*[@role="alert"][contains(., "${text}")]`);

/** Windows refuses while Lexi reads the file, or one in the folder. */
const rename = (from, to) =>
  browser.waitUntil(() => {
    try {
      fs.renameSync(from, to);
      return true;
    } catch (error) {
      if (error.code === "EPERM" || error.code === "EBUSY") return false;
      throw error;
    }
  });

describe("Another program", () => {
  it("makes a file, and the Explorer shows it soon", async () => {
    await item("start").waitForDisplayed({ timeout: 30_000 });
    // The watcher starts right after the project shows.
    await browser.pause(500);
    const t0 = Date.now();
    fs.writeFileSync(file("extra"), "This is extra.\n");
    await item("extra").waitForExist({ interval: 50 });
    const ms = Date.now() - t0;
    console.log(`\nLexi watcher: a new file shows after ${ms} ms\n`);
    expect(ms).toBeLessThan(2_000);
    await become(tree, `Publications Book start storm calm end extra ${rest}`);
  });

  it("makes a folder with something in it, and deletes it", async () => {
    fs.mkdirSync(path.join(book, "Part"));
    fs.writeFileSync(path.join(book, "Part", "one.md"), "One\n");
    await item("Part").waitForExist();
    fs.rmSync(path.join(book, "Part"), { recursive: true });
    await item("Part").waitForExist({ reverse: true });
  });

  it("changes the open file, which is read again", async () => {
    await item("start").doubleClick();
    await become(row, "[start]");
    await editor().click();
    await press(Key.End);
    await type(" Yes.");
    await browser.waitUntil(() => fs.readFileSync(file("start"), "utf8") === "This is start. Yes.\n", { timeout: 10_000 });
    // Lexi's own change is no news.
    await browser.pause(1_500);
    expect(await news()).toBe("");

    fs.writeFileSync(file("start"), "Before.\n\nThis is start. Yes.\n");
    await expectMarkdown("Before.\n\nThis is start. Yes.\n");
    expect(await news()).toContain("Read again");
    // Nothing of what was before comes back.
    await press("z", { ctrl: true });
    await expectMarkdown("Before.\n\nThis is start. Yes.\n");
    // The caret is still behind "Yes."
    await type("!");
    await expectMarkdown("Before.\n\nThis is start. Yes.!\n");
    expect(await news()).toBe("");
    await browser.waitUntil(() => fs.readFileSync(file("start"), "utf8").endsWith("!\n"), { timeout: 10_000 });
  });

  it("changes a long file, and the place on the screen stays", async () => {
    const lines = Array.from({ length: 200 }, (_, i) => `Line ${i}`).join("\n\n");
    fs.writeFileSync(file("extra"), `${lines}\n`);
    await item("extra").doubleClick();
    await become(row, "start [extra]");
    await browser.execute(() => (document.querySelector(".current .desk").scrollTop = 2_000));
    const place = () =>
      browser.execute(() => {
        const line = Array.from(document.querySelectorAll(".current [data-block-id]")).find((b) => b.textContent === "Line 100");
        return line ? Math.round(line.getBoundingClientRect().top) : null;
      });
    const before = await place();
    fs.writeFileSync(file("extra"), `New\n\nNewer\n\n${lines}\n`);
    await browser.waitUntil(async () => (await news()).includes("Read again"));
    expect(Math.abs((await place()) - before)).toBeLessThan(3);
    // Not from where it was saved, but on the screen.
    expect(await browser.execute(() => document.querySelector(".current .desk").scrollTop)).toBeGreaterThan(2_000);
  });

  it("renames the open file, and its tab goes along", async () => {
    await rename(file("extra"), file("more"));
    await become(row, "start [more]");
    expect(await news()).toContain("moved or renamed");
    await expect(conflict("was moved or deleted")).not.toBeExisting();
    await editor().click();
    await press(Key.Home, { ctrl: true });
    await type("The ");
    await browser.waitUntil(() => fs.readFileSync(file("more"), "utf8").startsWith("The New\n"), { timeout: 10_000 });
    expect(fs.existsSync(file("extra"))).toBe(false);
  });

  it("renames the folder with the open files", async () => {
    await rename(book, path.join(root, "Publications", "Novel"));
    await item("Novel").waitForExist();
    const moved = path.join("Novel", "more.md");
    await browser.waitUntil(() => browser.execute((end) => document.querySelector(".path").textContent.includes(end), moved));
    await rename(path.join(root, "Publications", "Novel"), book);
    await browser.waitUntil(() =>
      browser.execute((end) => document.querySelector(".path").textContent.includes(end), path.join("Book", "more.md")),
    );
    await become(row, "start [more]");
  });

  it("changes the file while there is unsaved text: Lexi asks", async () => {
    await type("Really ");
    fs.writeFileSync(file("more"), "Theirs\n");
    await conflict("was changed by another program").waitForExist();
    await $("button=Choose what to do…").click();
    await $("button=Use the one on disk").click();
    await expectMarkdown("Theirs\n");
    await expect(conflict("was changed by another program")).not.toBeExisting();
  });

  it("changes the tree while a name is asked for: the focus stays in the page", async () => {
    // Closed and opened again: that leaves the focus in the tree.
    await item("Book").click();
    await item("Book").click();
    await press(Key.ArrowDown, { times: 3 });
    await become(focused, "calm");
    await press(Key.F2);
    await field().waitForExist();
    await press(Key.Tab, { ctrl: true });
    await press(Key.Tab, { ctrl: true });
    await become(row, "start [more]");
    await browser.waitUntil(() => browser.execute(() => document.activeElement.matches('.current .editor')));
    fs.writeFileSync(file("another"), "Another\n");
    await item("another").waitForExist();
    await press(Key.End, { ctrl: true });
    await type("!");
    await expectMarkdown("Theirs!\n");
    await expect(field()).toHaveValue("calm");
    await field().click();
    await press(Key.Escape);
    await browser.waitUntil(() => fs.readFileSync(file("more"), "utf8") === "Theirs!\n", { timeout: 10_000 });
  });

  it("deletes the open file, and brings it back", async () => {
    fs.rmSync(file("more"));
    await conflict("was moved or deleted").waitForExist();
    await expectMarkdown("Theirs!\n");
    fs.writeFileSync(file("more"), "Theirs!\n");
    await conflict("was moved or deleted").waitForExist({ reverse: true });
  });
});

describe("The window getting the focus", () => {
  it("makes Lexi look at files that nobody watches", async () => {
    const outside = path.join(path.dirname(root), "outside.md");
    fs.writeFileSync(outside, "One\n");
    // Opening it takes the system's dialog, so a link in the project stands in for it: what
    // it leads to is not in the watched folder.
    try {
      fs.symlinkSync(outside, file("link"));
    } catch {
      return; // Windows needs a right for that.
    }
    await item("link").waitForExist();
    await item("link").doubleClick();
    await become(row, "start more [link]");
    fs.writeFileSync(outside, "Two\n");
    // Windows may have noticed by now, which is fine.
    await browser.execute(() => window.dispatchEvent(new FocusEvent("focus")));
    await expectMarkdown("Two\n");
  });

  it("makes Lexi watch the folder that is there now", async function () {
    // Windows may not let go of the watched folder.
    if (process.platform === "win32") this.skip();
    const [copy, old] = [`${root} copy`, `${root} old`];
    fs.cpSync(root, copy, { recursive: true, verbatimSymlinks: true });
    fs.renameSync(root, old);
    fs.renameSync(copy, root);
    await browser.pause(1_000);
    await browser.execute(() => window.dispatchEvent(new FocusEvent("focus")));
    await browser.pause(1_000);
    fs.writeFileSync(file("later"), "Later\n");
    await item("later").waitForExist();
  });
});
