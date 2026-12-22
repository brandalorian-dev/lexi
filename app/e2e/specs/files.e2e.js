// Opening and saving a real file (M2_PLAN section 3.2). wdio.conf.js starts Lexi
// with a new file for this spec: "First" and "Second", with a byte order mark and
// Windows line endings. A driver cannot use the system's file dialogs; what follows
// from them is in src/lib/files.test.ts.

import fs from "node:fs";
import { browser, expect, $ } from "@wdio/globals";
import { editor, expectMarkdown, Key, press, type } from "../helpers.js";

const file = () => process.env.LEXI_OPEN ?? "";
const onDisk = () => fs.readFileSync(file(), "utf8");
const title = () => browser.execute(() => document.title);

async function waitForTitle(expected) {
  await browser.waitUntil(async () => (await title()) === expected, {
    timeout: 10_000,
    timeoutMsg: `title did not become ${expected}`,
  });
}

async function waitForDisk(expected, timeout) {
  await browser.waitUntil(() => onDisk() === expected, {
    timeout,
    interval: 100,
    timeoutMsg: `file did not become ${JSON.stringify(expected)}`,
  });
}

/** Loads the interface again, which opens the file from disk as a start does. */
async function reopen() {
  await browser.refresh();
  await editor().waitForExist({ timeout: 30_000 });
  await waitForTitle("chapter.md – Lexi");
}

describe("Files", () => {
  it("opens the file named at start", async () => {
    await waitForTitle("chapter.md – Lexi");
    await expectMarkdown("\ufeffFirst\r\n\r\nSecond\r\n");
  });

  it("saves with Ctrl+S and keeps the byte order mark and line endings", async () => {
    await editor().click();
    await press(Key.Home, { ctrl: true });
    await type("The ");
    await waitForTitle("● chapter.md – Lexi");
    await press("s", { ctrl: true });
    await waitForDisk("\ufeffThe First\r\n\r\nSecond\r\n", 2_000);
    await waitForTitle("chapter.md – Lexi");
  });

  it("opens again as it was saved", async () => {
    await reopen();
    await expectMarkdown("\ufeffThe First\r\n\r\nSecond\r\n");
  });

  it("saves by itself after a pause", async () => {
    await editor().click();
    await press(Key.End, { ctrl: true });
    await type("!");
    await waitForDisk("\ufeffThe First\r\n\r\nSecond!\r\n", 10_000);
    await waitForTitle("chapter.md – Lexi");
  });

  it("does not overwrite changes made by another program", async () => {
    fs.writeFileSync(file(), "Theirs\n");
    await type("?");
    const choose = await $("button=Choose what to do…");
    await choose.waitForDisplayed({ timeout: 10_000 });
    expect(onDisk()).toBe("Theirs\n");
    await choose.click();
    await $("button=Use the one on disk").click();
    await expectMarkdown("Theirs\n");
    await choose.waitForExist({ reverse: true });
    expect(onDisk()).toBe("Theirs\n");
  });

  it("saves a named file before New, and asks about untitled text", async () => {
    await press(Key.End, { ctrl: true });
    await type("+");
    await press("n", { ctrl: true });
    await waitForTitle("Untitled – Lexi");
    expect(onDisk()).toBe("Theirs+\n");

    await type("draft");
    await press("n", { ctrl: true });
    const discard = await $("button=Don't save");
    await discard.waitForDisplayed();
    await press(Key.Escape);
    await discard.waitForDisplayed({ reverse: true });
    // The page has the focus again.
    await type("!");
    await expectMarkdown("draft!\n");
    await press("n", { ctrl: true });
    await discard.waitForDisplayed();
    await discard.click();
    await expectMarkdown("");
    await waitForTitle("Untitled – Lexi");
  });

  it("asks before the window closes with unsaved text", async () => {
    await type("draft");
    // What the shell sends when the close button is pressed.
    await browser.execute(() => {
      window.__TAURI_INTERNALS__.invoke("plugin:event|emit_to", {
        target: { kind: "Window", label: "main" },
        event: "tauri://close-requested",
        payload: null,
      });
    });
    const discard = await $("button=Don't save");
    await discard.waitForDisplayed();
    await press(Key.Escape);
    await discard.waitForDisplayed({ reverse: true });
    await expectMarkdown("draft\n");
  });

  it("logs the times to read and save 100,000 words", async () => {
    // Logged, not checked: CI machines are slow and uneven (see timing.e2e.js).
    const paragraph = `${"Seven words are in this short sentence. ".repeat(14).trim()}\n\n`;
    fs.writeFileSync(file(), paragraph.repeat(1_021));
    await reopen();
    const stat = await $("span*=File read");
    const read = await stat.getText();
    await editor().click();
    await type("x");
    await press("s", { ctrl: true });
    await browser.waitUntil(async () => !(await stat.getText()).endsWith("–"), { timeout: 10_000 });
    console.log(`\nLexi files, 100,000 words: ${read.split(" · ")[0]} · ${(await stat.getText()).split(" · ")[1]}\n`);
  });
});
