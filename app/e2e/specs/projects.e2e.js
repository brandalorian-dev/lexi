// Projects and the Explorer (M3_PLAN sections 3.4 and 3.5). Lexi starts without a file. A
// driver cannot use the system's folder dialog, so the paths are typed.

import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { browser, expect, $ } from "@wdio/globals";
import { editor, expectMarkdown, Key, press, type } from "../helpers.js";

const base = fs.mkdtempSync(path.join(os.tmpdir(), "lexi-e2e-projects-"));
const root = path.join(base, "My Saga");
const book = path.join(root, "Publications", "Book One");
const item = (name) => $(`//*[@role="treeitem"][span[@class and normalize-space()="${name}"]]`);
const button = (name) => $(`button=${name}`);
const start = () => $('[aria-label="Start"]');

const row = () =>
  browser.execute(() =>
    Array.from(document.querySelectorAll("[data-tab-row] [role=tab]"), (t) => {
      const name = (t.classList.contains("temporary") ? "~" : "") + (t.lastChild?.textContent?.trim() ?? "");
      return t.getAttribute("aria-selected") === "true" ? `[${name}]` : name;
    }).join(" "),
  );
const tree = () =>
  browser.execute(() =>
    Array.from(document.querySelectorAll("[role=treeitem], .naming"), (t) =>
      t.matches(".naming") ? "…" : t.querySelector(".name").textContent,
    ).join(" / "),
  );

async function become(read, expected) {
  let last;
  await browser
    .waitUntil(async () => (last = await read()) === expected)
    .catch(() => {
      throw new Error(`expected ${expected}, but it was ${last}`);
    });
}

async function fill(id, value) {
  await $(id).click();
  await press("a", { ctrl: true });
  await type(value);
  await expect($(id)).toHaveValue(value);
}

