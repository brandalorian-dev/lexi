// Tabs that show something else than a text (M4_PLAN section 3.9): the details of a file.
// Lexi starts with a project (wdio.conf.js).

import fs from "node:fs";
import path from "node:path";
import { browser, expect, $ } from "@wdio/globals";
import { become, item, root, row } from "../explorer.js";
import { editor, focused, Key, press, showPart, type } from "../helpers.js";

const major = path.join(root, "Compendium", "Characters", "Major");
const mara = path.join(major, "Mara Voss.md");
const TEXT = "Keeps the light.\n";
const written = async (at, text) => {
  let last;
  await browser
    .waitUntil(() => (last = fs.readFileSync(at, "utf8")) === text, { timeout: 10_000 })
    .catch(() => {
      throw new Error(`expected ${JSON.stringify(text)}, but it was ${JSON.stringify(last)}`);
    });
};
const value = (id) => browser.execute((id) => document.getElementById(id)?.value ?? null, id);
const page = (half) => browser.execute((h) => document.querySelector(`[data-half="${h}"] .editor`).textContent, half);
/** Which half has a view, and which is used. */
const views = () =>
  browser.execute(() =>
    Array.from(document.querySelectorAll("[data-view]"), (v) => {
      const half = v.closest("[data-half]");
      return half.dataset.half + (half.classList.contains("current") ? ">" : "");
    }).join(" "),
  );
const tool = (label) => $(`[role="toolbar"] [aria-label="${label}"]`);
const VIEW = "Details of Mara Voss";
const DETAILS = "Mara Voss · Details";

async function clickAcross() {
  await browser.action("key").down(Key.Ctrl).perform(true);
  await $(".in-tab").click();
  await browser.action("key").up(Key.Ctrl).perform();
}

