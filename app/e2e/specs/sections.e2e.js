// Everything below a folder as cards, in sections (M4_PLAN section 3.10): the switch, dragging
// from one section to another with a real mouse, the keys, and closing sections. Lexi starts
// with a project (wdio.conf.js).

import fs from "node:fs";
import path from "node:path";
import { browser, expect, $ } from "@wdio/globals";
import { abstractOf, card, crumbs, dragOver, letGo, onCard, openCard, target } from "../cards.js";
import { become, book, field, item, row } from "../explorer.js";
import { Key, press, type } from "../helpers.js";

/** The cards as they stand: what is in a section is in round brackets, what is selected in square ones. */
const outline = () =>
  browser.execute(() => {
    const nameOf = (c) => {
      const name = c.querySelector(".name")?.textContent ?? "…";
      return c.getAttribute("aria-selected") === "true" ? `[${name}]` : name;
    };
    const inGrid = (grid) =>
      Array.from(grid.children)
        .filter((c) => c.dataset.end === undefined)
        .map((c) => {
          if (!c.matches(".section")) return nameOf(c);
          const inside = c.querySelector(":scope > .grid");
          return `${nameOf(c.firstElementChild)}${inside ? `(${inGrid(inside)})` : ""}`;
        })
        .join(" ");
    const grid = document.querySelector("[data-view] .grid");
    return grid && inGrid(grid);
  });
const plain = async () => (await outline())?.replace(/[[\]]/g, "");
const show = (what) => $(".switch").$(`button=${what}`).click();
const toggle = (name) => card(name).$("button.toggle").click();
const tag = (name) => $(`//*[contains(@class,'filter')]/button[starts-with(normalize-space(),'${name}')]`);
const undo = () => $(".status-bar .last").$("button=Undo").click();
/** As on disk, without the two files of the project that `before` removes. */
const order = (folder) =>
  Array.from(fs.readFileSync(path.join(folder, "folder.yaml"), "utf8").matchAll(/^ +- (.*)$/gm), (m) => m[1])
    .filter((name) => !["storm.md", "calm.md"].includes(name))
    .join(" ");

