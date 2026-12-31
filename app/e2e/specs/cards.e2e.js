// The cards of a folder (M4_PLAN section 3.10): opening them, dragging with a real mouse, the
// keys, and what is changed on them. Lexi starts with a project (wdio.conf.js).
//
// The tests that drag come before the right clicks (move.e2e.js says why).

import fs from "node:fs";
import path from "node:path";
import { browser, expect, $ } from "@wdio/globals";
import { become, book, choice, field, item, row, tree } from "../explorer.js";
import { Key, press, showPart, type } from "../helpers.js";

const card = (name) => $(`//*[@data-card][.//span[contains(@class,"name") and normalize-space()="${name}"]]`);
/** The cards in their order, those selected in brackets. */
const cards = () =>
  browser.execute(() =>
    Array.from(document.querySelectorAll("[data-view] .grid > *"), (c) => {
      const name = c.querySelector(".name")?.textContent ?? "…";
      return c.getAttribute("aria-selected") === "true" ? `[${name}]` : name;
    }).join(" "),
  );
const crumbs = () => browser.execute(() => document.querySelector("[data-view] h2")?.textContent ?? null);
const onCard = () => browser.execute(() => document.activeElement?.closest("[data-card]")?.querySelector(".name")?.textContent ?? null);
const abstractOf = (name) =>
  browser.execute((name) => {
    const all = Array.from(document.querySelectorAll("[data-card]"));
    return all.find((c) => c.querySelector(".name")?.textContent === name)?.querySelector(".abstract")?.textContent ?? null;
  }, name);
const last = () => browser.execute(() => document.querySelector(".status-bar .what")?.textContent ?? null);
const undo = () => $(".status-bar .last").$("button=Undo").click();
const order = () =>
  Array.from(fs.readFileSync(path.join(book, "folder.yaml"), "utf8").matchAll(/^ +- (.*)$/gm), (m) => m[1]).join(" ");
const written = (at, part) =>
  browser.waitUntil(() => fs.readFileSync(at, "utf8").includes(part), {
    timeout: 10_000,
    timeoutMsg: `${at} never had ${part}`,
  });

// One mouse for all steps of a drag, as in move.e2e.js.
const mouse = () => browser.action("pointer", { id: "mouse", parameters: { pointerType: "mouse" } });

async function pointOf(element, part) {
  const [at, size] = [await element.getLocation(), await element.getSize()];
  return { x: Math.round(at.x + size.width * part), y: Math.round(at.y + size.height / 2) };
}

/** Presses the mouse on a card and moves it so far along something else, without letting go. */
async function dragOver(from, to, part) {
  const [a, b] = [await pointOf(card(from), 0.5), await pointOf(to, part)];
  await mouse()
    .move(a)
    .down()
    .move({ x: a.x + 3, y: a.y + 6, duration: 30 })
    .move({ ...b, duration: 100 })
    .perform(true);
}
const letGo = () => mouse().up().perform();
const target = () =>
  browser.execute(() => {
    const at = document.querySelector("[data-view] :is(.into, .before, .after)");
    if (!at) return null;
    const how = ["into", "before", "after"].find((c) => at.classList.contains(c));
    return `${how} ${(at.querySelector(".name") ?? at).textContent}`;
  });

