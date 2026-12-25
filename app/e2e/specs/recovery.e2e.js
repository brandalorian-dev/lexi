// Text that survives a crash (M3_PLAN section 3.7): Lexi is killed while there is unsaved
// text. It starts with a project (wdio.conf.js).

import { spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { browser, expect, $ } from "@wdio/globals";
import { become, book, item, root, row } from "../explorer.js";
import { editor, expectMarkdown, Key, press, type } from "../helpers.js";

const data = process.env.LEXI_DATA ?? "";
const file = (name) => path.join(book, `${name}.md`);
const dialog = () => $('dialog[open][aria-labelledby="recovery-title"]');
const button = (label) => $(`button[aria-label="${label}"]`);
const news = () => browser.execute(() => document.querySelector(".news").textContent);

/** The texts kept now, and the running Lexi's process, whose number is in the folder's name. */
function kept() {
  const base = path.join(data, "recovery");
  if (!fs.existsSync(base)) return { texts: [], pid: null };
  const folders = fs.readdirSync(base).filter((name) => !name.endsWith(".lock"));
  const read = (folder) =>
    fs
      .readdirSync(path.join(base, folder))
      .filter((name) => name.endsWith(".json"))
      .map((name) => JSON.parse(fs.readFileSync(path.join(base, folder, name), "utf8")).copy.text);
  return { texts: folders.flatMap(read).sort(), pid: folders.length === 1 ? Number.parseInt(folders[0], 10) : null };
}

const keeps = (texts) =>
  browser.waitUntil(() => JSON.stringify(kept().texts) === JSON.stringify(texts), {
    timeout: 8_000,
    timeoutMsg: `the copies did not become ${JSON.stringify(texts)}`,
  });

/** Ends Lexi as a crash does, and starts it again. */
async function crash() {
  process.kill(kept().pid, "SIGKILL");
  await browser.reloadSession();
}

describe("After a crash", () => {
  it("offers all unsaved texts", async () => {
    await item("start").waitForDisplayed({ timeout: 30_000 });
    await item("start").doubleClick();
    await become(row, "[start]");
    await editor().click();
    await press(Key.End);
    await type(" Mine.");
    // Another program changes the file, so Lexi cannot save.
    fs.writeFileSync(file("start"), "Theirs.\n");
    await $("button=Choose what to do…").waitForExist();
    await item("storm").doubleClick();
    await become(row, "start [storm]");
    await $("button=Empty").click();
    await become(row, "start storm [Untitled]");
    await editor().click();
    await type("A draft");
    await keeps(["A draft\n", "This is start. Mine.\n"]);

    await crash();
    await dialog().waitForDisplayed({ timeout: 30_000 });
    // The project was open in the one that crashed, and is not in use any more.
    await item("start").waitForExist();
    await expect(dialog()).toHaveText(expect.stringContaining("This is start. Mine."));
    await button("Restore start.md").click();
    await button("Restore start.md").waitForExist({ reverse: true });
    await button("Restore Untitled").click();
    await dialog().waitForExist({ reverse: true });
    // Beside the tab that was shown.
    await become(row, "start [Untitled] storm");
    await expectMarkdown("A draft\n");
    // The page has the focus.
    await press(Key.End, { ctrl: true });
    await type("!");
    await expectMarkdown("A draft!\n");
    await $("[data-tab]*=start").click();
    await expectMarkdown("This is start. Mine.\n");
    await expect($("button=Choose what to do…")).toBeExisting();
    expect(fs.readFileSync(file("start"), "utf8")).toBe("Theirs.\n");
    await keeps(["A draft!\n", "This is start. Mine.\n"]);
  });

  it("offers them again if they were not saved then either, and discards them", async () => {
    await crash();
    await dialog().waitForDisplayed({ timeout: 30_000 });
    await button("Discard Untitled").click();
    await $("button=Discard").click();
    await button("Discard Untitled").waitForExist({ reverse: true });
    await button("Discard start.md").click();
    await $("button=Discard").click();
    await dialog().waitForExist({ reverse: true });
    expect(kept().texts).toEqual([]);
    expect(fs.readFileSync(file("start"), "utf8")).toBe("Theirs.\n");
  });

  it("has all but the last seconds of typing that did not stop", async () => {
    await item("calm").doubleClick();
    await browser.waitUntil(async () => (await row()).includes("[calm]"));
    await editor().click();
    await press(Key.End, { ctrl: true });
    const start = Date.now();
    /** When each character was typed. */
    const typed = [];
    while (Date.now() - start < 11_000) {
      await type("x");
      typed.push(Date.now());
      await browser.pause(300);
    }
    const last = Date.now();
    await crash();
    expect(fs.readFileSync(file("calm"), "utf8")).toBe("This is calm.\n");
    await dialog().waitForDisplayed({ timeout: 30_000 });
    await button("Restore calm.md").click();
    await dialog().waitForExist({ reverse: true });
    await expectMarkdown(/^This is calm\.x+\n$/);
    const [text] = kept().texts;
    const lost = typed.length - (text.match(/x/g)?.length ?? 0);
    const ms = lost > 0 ? last - typed[typed.length - lost] : 0;
    console.log(`\nLexi recovery: ${lost} of ${typed.length} characters lost, the first typed ${ms} ms before the crash\n`);
    expect(ms).toBeLessThan(5_000);
    // Nothing is written until the user goes on.
    expect(await news()).toContain("Restored");
    await browser.pause(4_000);
    expect(fs.readFileSync(file("calm"), "utf8")).toBe("This is calm.\n");
    await press("s", { ctrl: true });
    await browser.waitUntil(() => fs.readFileSync(file("calm"), "utf8") === text);
    await keeps([]);
  });

  it("does not open a project that another Lexi has open", async () => {
    const other = path.join(path.dirname(root), "Other");
    fs.cpSync(root, other, { recursive: true });
    const second = spawn(process.env.LEXI_APP, [], { env: { ...process.env, LEXI_OPEN: other, LEXI_DEBUG: "" }, stdio: "ignore" });
    try {
      // It has the project once it has noted that it was opened.
      const isNoted = () =>
        fs
          .readdirSync(path.join(data, "projects"))
          .filter((name) => name.endsWith(".json"))
          .some((name) => fs.readFileSync(path.join(data, "projects", name), "utf8").includes("Other"));
      // Starting takes more than 30 s on GitHub's Linux machines.
      await browser.waitUntil(isNoted, { timeout: 90_000, timeoutMsg: "the second Lexi did not open its project" });
      await press("w", { ctrl: true });
      await $('button[aria-label="Project menu"]').click();
      await $('//*[@role="menuitem"][span="Close project"]').click();
      const recent = $(`//button[contains(., "${path.basename(other)}") and contains(@class, "recent")]`);
      await recent.waitForDisplayed();
      await recent.click();
      await expect($("[role=alert]")).toHaveText(expect.stringContaining("open in another window of Lexi"));
      second.kill("SIGKILL");
      await new Promise((resolve) => (second.exitCode === null && second.signalCode === null ? second.once("exit", resolve) : resolve()));
      await recent.click();
      await item("storm").waitForExist();
      await expect($("[role=alert]")).not.toBeExisting();
    } finally {
      second.kill("SIGKILL");
    }
  });
});
