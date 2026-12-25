// Work in the Explorer (M3_PLAN section 3.5): selecting several items; making, renaming,
// archiving, restoring and deleting them, also while they are open. Lexi starts with a
// project (wdio.conf.js).
//
// The names have no capitals: after a right click, WebKitWebDriver types capitals as small
// letters.

import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { browser, expect, $ } from "@wdio/globals";
import { editor, expectMarkdown, Key, press, type } from "../helpers.js";

const root = process.env.LEXI_OPEN ?? "";
const book = path.join(root, "Publications", "Book");
const item = (name) => $(`//*[@role="treeitem"][span[@class and normalize-space()="${name}"]]`);
const field = () => $(".naming input");
const choice = (label) => $(`//*[@role="menu"]//button[span[normalize-space()="${label}"]]`);

/** The items under Publications, with those selected in brackets. */
const tree = () =>
  browser.execute(() =>
    Array.from(document.querySelectorAll("[role=treeitem], .naming"), (t) => {
      if (t.matches(".naming")) return "…";
      const name = t.querySelector(".name").textContent;
      return t.getAttribute("aria-selected") === "true" ? `[${name}]` : name;
    }).join(" "),
  );
const row = () =>
  browser.execute(() =>
    Array.from(document.querySelectorAll("[role=tab]"), (t) => {
      const name = t.lastChild?.textContent?.trim() ?? "";
      return t.getAttribute("aria-selected") === "true" ? `[${name}]` : name;
    }).join(" "),
  );
const focused = () => browser.execute(() => document.activeElement?.querySelector(".name")?.textContent ?? null);

async function become(read, expected) {
  let last;
  await browser
    .waitUntil(async () => (last = await read()) === expected)
    .catch(() => {
      throw new Error(`expected ${expected}, but it was ${last}`);
    });
}

const rest = "Compendium Research Archive";

async function clickWith(key, name) {
  await browser.action("key").down(key).perform(true);
  await item(name).click();
  await browser.action("key").up(key).perform();
}

/** Opens the right-click menu of an item and chooses from it. */
async function choose(name, label) {
  await item(name).click({ button: "right" });
  await choice(label).click();
}

