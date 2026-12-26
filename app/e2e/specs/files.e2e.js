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

async function waitForTitle(expected, timeout = 10_000) {
  const matches = (text) => (expected instanceof RegExp ? expected.test(text) : text === expected);
  let last;
  await browser
    .waitUntil(async () => matches((last = await title())), { timeout })
    .catch(() => {
      throw new Error(`title did not become ${expected}, it is ${last}`);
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
  const started = performance.now();
  await browser.refresh();
  await editor().waitForExist({ timeout: 30_000 });
  const loaded = performance.now();
  const isOpen = await waitForTitle("chapter.md – Lexi", 2_000).then(() => true, () => false);
  if (isOpen) return;
  // On CI the file has opened 10 seconds and more after the window was there. What waits:
  // the shell, all of it or one command, or the page?
  const state = await browser.execute(async () => {
    const times = ["debug_panel_wanted", "startup", "found_copies", "list_fonts"].map(async (name) => {
      const start = performance.now();
      const limit = new Promise((done) => setTimeout(() => done("no answer"), 20_000));
      const answer = await Promise.race([window.__TAURI_INTERNALS__.invoke(name), limit]).catch(String);
      return `${name}: ${Math.round(performance.now() - start)} ms, ${JSON.stringify(answer)?.slice(0, 80)}`;
    });
    const frame = new Promise((done) => requestAnimationFrame(() => done("a frame")));
    const drawn = await Promise.race([frame, new Promise((done) => setTimeout(() => done("no frame"), 2_000))]);
    const page = `${document.visibilityState}, ${drawn}, tabs: ${document.querySelector("[data-tab-row]")?.textContent}`;
    return [page, `the page is ${Math.round(performance.now())} ms old`, ...(await Promise.all(times))];
  });
  await waitForTitle("chapter.md – Lexi", 60_000);
  const [load, open] = [loaded - started, performance.now() - loaded].map(Math.round);
  console.log([`Slow start: ${load} ms to load, ${open} ms to open the file`, ...state].join("\n  "));
}

/** What the shell sends when the close button is pressed. */
async function requestClose() {
  await browser.execute(() => {
    window.__TAURI_INTERNALS__.invoke("plugin:event|emit_to", {
      target: { kind: "Window", label: "main" },
      event: "tauri://close-requested",
      payload: null,
    });
  });
}

describe("Files", () => {
  it("opens the file named at start", async () => {
    // The first start on a CI machine is slow.
    await waitForTitle("chapter.md – Lexi", 30_000);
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

  it("saves from the find bar, where the next keys go too", async () => {
    await press("f", { ctrl: true });
    await type("Fir");
    await press("s", { ctrl: true });
    await type("st");
    await expect($('input[aria-label="Find"]')).toHaveValue("First");
    await press(Key.Escape);
    await expectMarkdown("\ufeffThe First\r\n\r\nSecond\r\n");
  });

  it("opens again as it was saved", async () => {
    await reopen();
    await expectMarkdown("\ufeffThe First\r\n\r\nSecond\r\n");
  });

  it("keeps blank paragraphs when the file is opened again", async () => {
    const before = onDisk();
    const blocks = () => browser.execute(() => document.querySelectorAll(".current [data-block-id]").length);
    await editor().click();
    await press(Key.Home, { ctrl: true });
    await press(Key.End);
    await press(Key.Enter, { times: 2 });
    await press("s", { ctrl: true });
    const saved = "\ufeffThe First\r\n\r\n&nbsp;\r\n\r\n&nbsp;\r\n\r\nSecond\r\n";
    await waitForDisk(saved, 2_000);
    await reopen();
    await expectMarkdown(saved);
    expect(await blocks()).toBe(4);
    // They are empty: typing in one leaves nothing of what stood for it.
    await editor().click();
    await press(Key.Home, { ctrl: true });
    await press(Key.ArrowDown);
    await type("x");
    await expectMarkdown(saved.replace("&nbsp;", "x"));
    await press("s", { ctrl: true });
    await waitForDisk(saved.replace("&nbsp;", "x"), 2_000);
    fs.writeFileSync(file(), before);
    await reopen();
  });

  it("locks the style when the header cannot be read", async () => {
    const before = onDisk();
    const text = "---\ntitle: a: b\n---\n\nFirst\n";
    fs.writeFileSync(file(), text);
    await reopen();
    await expect($("#style-size")).toBeDisabled();
    await expect($("#style-font")).toBeDisabled();
    await expect($("p*=is not valid YAML")).toBeExisting();
    await expectMarkdown(text);
    fs.writeFileSync(file(), before);
    await reopen();
    await expect($("#style-size")).toBeEnabled();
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

  it("saves a named file before its tab closes, and asks about untitled text", async () => {
    await press(Key.End, { ctrl: true });
    await type("+");
    await press("n", { ctrl: true });
    await waitForTitle("Untitled – Lexi");
    await type("draft");
    await press(Key.Tab, { ctrl: true });
    await waitForTitle(/chapter\.md – Lexi$/);
    await press("w", { ctrl: true });
    await waitForTitle("● Untitled – Lexi");
    expect(onDisk()).toBe("Theirs+\n");

    await press("w", { ctrl: true });
    const discard = await $("button=Don't save");
    await discard.waitForDisplayed();
    await press(Key.Escape);
    await discard.waitForDisplayed({ reverse: true });
    // The page has the focus again.
    await type("!");
    await expectMarkdown("draft!\n");
    await press("w", { ctrl: true });
    await discard.waitForDisplayed();
    await discard.click();
    await waitForTitle("Lexi");
    await press("n", { ctrl: true });
    await waitForTitle("Untitled – Lexi");
    await expectMarkdown("");
  });

  it("asks before the window closes with unsaved text", async () => {
    await type("draft");
    await requestClose();
    const discard = await $("button=Don't save");
    await discard.waitForDisplayed();
    await press(Key.Escape);
    await discard.waitForDisplayed({ reverse: true });
    await expectMarkdown("draft\n");
  });

  it("counts an unfinished composition when the window closes", async () => {
    await press("w", { ctrl: true });
    const discard = await $("button=Don't save");
    await discard.waitForDisplayed();
    await discard.click();
    await waitForTitle("Lexi");
    await press("n", { ctrl: true });
    await expectMarkdown("");
    // As an input method does it, without the end (see commitComposition).
    await browser.execute(() => {
      const host = document.querySelector('.current .editor');
      host.dispatchEvent(new CompositionEvent("compositionstart", { data: "", bubbles: true }));
      host.querySelector(".current [data-block-id]").prepend(document.createTextNode("日本"));
    });
    await requestClose();
    await discard.waitForDisplayed();
    await press(Key.Escape);
    await discard.waitForDisplayed({ reverse: true });
    await expectMarkdown("日本\n");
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