describe("Projects", () => {
  after(() => fs.rmSync(base, { recursive: true, force: true }));

  it("starts with the start screen", async () => {
    await start().waitForDisplayed({ timeout: 30_000 });
    await expect(editor()).not.toBeDisplayed();
    await expect($("h2=Recent projects")).not.toBeExisting();
    await expect($("p=No project is open.")).toBeDisplayed();
  });

  it("makes a project and opens its first file", async () => {
    await button("New project…").click();
    await expect($("#project-name")).toBeFocused();
    await expect(button("Create project")).toBeDisabled();
    await fill("#project-name", "My Saga");
    await browser.waitUntil(async () => (await $("#project-folder").getValue()) !== "");
    await fill("#project-folder", path.join(base, "nowhere"));
    await button("Create project").click();
    await expect($("dialog [role=alert]")).toHaveText(expect.stringContaining("does not exist"));
    // Nothing happens behind the dialog.
    await press("n", { ctrl: true });
    expect(await row()).toBe("");
    await fill("#project-folder", base);
    await press(Key.Enter);
    await become(row, "[Chapter 1]");
    await expect(start()).not.toBeExisting();
    await become(tree, "Publications / Book One / Chapter 1 / Compendium / Research / Archive");
    await expect(item("Chapter 1")).toHaveAttribute("aria-selected", "true");
    expect(fs.existsSync(path.join(root, "lexi.yaml"))).toBe(true);
    await type("Once");
    await expectMarkdown("Once\n");
    await browser.waitUntil(() => fs.readFileSync(path.join(book, "Chapter 1.md"), "utf8") === "Once\n", {
      timeout: 10_000,
    });
  });

  it("makes a new file where its name was typed", async () => {
    await press("n", { ctrl: true });
    await become(tree, "Publications / Book One / Chapter 1 / … / Compendium / Research / Archive");
    await type("Chapter 1");
    await press(Key.Enter);
    await expect($("#naming-error")).toHaveText(expect.stringContaining("already"));
    await press("a", { ctrl: true });
    await type("Who is there?");
    await press(Key.Enter);
    await become(row, "Chapter 1 [Who is there?]");
    await become(tree, "Publications / Book One / Chapter 1 / Who is there? / Compendium / Research / Archive");
    expect(fs.existsSync(path.join(book, "Who is there.md"))).toBe(true);
    // The keys are for the new text at once.
    await type("Me");
    await expectMarkdown(/Me\n$/);
    await press("n", { ctrl: true });
    await expect($(".naming input")).toBeFocused();
    await press(Key.Escape);
    await become(tree, "Publications / Book One / Chapter 1 / Who is there? / Compendium / Research / Archive");
    await type("!");
    await expectMarkdown(/Me!\n$/);
  });

  it("takes a click elsewhere as the end of the name", async () => {
    const before = "Publications / Book One / Chapter 1 / Who is there? / Compendium / Research / Archive";
    await press("n", { ctrl: true });
    await expect($(".naming input")).toBeFocused();
    await editor().click();
    await become(tree, before);
    // A name that was refused is given up.
    await press("n", { ctrl: true });
    await expect($(".naming input")).toBeFocused();
    await type("Chapter 1");
    await press(Key.Enter);
    await expect($("#naming-error")).toHaveText(expect.stringContaining("already"));
    await editor().click();
    await become(tree, before);
    await become(row, "Chapter 1 [Who is there?]");
  });

  it("does not take a shortcut for the end of the name", async () => {
    await press("n", { ctrl: true });
    await expect($(".naming input")).toBeFocused();
    await type("Cha");
    await press("s", { ctrl: true });
    await browser.pause(500);
    expect(fs.existsSync(path.join(book, "Cha.md"))).toBe(false);
    await expect($(".naming input")).toBeFocused();
    // Another document takes the focus, and Ctrl+N gives it back.
    await press(Key.Tab, { ctrl: true });
    await become(row, "[Chapter 1] Who is there?");
    await expect(editor()).toBeFocused();
    await press("n", { ctrl: true });
    await expect($(".naming input")).toBeFocused();
    await expect($(".naming input")).toHaveValue("Cha");
    // Closing its folder gives the name up.
    await press(Key.Escape);
    await press(Key.Tab, { ctrl: true });
    await become(row, "Chapter 1 [Who is there?]");
  });

  it("opens files with a click, in one temporary tab", async () => {
    await press("w", { ctrl: true });
    await become(row, "[Chapter 1]");
    await press("w", { ctrl: true });
    await become(row, "");
    await expect($("p*=Choose one in the project")).toBeDisplayed();
    await item("Who is there?").click();
    await become(row, "[~Who is there?]");
    await item("Chapter 1").click();
    await become(row, "[~Chapter 1]");
    await expectMarkdown("Once\n");
    await item("Who is there?").doubleClick();
    await become(row, "[Who is there?]");
    await item("Chapter 1").click();
    await become(row, "Who is there? [~Chapter 1]");
    // Typing in it keeps it.
    await editor().click();
    await press(Key.End, { ctrl: true });
    await type(" upon");
    await become(row, "Who is there? [Chapter 1]");
    await expectMarkdown("Once upon\n");
  });

  it("is walked through with the keys", async () => {
    await item("Book One").click();
    await become(tree, "Publications / Book One / Compendium / Research / Archive");
    await press(Key.ArrowRight);
    await become(tree, "Publications / Book One / Chapter 1 / Who is there? / Compendium / Research / Archive");
    await press(Key.ArrowDown, { times: 2 });
    await expect(item("Who is there?")).toBeFocused();
    // Walking opens nothing.
    await become(row, "Who is there? [Chapter 1]");
    await press(Key.Enter);
    await become(row, "[Who is there?] Chapter 1");
  });

  it("keeps the caret of a file that is only looked at", async () => {
    const at = "[Who is there?] Chapter 1";
    await become(row, at);
    await item("Chapter 1").click();
    await press(Key.Enter);
    await expect(editor()).toBeFocused();
    await press(Key.Home, { ctrl: true });
    await press(Key.ArrowRight, { times: 6 });
    await $("[data-tab]*=Who is there?").click();
    await become(row, at);
    // The webview's selection is in the page when the other text takes its place.
    await editor().click();
    await item("Chapter 1").click();
    await become(row, "Who is there? [Chapter 1]");
    await browser.pause(200);
    await press(Key.Enter);
    await type("x");
    await expectMarkdown("Once uxpon\n");
    await press("z", { ctrl: true });
    await expectMarkdown("Once upon\n");
    await $("[data-tab]*=Who is there?").click();
    await become(row, at);
  });

  it("brings back a project from the start screen, with tabs, caret and folders", async () => {
    await item("Research").click();
    await press(Key.Tab, { ctrl: true });
    await become(row, "Who is there? [Chapter 1]");
    await press(Key.Home, { ctrl: true });
    await press(Key.ArrowRight, { times: 4 });
    await $('button[aria-label="Project menu"]').click();
    await $('//*[@role="menuitem"][span="Close project"]').click();
    await start().waitForDisplayed();
    expect(await row()).toBe("");
    await $("button.recent").click();
    await become(row, "Who is there? [Chapter 1]");
    await expect(item("Research")).toHaveAttribute("aria-expanded", "true");
    await type(",");
    await expectMarkdown("Once, upon\n");
  });

  it("comes back after Lexi was ended", async () => {
    // What is open is kept a moment after a change, and the text saved after 3 seconds.
    await browser.pause(4_000);
    await browser.reloadSession();
    await start().waitForDisplayed({ timeout: 30_000 });
    const recent = () => browser.execute(() => document.querySelector("button.recent .name")?.textContent);
    await become(recent, "My Saga");
    await $("button.recent").click();
    await become(row, "Who is there? [Chapter 1]");
    await expectMarkdown("Once, upon\n");
    // The other tab reads its file only now.
    await $("[data-tab]*=Who is there?").click();
    await expectMarkdown(/Me!\n$/);
  });

  it("marks a project that is gone, and takes it off the list", async () => {
    await browser.pause(1_500);
    await $('button[aria-label="Project menu"]').click();
    await $('//*[@role="menuitem"][span="Close project"]').click();
    await start().waitForDisplayed();
    fs.renameSync(root, path.join(base, "Moved"));
    await $("button.recent").click();
    await expect($(".notice")).toHaveText(expect.stringContaining("does not exist"));
    await $('button[aria-label="Remove My Saga from the list"]').click();
    await expect($("button.recent")).not.toBeExisting();
  });

  it("still opens a single text", async () => {
    await button("New file").click();
    await become(row, "[Untitled]");
    await type("alone");
    await expectMarkdown("alone\n");
  });
});
