// Moving in the Explorer (M3_PLAN section 3.5): dragging with a real mouse, the keys,
// "Move to…", sorting, and undoing the last operation.
//
// The tests that drag come first: after a right click, WebKitWebDriver holds the right
// button down for good, and a press of the left one is no longer a press of its own.

import fs from "node:fs";
import path from "node:path";
import { browser, expect, $ } from "@wdio/globals";
import { become, book, choice, choose, clickWith, focused, item, rest, row, tree } from "../explorer.js";
import { editor, expectMarkdown, Key, press, type } from "../helpers.js";

/** WebKitWebDriver's getText gives nothing for text that can be cut off with "…". */
const textOf = (selector) => browser.execute((s) => document.querySelector(s)?.textContent ?? null, selector);
const last = () => textOf(".status-bar .what");
const title = () => textOf("#move-title");
const undo = () => $(".status-bar .last").$("button=Undo").click();
const order = () =>
  Array.from(fs.readFileSync(path.join(book, "folder.yaml"), "utf8").matchAll(/^ +- (.*)$/gm), (m) => m[1]).join(" ");

/** The point of an item so far down in its row, and at its name or further left. */
async function pointOf(name, part, left = 75) {
  const [at, size] = [await item(name).getLocation(), await item(name).getSize()];
  return { x: Math.round(at.x + left), y: Math.round(at.y + size.height * part) };
}

/**
 * One mouse for all steps of a drag. Without a name each step has a new one, whose button
 * is not pressed: on Windows its moves would end the drag.
 */
const mouse = () => browser.action("pointer", { id: "mouse", parameters: { pointerType: "mouse" } });

/** Presses the mouse on an item and moves it over another one, without letting go. */
async function dragOver(from, to, part, left) {
  const [a, b] = [await pointOf(from, 0.5), await pointOf(to, part, left)];
  await mouse()
    .move(a)
    .down()
    .move({ x: a.x + 3, y: a.y + 6, duration: 30 })
    .move({ ...b, duration: 100 })
    .perform(true);
}

const letGo = () => mouse().up().perform();

/** Selects these items and no others, with Ctrl+click, which opens no file. */
async function selectOnly(...names) {
  const selected = Array.from((await tree()).matchAll(/\[(.*?)\]/g), (m) => m[1]);
  for (const name of selected.filter((n) => !names.includes(n))) await clickWith(Key.Ctrl, name);
  for (const name of names.filter((n) => !selected.includes(n))) await clickWith(Key.Ctrl, name);
}

/** Where the items would land. */
const target = () =>
  browser.execute(() => {
    const at = document.querySelector(".row.into, .row.above, .row.below");
    if (!at) return null;
    const how = ["into", "above", "below"].find((c) => at.classList.contains(c));
    return `${how} ${at.querySelector(".name").textContent}`;
  });