describe("Everything in a folder as cards", () => {
  const [one, two] = [path.join(book, "One"), path.join(book, "Two")];

  before(async () => {
    await item("start").waitForDisplayed({ timeout: 30_000 });
    fs.mkdirSync(path.join(one, "Deep"), { recursive: true });
    fs.mkdirSync(two);
    fs.writeFileSync(path.join(one, "folder.yaml"), "order:\n  - a1.md\n  - a2.md\n  - Deep\n");
    for (const other of ["storm.md", "calm.md"]) fs.rmSync(path.join(book, other), { force: true });
    fs.writeFileSync(path.join(one, "a1.md"), "---\nabstract: The first.\ntags: [sea]\n---\n\nA1.\n");
    fs.writeFileSync(path.join(one, "a2.md"), "A2.\n");
    fs.writeFileSync(path.join(one, "Deep", "d.md"), "---\ntags: [night]\n---\n\nD.\n");
    fs.writeFileSync(path.join(two, "b1.md"), "---\ntags: [night]\n---\n\nB1.\n");
    await item("Two").waitForDisplayed({ timeout: 10_000 });
    await item("storm").waitForExist({ reverse: true });
    // Room for the mouse, as in cards.e2e.js.
    await item("start").click();
    await press("d", { ctrl: true, shift: true });
    await $("[data-debug] button").waitForDisplayed({ reverse: true });
    await press(Key.F9);
    await $("#information-details").waitForDisplayed({ reverse: true });
  });

  it("shows with the switch above the cards", async () => {
    await item("Book").click();
    await press(Key.F8, { shift: true });
    await become(plain, "start end One Two");
    await show("Everything in it");
    await become(plain, "start end One(a1 a2 Deep(d)) Two(b1)");
    await become(() => abstractOf("a1"), "The first.");
    await expect(tag("night")).toHaveText("night 2");
  });

  it("lets a card be dragged from one section to a place in another", async () => {
    await toggle("One");
    await become(plain, "start end One Two(b1)");
    await dragOver("start", card("b1"), 0.9);
    await become(target, "after b1");
    await letGo();
    await become(outline, "end One Two(b1 [start])");
    await become(onCard, "start");
    expect(order(two)).toBe("b1.md start.md");
    await become(row, "start [Book · Cards]");
    await undo();
    await become(outline, "[start] end One Two(b1)");
    // Behind the last section.
    await dragOver("b1", $('[data-end="Publications/Book"]'), 0.5);
    await become(target, "end Book");
    await letGo();
    await become(outline, "start end One Two() [b1]");
    expect(order(book)).toBe("start.md end.md One Two b1.md");
    // Into the empty one, by its heading.
    await dragOver("b1", card("Two"), 0.5);
    await become(target, "into Two");
    await letGo();
    await become(outline, "start end One Two([b1])");
    // A folder goes with all that is in it.
    await dragOver("Two", card("end"), 0.1);
    await become(target, "before end");
    await letGo();
    await become(outline, "start [Two](b1) end One");
    expect(order(book)).toBe("start.md Two end.md One");
    await undo();
    await become(plain, "start end One Two(b1)");
    await toggle("One");
    await become(plain, "start end One(a1 a2 Deep(d)) Two(b1)");
    // The keys go on from the heading.
    await become(onCard, "One");
    await press(Key.ArrowDown);
    await become(outline, "start end One([a1] a2 Deep(d)) Two(b1)");
    await become(onCard, "a1");
  });

  it("takes a card dropped in the empty end of a row into that row", async () => {
    // The row must be in sight.
    await card("start").click();
    const at = async (element) => ({ ...(await element.getLocation()), ...(await element.getSize()) });
    const [from, last, below] = [await at(card("start")), await at(card("end")), await at(card("One"))];
    // Far to the right, and just above the lower edge: the next heading is nearer to it.
    const to = { x: Math.round(below.x + below.width - 20), y: Math.round(last.y + last.height - 8) };
    const mouse = browser.action("pointer", { id: "mouse", parameters: { pointerType: "mouse" } });
    const middle = { x: Math.round(from.x + from.width / 2), y: Math.round(from.y + from.height / 2) };
    await mouse.move(middle).down().move({ x: middle.x + 3, y: middle.y + 6, duration: 30 }).move({ ...to, duration: 100 }).perform(true);
    await become(target, "after end");
    await press(Key.Escape);
    await letGo();
    await become(target, null);
  });

  it("has keys that go from section to section", async () => {
    await card("start").click();
    await press(Key.End);
    await become(onCard, "b1");
    await press(Key.ArrowUp);
    await become(onCard, "Two");
    await press(" ");
    await become(outline, "start end One(a1 a2 Deep(d)) [Two]");
    await press(" ");
    await become(outline, "start end One(a1 a2 Deep(d)) [Two](b1)");
    await press(Key.ArrowLeft);
    await become(onCard, "d");
    await press(Key.ArrowLeft);
    await press(Key.ArrowLeft);
    await press(Key.ArrowLeft, { shift: true });
    await become(outline, "start end One([a1] [a2] Deep(d)) Two(b1)");
    // Places change within the section.
    await press(Key.ArrowLeft);
    await press(Key.Home);
    await card("a1").click();
    await press(Key.ArrowDown, { alt: true });
    await become(outline, "start end One(a2 [a1] Deep(d)) Two(b1)");
    await press(Key.ArrowUp, { alt: true });
    await become(outline, "start end One([a1] a2 Deep(d)) Two(b1)");
    await become(onCard, "a1");
    // To the text and back to the whole.
    await press(Key.Enter);
    await become(row, "start Book · Cards [a1]");
    await press(Key.F8, { shift: true });
    await become(row, "start [Book · Cards] a1");
    await become(crumbs, "Publications›Book");
    await become(onCard, "a1");
  });

  it("makes new cards in their section, and writes the abstract of a folder on its heading", async () => {
    await press("n", { ctrl: true });
    await expect(field()).toBeFocused();
    await become(plain, "start end One(a1 … a2 Deep(d)) Two(b1)");
    await type("new");
    await press(Key.Enter);
    await become(outline, "start end One(a1 [new] a2 Deep(d)) Two(b1)");
    expect(fs.existsSync(path.join(one, "new.md"))).toBe(true);
    await toggle("Two");
    await card("Two").click();
    await press("n", { ctrl: true });
    await expect(field()).toBeFocused();
    await become(plain, "start end One(a1 new a2 Deep(d)) Two(b1 …)");
    await press(Key.Escape);
    await card("Two").click();
    await press(Key.F2, { shift: true });
    await type("The way back");
    await press(Key.Enter, { ctrl: true });
    await become(() => abstractOf("Two"), "The way back");
    await become(onCard, "Two");
    await press(Key.F2);
    await expect(field()).toBeFocused();
    await type("Last");
    await press(Key.Enter);
    await become(outline, "start end One(a1 new a2 Deep(d)) [Last](b1)");
    expect(fs.readFileSync(path.join(book, "Last", "folder.yaml"), "utf8")).toContain("The way back");
  });

  it("leaves the headings around the cards with a tag", async () => {
    await card("start").click();
    await tag("night").click();
    await become(plain, "One(Deep(d)) Last(b1)");
    // A range takes the cards, not the headings around them with what does not show.
    await card("d").click();
    await press(Key.End, { shift: true });
    await become(outline, "One(Deep([d])) Last([b1])");
    await tag("sea").click();
    await become(plain, "");
    await tag("night").click();
    await become(plain, "One(a1)");
    await tag("sea").click();
    await become(plain, "start end One(a1 new a2 Deep(d)) Last(b1)");
  });

  it("goes into a section and back, and keeps the choice with the project", async () => {
    await openCard(card("One"));
    await become(crumbs, "Publications›Book›One");
    await become(plain, "a1 new a2 Deep(d)");
    await press(Key.Backspace);
    await become(crumbs, "Publications›Book");
    await become(onCard, "One");
    await toggle("One");
    await become(plain, "start end One Last(b1)");
    await $('button[aria-label="Project menu"]').click();
    await $('//*[@role="menuitem"][span="Close project"]').click();
    await $("button.recent").waitForDisplayed();
    await $("button.recent").click();
    await become(plain, "start end One Last(b1)");
    // Only the folder again: the card of the one around the selected card is selected.
    await card("b1").click();
    await show("This folder");
    await become(outline, "start end One [Last]");
  });
});