describe("The details in a tab", () => {
  before(async () => {
    await item("start").waitForDisplayed({ timeout: 30_000 });
    fs.mkdirSync(major, { recursive: true });
    fs.writeFileSync(mara, TEXT);
    await showPart("details");
    await item("start").doubleClick();
    await become(row, "[start]");
    for (const folder of ["Compendium", "Characters", "Major"]) {
      await item(folder).waitForDisplayed();
      if ((await item(folder).getAttribute("aria-expanded")) === "true") continue;
      await item(folder).click();
      if ((await item(folder).getAttribute("aria-expanded")) !== "true") await press(Key.ArrowRight);
    }
    await item("Mara Voss").waitForDisplayed();
    await item("Mara Voss").doubleClick();
    await become(row, "start [Mara Voss]");
  });

  it("open from the pane and take the focus, but no key", async () => {
    await $(".in-tab").click();
    await become(row, `start Mara Voss [${DETAILS}]`);
    await become(focused, VIEW);
    await expect($(".information .muted")).toHaveText("The details of this file show in its tab.");
    await expect(editor()).not.toBeDisplayed();
    await type("x");
    await $("#view-0-abstract").click();
    await type("A keeper.");
    await press("s", { ctrl: true });
    await written(mara, `---\nabstract: A keeper.\n---\n\n${TEXT}`);
    // The field keeps the focus after saving.
    await type(" Of light.");
    await press("s", { ctrl: true });
    await written(mara, `---\nabstract: A keeper. Of light.\n---\n\n${TEXT}`);
  });

  it("have the form of an entry, and undo", async () => {
    await $("#view-0-add-name").waitForDisplayed();
    await $("#view-0-tags").click();
    await type("sea,");
    await browser.waitUntil(() => fs.readFileSync(mara, "utf8").includes("- sea"), { timeout: 10_000 });
    // From the view itself: a field has its own undo.
    await $(".view-head h2").click();
    await become(focused, VIEW);
    await press("z", { ctrl: true });
    await written(mara, `---\nabstract: A keeper. Of light.\n---\n\n${TEXT}`);
    await become(row, `start Mara Voss [${DETAILS}]`);
  });

  it("undo from the toolbar, whose buttons follow each change", async () => {
    const usable = async () => [await tool("Undo").isEnabled(), await tool("Redo").isEnabled()].join();
    const tags = () => browser.execute(() => document.querySelectorAll("[data-view] .words li").length);
    await become(usable, "true,true");
    await $("#view-0-tags").click();
    await type("sea,");
    await become(tags, 1);
    await become(usable, "true,false");
    await tool("Undo").click();
    await become(tags, 0);
    // Soon, and not only once the file is saved.
    await browser.waitUntil(async () => (await usable()) === "true,true", { timeout: 1_500 });
    await tool("Redo").click();
    await become(tags, 1);
    await $(".view-head h2").click();
    await press(Key.F10);
    await become(focused, "Undo");
    await press(Key.Escape);
    await become(focused, VIEW);
    await press(Key.F10);
    await press(Key.Enter);
    await become(tags, 0);
    await become(focused, VIEW);
    await written(mara, `---\nabstract: A keeper. Of light.\n---\n\n${TEXT}`);
    await become(row, `start Mara Voss [${DETAILS}]`);
  });

  it("go back to the text and come again with the key", async () => {
    await press(Key.F9, { shift: true });
    await become(row, `start [Mara Voss] ${DETAILS}`);
    await become(focused, "Profile of Mara Voss");
    await $("[data-view] .bar").$("button=Edit the notes").click();
    await expect(editor()).toHaveText("Keeps the light.");
    await become(() => value("details-abstract"), "A keeper. Of light.");
    // The key is for the page: what is typed goes into the text.
    await press(Key.End);
    await type(" Always");
    await press(Key.F9, { shift: true });
    await become(row, `start Mara Voss [${DETAILS}]`);
    // What is undone in the text shows there.
    await press("z", { ctrl: true });
    await become(row, `start [Mara Voss] ${DETAILS}`);
    await expect(editor()).toHaveText("Keeps the light.");
    await become(focused, "Document");
    // The details lead back to the notes, as the button says.
    await press(Key.F9, { shift: true });
    await $(".view-head button").waitForExist();
    await expect($(".view-head button")).toHaveText("Show the notes");
    await $(".view-head button").click();
    await expect(editor()).toHaveText("Keeps the light.");
  });

  it("stand next to the text in the other half", async () => {
    await clickAcross();
    await become(views, "1>");
    await become(() => page(0), "Keeps the light.");
    await $("#view-1-abstract").click();
    await type("!");
    // The pane is about the half that is used: the text.
    await $('[data-half="0"] .editor').click();
    await become(() => value("details-abstract"), await value("view-1-abstract"));
    await press(Key.End);
    await type(" [[start]] ");
    await become(
      () => browser.execute(() => document.querySelector("[data-view] .linked").textContent.includes("start")),
      true,
    );
    // A change in the pane shows in the view.
    await $("#details-tags").click();
    await type("lamp,");
    await become(() => browser.execute(() => document.querySelector("[data-view] .words li")?.firstChild.textContent.trim() ?? ""), "lamp");
    await press(Key.F6);
    await press(Key.F6);
    await press(Key.F6);
    await become(focused, VIEW);
    // Neither saving nor undo in the toolbar goes to the text next to it.
    await press("s", { ctrl: true });
    await browser.pause(300);
    await become(focused, VIEW);
    await become(views, "1>");
    await press(Key.F10);
    await become(focused, "Undo");
    await press(Key.Enter);
    await become(() => browser.execute(() => document.querySelectorAll("[data-view] .words li").length), 0);
    await become(focused, VIEW);
    await become(views, "1>");
  });

  it("keep the file open without its text, also when the project is opened again", async () => {
    await press("w", { ctrl: true });
    await become(views, "");
    await press(Key.F9, { shift: true });
    await become(views, "0>");
    await $('button[aria-label="Close Mara Voss"]').click();
    await become(row, `start [${DETAILS}]`);
    await $("#view-0-abstract").click();
    await press(Key.End, { ctrl: true });
    await type(" More.");
    await browser.waitUntil(() => fs.readFileSync(mara, "utf8").includes("More."), { timeout: 10_000 });
    // What is open is kept a moment after a change.
    await browser.pause(1_500);
    await browser.reloadSession();
    await item("start").waitForDisplayed({ timeout: 30_000 });
    await become(row, `start [${DETAILS}]`);
    await become(() => value("view-0-abstract").then((text) => text?.endsWith("More.")), true);
    await item("start").doubleClick();
    await become(row, `[start] ${DETAILS}`);
    await $(`[data-tab]*=${DETAILS}`).click();
    await become(row, `start [${DETAILS}]`);
    // Its text comes back as it is.
    await $(".view-head button").click();
    await $("[data-view] .bar").$("button=Edit the notes").click();
    await browser.waitUntil(async () => (await page(0)).startsWith("Keeps the light."));
    await become(row, `start ${DETAILS} [Mara Voss]`);
  });
});