describe("The cards of a folder", () => {
  before(async () => {
    await item("start").waitForDisplayed({ timeout: 30_000 });
    fs.mkdirSync(path.join(book, "Part"));
    fs.writeFileSync(path.join(book, "Part", "deep.md"), "---\ntags: [night]\n---\n\nDeep.\n");
    fs.writeFileSync(path.join(book, "storm.md"), "---\nabstract: The ship is lost.\ntags:\n  - night\n  - sea\n---\n\nThis is storm.\n");
    fs.writeFileSync(path.join(book, "calm.md"), "---\ntags:\n  - sea\n---\n\nThis is calm.\n");
    await item("Part").waitForDisplayed({ timeout: 10_000 });
    await showPart("details");
  });

  it("open with the button in the row of the folder", async () => {
    await item("start").click();
    await become(row, "[start]");
    await item("Book").moveTo();
    await item("Book").$("button.cards").click();
    await become(row, "start [Book · Cards]");
    // The row has not been opened or closed.
    await expect(item("start")).toBeDisplayed();
    await become(cards, "[start] storm calm end Part");
    await become(crumbs, "Publications›Book");
    await become(() => abstractOf("storm"), "The ship is lost.");
    await become(onCard, "start");
    await become(() => browser.getTitle(), "Book · Cards – My Saga – Lexi");
  });

  it("are dragged to another place, as in the tree", async () => {
    await dragOver("start", card("calm"), 0.8);
    await become(target, "after calm");
    await letGo();
    await become(cards, "storm calm [start] end Part");
    await become(async () => (await tree()).includes("storm calm [start] end Part"), true);
    await become(onCard, "start");
    expect(order()).toBe("storm.md calm.md start.md end.md Part");
    await undo();
    await become(cards, "[start] storm calm end Part");
    await dragOver("end", card("start"), 0.1);
    await become(target, "before start");
    await press(Key.Escape);
    await letGo();
    await become(target, null);
    expect(await cards()).toMatch(/^\[?start\]? storm calm/);
  });

  it("are dropped on the card of a folder, and back on the path", async () => {
    await dragOver("end", card("Part"), 0.5);
    await become(target, "into Part");
    await letGo();
    await become(async () => (await cards()).replace(/[[\]]/g, ""), "start storm calm Part");
    expect(fs.existsSync(path.join(book, "Part", "end.md"))).toBe(true);
    await card("Part").doubleClick();
    await become(crumbs, "Publications›Book›Part");
    await become(async () => (await cards()).replace(/[[\]]/g, ""), "deep end");
    await dragOver("end", $('[data-crumb="Publications/Book"]'), 0.5);
    await become(target, "into Book");
    await letGo();
    await become(async () => (await cards()).replace(/[[\]]/g, ""), "deep");
    await $('[data-crumb="Publications/Book"]').click();
    await become(cards, "start storm calm [Part] end");
    await become(onCard, "Part");
  });

  it("have keys: to walk, to go in and out, and for the text", async () => {
    await press(Key.Home);
    await become(cards, "[start] storm calm Part end");
    await press(Key.ArrowRight);
    await press(Key.ArrowRight, { shift: true });
    await become(cards, "start [storm] [calm] Part end");
    await press(Key.End);
    await press(Key.ArrowLeft);
    await press(Key.Enter);
    await become(crumbs, "Publications›Book›Part");
    await become(onCard, "deep");
    await press(Key.Backspace);
    await become(cards, "start storm calm [Part] end");
    await become(onCard, "Part");
    await press(Key.ArrowUp, { alt: true });
    await become(cards, "start storm [Part] calm end");
    await become(onCard, "Part");
    await press(Key.Home);
    await press(Key.Enter);
    await become(row, "[start] Book · Cards");
    // The key brings the cards back, and from there the text.
    await press(Key.F8, { shift: true });
    await become(row, "start [Book · Cards]");
    await become(onCard, "start");
    await press(Key.F8, { shift: true });
    await become(row, "[start] Book · Cards");
    await press(Key.F8, { shift: true });
    await become(onCard, "start");
  });

  it("let the abstract be written, of a file and of a folder", async () => {
    await press(Key.F2, { shift: true });
    await type("A quiet start");
    await press(Key.Enter, { ctrl: true });
    await become(() => abstractOf("start"), "A quiet start");
    await become(onCard, "start");
    await written(path.join(book, "start.md"), "abstract: A quiet start");
    // Beside the cards it is the same document, with its undo.
    await browser.waitUntil(() => browser.execute(() => document.getElementById("details-abstract")?.value === "A quiet start"));
    await press("z", { ctrl: true });
    await become(() => abstractOf("start"), null);
    await become(onCard, "start");

    await card("Part").click();
    await browser.waitUntil(() => browser.execute(() => document.getElementById("folder-abstract") !== null));
    await card("Part").$("button.write").click();
    await type("To be given up");
    await press(Key.Escape);
    await become(() => abstractOf("Part"), null);
    await become(onCard, "Part");
    await press(Key.F2, { shift: true });
    await type("The way home");
    // Leaving it is enough.
    await card("calm").click();
    await become(() => abstractOf("Part"), "The way home");
    await become(last, "Changed the abstract of Part");
    expect(fs.readFileSync(path.join(book, "Part", "folder.yaml"), "utf8")).toContain("abstract: The way home");
    await undo();
    await become(() => abstractOf("Part"), null);
  });

  it("change the abstract and tags of a folder beside them", async () => {
    await card("Part").click();
    await $("#folder-abstract").click();
    await type("Far out");
    await $("#folder-tags").click();
    await become(() => abstractOf("Part"), "Far out");
    await type("sea,");
    await written(path.join(book, "Part", "folder.yaml"), "- sea");
    await card("Part").$('[data-tag="sea"]').waitForDisplayed();
  });

  it("show only those with a tag", async () => {
    await $("//*[contains(@class,'filter')]/button[starts-with(normalize-space(),'sea')]").click();
    await become(async () => (await cards()).replace(/[[\]]/g, ""), "storm Part calm");
    await card("storm").$('[data-tag="night"]').click();
    await become(async () => (await cards()).replace(/[[\]]/g, ""), "storm");
    for (const tag of ["night", "sea"]) await $(`//*[contains(@class,'filter')]/button[starts-with(normalize-space(),'${tag}')]`).click();
    await become(async () => (await cards()).replace(/[[\]]/g, ""), "start storm Part calm end");
  });

  it("are renamed and made on the cards", async () => {
    await card("calm").click();
    await press(Key.F2);
    await expect($("[data-view] .naming input")).toBeFocused();
    await type("quiet");
    await press(Key.Enter);
    await become(cards, "start storm Part [quiet] end");
    await become(onCard, "quiet");
    await press("n", { ctrl: true });
    await expect(field()).toBeFocused();
    await become(cards, "start storm Part [quiet] … end");
    await type("new");
    await press(Key.Enter);
    await become(cards, "start storm Part quiet [new] end");
    await become(onCard, "new");
    await become(row, "start [Book · Cards]");
  });

  it("open a text beside them, and stay when the window opens again", async () => {
    await card("storm").click({ button: "right" });
    await choice("Open in the other half").click();
    await become(row, "start [Book · Cards] [storm]");
    await expect(card("new")).toBeDisplayed();
    await card("new").click();
    await card("new").click({ button: "right" });
    await choice("Move to Archive").click();
    await become(async () => (await cards()).includes("new"), false);
    // Lexi leaves the project and opens it again.
    await $('button[aria-label="Project menu"]').click();
    await $('//*[@role="menuitem"][span="Close project"]').click();
    await $("button.recent").waitForDisplayed();
    await $("button.recent").click();
    await become(row, "start [Book · Cards] [storm]");
    await become(crumbs, "Publications›Book");
  });
});