describe("Moving in the Explorer", () => {
  it("drags an open file to another place, and opens nothing on the way", async () => {
    await item("start").waitForDisplayed({ timeout: 30_000 });
    await item("calm").click();
    await become(row, "[calm]");
    await expectMarkdown("This is calm.\n");
    await dragOver("end", "start", 0.2);
    await become(target, "above start");
    await letGo();
    await become(tree, `Publications Book [end] start storm calm ${rest}`);
    await become(target, null);
    expect(order()).toBe("end.md start.md storm.md calm.md");
    expect(await row()).toBe("[calm]");
    await become(last, "Moved end in Book");
    await undo();
    await become(tree, `Publications Book start storm calm [end] ${rest}`);
    expect(order()).toBe("start.md storm.md calm.md end.md");
    await become(last, null);
  });

  it("drags several items together, also into a folder that opens on the way", async () => {
    await selectOnly("calm");
    await $('[aria-label="Project menu"]').click();
    await choice("New folder…").click();
    await type("part");
    await press(Key.Enter);
    await become(tree, `Publications Book start storm calm [part] end ${rest}`);
    await press("n", { ctrl: true });
    await type("inside");
    await press(Key.Enter);
    await become(tree, `Publications Book start storm calm part [inside] end ${rest}`);
    await item("part").click();
    await become(tree, `Publications Book start storm calm [part] end ${rest}`);
    await selectOnly("start", "calm");
    await dragOver("calm", "part", 0.5);
    await become(target, "into part");
    // It opens after a moment, without another move of the mouse.
    await become(tree, `Publications Book [start] storm [calm] part inside end ${rest}`);
    const at = await pointOf("inside", 0.8);
    await mouse().move({ ...at, duration: 50 }).perform(true);
    await become(target, "below inside");
    await letGo();
    await become(tree, `Publications Book storm part inside [start] [calm] end ${rest}`);
    await become(last, "Moved 2 files to part");
    expect(fs.existsSync(path.join(book, "part", "start.md"))).toBe(true);
    // The open file is still open, and is saved where it is now.
    await $("[data-tab]*=calm").click();
    await press(Key.End, { ctrl: true });
    await type("er");
    await undo();
    await become(tree, `Publications Book [start] storm [calm] part inside end ${rest}`);
    expect(fs.readFileSync(path.join(book, "calm.md"), "utf8")).toBe("This is calm.er\n");
    await expectMarkdown("This is calm.er\n");
    // The keys are for the text still.
    await expect(editor()).toBeFocused();
  });

  it("lets go of them behind the folder, or not at all with Escape", async () => {
    await item("end").click();
    await dragOver("start", "inside", 0.8, 5);
    await become(target, "below inside");
    await letGo();
    await become(tree, `Publications Book storm calm part inside [start] end ${rest}`);
    const before = [await tree(), await row(), order()];
    await dragOver("part", "storm", 0.2);
    await become(target, "above storm");
    await press(Key.Escape);
    await become(target, null);
    await letGo();
    // Not into itself.
    await dragOver("part", "inside", 0.5);
    await become(target, null);
    await letGo();
    // The folder is still open: letting go was no click.
    await become(tree, `Publications Book storm calm [part] inside start end ${rest}`);
    expect([await row(), order()]).toEqual(before.slice(1));
    // The project's own folders stay.
    await dragOver("Research", "storm", 0.2);
    await become(target, null);
    await letGo();
  });

  it("moves with the keys, and sorts by name", async () => {
    // A click opens the file, and the keys are still about it.
    await item("calm").click();
    await become(async () => (await row()).includes("[calm]"), true);
    await become(focused, "calm");
    await press(Key.ArrowUp, { alt: true });
    await become(tree, `Publications Book [calm] storm part inside start end ${rest}`);
    await become(focused, "calm");
    await press(Key.ArrowUp, { alt: true });
    await press(Key.ArrowDown, { alt: true });
    await become(tree, `Publications Book storm [calm] part inside start end ${rest}`);
    await press(Key.ArrowDown, { alt: true });
    await become(tree, `Publications Book storm part inside [calm] start end ${rest}`);
    expect(order()).toBe("storm.md part calm.md start.md end.md");
    await choose("Book", "Sort by name");
    await become(tree, `Publications [Book] part inside calm end start storm ${rest}`);
    await become(last, "Sorted Book by name");
    await undo();
    await become(tree, `Publications [Book] storm part inside calm start end ${rest}`);
  });

  it("moves to a folder chosen in a window", async () => {
    await selectOnly("storm", "end");
    await item("storm").click({ button: "right" });
    await expect(choice("Restore from Archive")).not.toBeExisting();
    await choice("Move to…").click();
    await become(title, "Move 2 files to…");
    await expect($("button=Move")).toBeDisabled();
    await type("sett");
    await expect($('[role="option"][aria-selected="true"]')).toHaveText(expect.stringContaining("Settings"));
    await press(Key.Escape);
    await expect($("dialog[open]")).not.toBeExisting();
    await choose("storm", "Move to…");
    // The arrow keys go past the folder where they are.
    await press(Key.ArrowDown, { times: 2 });
    await expect($('[role="option"][aria-selected="true"]')).toHaveText("part");
    await press(Key.Enter);
    await become(tree, `Publications Book part inside [storm] [end] calm start ${rest}`);
    await become(focused, "storm");
    await become(last, "Moved 2 files to part");
    // With the keys, the focus goes back to the tree.
    await browser.execute(() => document.querySelector(".status-bar .last button").focus());
    await press(Key.Enter);
    await become(tree, `Publications Book [storm] part inside calm start [end] ${rest}`);
    await become(focused, "storm");
    await expect($(".notice")).not.toBeExisting();
  });

  it("takes the notice away when it is dismissed, and the change stays", async () => {
    const notice = $(".status-bar .last button");
    const dismiss = () => $(".status-bar .last").$("button=Dismiss");
    await choose("start", "Rename…");
    await type("begin");
    await press(Key.Enter);
    await become(last, "Renamed start to begin");
    await dismiss().click();
    await become(() => browser.execute(() => document.querySelector(".status-bar .last").textContent.trim()), "");
    await become(focused, "begin");
    expect(fs.existsSync(path.join(book, "begin.md"))).toBe(true);
    // With the keys, the focus goes back to the tree.
    await choose("begin", "Rename…");
    await type("start");
    await press(Key.Enter);
    await become(last, "Renamed begin to start");
    await browser.execute(() => document.querySelector(".status-bar .last button:last-child").focus());
    await press(Key.Enter);
    await expect(notice).not.toBeExisting();
    await become(focused, "start");
  });

  it("undoes a rename and archiving", async () => {
    await choose("start", "Rename…");
    await type("begin");
    await press(Key.Enter);
    await become(last, "Renamed start to begin");
    await undo();
    await become(tree, `Publications Book storm part inside calm [start] end ${rest}`);
    expect(fs.readFileSync(path.join(book, "start.md"), "utf8")).toBe("This is start.\n");
    await choose("part", "Move to Archive");
    await become(tree, `Publications Book storm [calm] start end ${rest}`);
    await become(last, "Moved part to the Archive");
    await undo();
    // The folder is closed now, as the tree does not show what is in the Archive.
    await browser.waitUntil(async () => (await tree()).includes("storm [part]"));
    expect(fs.existsSync(path.join(book, "part", "inside.md"))).toBe(true);
    expect(order()).toBe("storm.md part calm.md start.md end.md");
  });
});