describe("The Explorer", () => {
  it("renames an open file, with its text, its undo history and its place", async () => {
    await item("start").waitForDisplayed({ timeout: 30_000 });
    await become(tree, `Publications Book start storm calm end ${rest}`);
    await item("storm").click();
    await become(row, "[storm]");
    await expectMarkdown("This is storm.\n");
    await press(Key.End, { ctrl: true });
    await type("go");
    await item("Book").click();
    await item("Book").click();
    await press(Key.ArrowDown, { times: 2 });
    await become(focused, "storm");
    await press(Key.F2);
    await expect(field()).toBeFocused();
    await expect(field()).toHaveValue("storm");
    // The old name is selected, so typing replaces it.
    await type("calm");
    await press(Key.Enter);
    await expect($("#naming-error")).toHaveText(expect.stringContaining("already"));
    await press("a", { ctrl: true });
    await type("who is there?");
    await press(Key.Enter);
    await become(tree, `Publications Book start [who is there?] calm end ${rest}`);
    await become(focused, "who is there?");
    await become(row, "[who is there?]");
    expect(fs.existsSync(path.join(book, "storm.md"))).toBe(false);
    const file = path.join(book, "who is there.md");
    // It had been written before.
    expect(fs.readFileSync(file, "utf8")).toBe('---\ntitle: "who is there?"\n---\n\nThis is storm.go\n');
    await editor().click();
    await press("z", { ctrl: true });
    await press("s", { ctrl: true });
    const text = '---\ntitle: "who is there?"\n---\n\nThis is storm.\n';
    await browser.waitUntil(() => fs.readFileSync(file, "utf8") === text);
    await expect($(".notice")).not.toBeExisting();
  });

  it("renames from the right-click menu, and a click elsewhere finishes the name", async () => {
    await choose("who is there?", "Rename…");
    await expect(field()).toBeFocused();
    await type("storm");
    await editor().click();
    await become(tree, `Publications Book start [storm] calm end ${rest}`);
    // The keys are for the page, where the click was.
    await expect(editor()).toBeFocused();
    await expectMarkdown("This is storm.\n");
    expect(fs.readFileSync(path.join(book, "storm.md"), "utf8")).toBe("This is storm.\n");
    await item("calm").click();
    await choose("calm", "Rename…");
    await type("never");
    await press(Key.Escape);
    await become(tree, `Publications Book start storm [calm] end ${rest}`);
    await become(focused, "calm");
  });

  it("makes a folder, and a file in it", async () => {
    await choose("calm", "New folder…");
    await become(tree, `Publications Book start storm [calm] … end ${rest}`);
    await type("part");
    await press(Key.Enter);
    await become(tree, `Publications Book start storm calm [part] end ${rest}`);
    await become(focused, "part");
    await press("n", { ctrl: true });
    await type("inside");
    await press(Key.Enter);
    await become(tree, `Publications Book start storm calm part [inside] end ${rest}`);
    await expect(editor()).toBeFocused();
    expect(fs.existsSync(path.join(book, "part", "inside.md"))).toBe(true);
  });

  it("selects several with the mouse and the keys, and opens none of them", async () => {
    const tabs = await row();
    await clickWith(Key.Ctrl, "start");
    await become(tree, `Publications Book [start] storm calm part [inside] end ${rest}`);
    await clickWith(Key.Ctrl, "inside");
    await clickWith(Key.Ctrl, "start");
    await become(tree, `Publications Book start storm calm part inside end ${rest}`);
    await clickWith(Key.Ctrl, "start");
    await clickWith(Key.Shift, "calm");
    await become(tree, `Publications Book [start] [storm] [calm] part inside end ${rest}`);
    await press(Key.ArrowUp, { shift: true });
    await become(tree, `Publications Book [start] [storm] calm part inside end ${rest}`);
    await press(Key.ArrowDown, { ctrl: true, times: 4 });
    await become(focused, "end");
    await press(" ", { ctrl: true });
    await become(tree, `Publications Book [start] [storm] calm part inside [end] ${rest}`);
    expect(await row()).toBe(tabs);
  });

  it("opens the menu about the item under the mouse", async () => {
    await item("Book").click();
    await item("Book").click();
    // Of several selected items, the new one goes behind the one that was clicked.
    await clickWith(Key.Ctrl, "start");
    await clickWith(Key.Ctrl, "Book");
    await clickWith(Key.Ctrl, "end");
    await choose("start", "New file…");
    await become(tree, `Publications Book [start] … storm calm part inside [end] ${rest}`);
    // The name is finished by a right click on another item, and the menu is about that one.
    await type("extra");
    await item("calm").click({ button: "right" });
    await become(tree, `Publications Book start extra storm [calm] part inside end ${rest}`);
    await choice("Rename…").click();
    await expect(field()).toHaveValue("calm");
    await press(Key.Escape);
    // After a click in the tree has finished a name, the keys are for the tree.
    const text = fs.readFileSync(path.join(book, "storm.md"), "utf8");
    await item("storm").click();
    await expectMarkdown(text);
    await choose("storm", "Rename…");
    await type("wind");
    await clickWith(Key.Ctrl, "extra");
    await become(tree, `Publications Book start [extra] [wind] calm part inside end ${rest}`);
    await become(focused, "extra");
    await clickWith(Key.Ctrl, "wind");
    await press(Key.Delete);
    await expect($("dialog #ask-title")).toHaveText("Delete extra?");
    await press(Key.Enter);
    // Until then the rows are where they were, and the next click would miss its own.
    await become(tree, `Publications Book start [wind] calm part inside end ${rest}`);
    await become(row, "[wind] calm inside");
    await expectMarkdown(text);
    await choose("wind", "Rename…");
    await type("storm");
    await press(Key.Enter);
    await become(tree, `Publications Book start [storm] calm part inside end ${rest}`);
    // As the next test needs it.
    await $("[data-tab]*=inside").click();
    await become(tree, `Publications Book start storm calm part [inside] end ${rest}`);
    for (const name of ["inside", "start", "storm", "end"]) await clickWith(Key.Ctrl, name);
    await become(tree, `Publications Book [start] [storm] calm part inside [end] ${rest}`);
    emptyBin();
  });

  it("archives them together and puts them back", async () => {
    await choose("storm", "Move to Archive");
    await become(tree, `Publications Book [calm] part inside ${rest}`);
    await become(focused, "calm");
    expect(fs.readdirSync(path.join(root, "Archive")).filter((n) => n.endsWith(".md")).sort()).toEqual(["end.md", "start.md", "storm.md"]);
    // The open file stays open where it is now.
    await $("[data-tab]*=storm").click();
    await become(tree, `Publications Book calm part inside ${rest} end start [storm]`);
    await press(Key.End, { ctrl: true });
    await type("back");
    await clickWith(Key.Shift, "end");
    await choose("start", "Restore from Archive");
    await become(tree, `Publications Book [start] [storm] calm part inside [end] ${rest}`);
    expect(fs.readFileSync(path.join(book, "storm.md"), "utf8")).toBe("This is storm.back\n");
    await expectMarkdown("This is storm.back\n");
  });

  it("deletes after a question, and goes on with the next one", async () => {
    await item("calm").click();
    await expectMarkdown("This is calm.\n");
    await item("Book").click();
    await item("Book").click();
    await press(Key.ArrowDown, { times: 3 });
    await become(focused, "calm");
    await press(Key.Delete);
    await expect($("dialog #ask-title")).toHaveText("Delete calm?");
    await press(Key.Escape);
    await expect($("dialog[open]")).not.toBeExisting();
    await become(focused, "calm");
    expect(fs.existsSync(path.join(book, "calm.md"))).toBe(true);
    await press(Key.Delete);
    await expect($("dialog[open]")).toBeExisting();
    await expect($("button=Delete")).toBeFocused();
    await press(Key.Enter);
    await become(tree, `Publications Book start storm [part] inside end ${rest}`);
    await become(focused, "part");
    expect(await row()).not.toContain("calm");
    await press(Key.Delete);
    await expect($("dialog #ask-text")).toHaveText(expect.stringContaining("1 file"));
    await press(Key.Enter);
    await become(tree, `Publications Book start storm [end] ${rest}`);
    expect(await row()).not.toContain("inside");
    expect(fs.existsSync(path.join(book, "part"))).toBe(false);
    await expect($(".notice")).not.toBeExisting();
    emptyBin();
  });

  it("leaves the project's own folders alone", async () => {
    await item("Research").click({ button: "right" });
    await expect(choice("Rename…")).toBeDisabled();
    await expect(choice("Move to Archive")).toBeDisabled();
    await expect(choice("Delete…")).toBeDisabled();
    await press(Key.Escape);
    // The menu key, which no driver presses: the menu opens at the item.
    await browser.execute(() =>
      document.activeElement?.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true })),
    );
    await expect(choice("New file…")).toBeDisplayed();
    const [menu, box] = [await $('[role="menu"]').getLocation("y"), await item("Research").getLocation("y")];
    expect(menu).toBeGreaterThan(box);
    await press(Key.Escape);
    await press(Key.Delete);
    await press(Key.F2);
    await expect($("dialog[open]")).not.toBeExisting();
    await expect(field()).not.toBeExisting();
  });
});

/** Takes what the tests deleted out of the recycle bin again, where that is simple. */
function emptyBin() {
  if (process.platform !== "linux") return;
  const data = process.env.XDG_DATA_HOME || path.join(os.homedir(), ".local", "share");
  const info = path.join(data, "Trash", "info");
  if (!fs.existsSync(info)) return;
  for (const name of fs.readdirSync(info)) {
    const from = fs.readFileSync(path.join(info, name), "utf8");
    if (!from.includes(encodeURI(root))) continue;
    fs.rmSync(path.join(info, name));
    fs.rmSync(path.join(data, "Trash", "files", name.replace(/\.trashinfo$/, "")), { recursive: true, force: true });
  }
}
