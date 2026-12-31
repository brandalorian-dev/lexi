// The cards of a folder (M4_PLAN section 3.10): opening them, dragging with a real mouse, the
// keys, and what is changed on them. Lexi starts with a project (wdio.conf.js).
//
// The tests that drag come before the right clicks (move.e2e.js says why).

import fs from "node:fs";
import path from "node:path";
import { browser, expect, $, $$ } from "@wdio/globals";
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

/** With a double click, which does not scroll there by itself as a click does. */
async function openCard(card) {
  await card.scrollIntoView({ block: "center" });
  await card.doubleClick();
}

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
    // Room for two cards next to each other and three below: the window can be small (in CI on
    // Windows 1028 by 749), and the mouse must stay in it.
    await item("start").click();
    await press("d", { ctrl: true, shift: true });
    await $("[data-debug] button").waitForDisplayed({ reverse: true });
    await press(Key.F9);
    await $("#information-details").waitForDisplayed({ reverse: true });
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
    await openCard(card("Part"));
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
    await press(Key.F9);
    await showPart("details");
    await card("Part").click();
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
    // Each builds on the one before, however fast they come.
    await type("one,two,three,");
    for (const tag of ["one", "two", "three"]) await written(path.join(book, "Part", "folder.yaml"), `- ${tag}`);
    for (const tag of ["one", "two", "three"]) {
      await $(`button[aria-label="Remove ${tag}"]`).click();
      await $(`button[aria-label="Remove ${tag}"]`).waitForExist({ reverse: true });
    }
    await card("Part").$('[data-tag="sea"]').waitForDisplayed();
  });

  it("keep an abstract undone when another card is selected", async () => {
    const field = () => browser.execute(() => document.getElementById("folder-abstract")?.value ?? null);
    await $("#folder-abstract").click();
    await type(" at sea");
    await card("Part").click();
    await become(() => abstractOf("Part"), "Far out at sea");
    await become(last, "Changed the abstract of Part");
    await undo();
    await become(field, "Far out");
    await card("calm").click();
    await browser.waitUntil(async () => (await field()) === null);
    await browser.pause(500);
    expect(await abstractOf("Part")).toBe("Far out");
    expect(fs.readFileSync(path.join(book, "Part", "folder.yaml"), "utf8")).not.toContain("at sea");
  });

  it("keep the field of an abstract that cannot be saved", async () => {
    const [file, good] = [path.join(book, "Part", "folder.yaml"), fs.readFileSync(path.join(book, "Part", "folder.yaml"), "utf8")];
    await card("Part").click();
    fs.writeFileSync(file, "order: [\n");
    await browser.pause(1_000);
    await press(Key.F2, { shift: true });
    await type("Kept");
    await press(Key.Enter, { ctrl: true });
    await browser.waitUntil(() => browser.execute(() => document.querySelector(".cards .message")?.textContent !== ""));
    const kept = () => browser.execute(() => document.querySelector("[data-card] textarea")?.value ?? null);
    expect(await kept()).toContain("Kept");
    fs.writeFileSync(file, good);
    await become(() => browser.execute(() => document.getElementById("folder-abstract")?.value), "Far out");
    await press(Key.Escape);
    await become(kept, null);
    await become(() => abstractOf("Part"), "Far out");
  });

  it("have what is written on them saved with Ctrl+S", async () => {
    await card("calm").click();
    await browser.waitUntil(() => browser.execute(() => document.getElementById("details-abstract") !== null));
    await press(Key.F2, { shift: true });
    await type("No wind");
    await press("s", { ctrl: true });
    await written(path.join(book, "calm.md"), "abstract: No wind");
    await press(Key.Enter, { ctrl: true });
    await become(() => abstractOf("calm"), "No wind");
    await become(onCard, "calm");
  });

  it("show only those with a tag", async () => {
    await $("//*[contains(@class,'filter')]/button[starts-with(normalize-space(),'sea')]").click();
    await become(async () => (await cards()).replace(/[[\]]/g, ""), "storm Part calm");
    await card("storm").$('[data-tag="night"]').click();
    await become(async () => (await cards()).replace(/[[\]]/g, ""), "storm");
    for (const tag of ["night", "sea"]) await $(`//*[contains(@class,'filter')]/button[starts-with(normalize-space(),'${tag}')]`).click();
    await become(async () => (await cards()).replace(/[[\]]/g, ""), "start storm Part calm end");
  });

  it("are selected and made among those with a tag", async () => {
    const tag = (name) => $(`//*[contains(@class,'filter')]/button[starts-with(normalize-space(),'${name}')]`);
    await card("start").click();
    await tag("sea").click();
    await become(cards, "storm Part calm");
    await card("Part").click();
    await tag("night").click();
    await become(cards, "storm");
    await tag("sea").click();
    await tag("night").click();
    await become(cards, "start storm Part calm end");
    // What does not show between the two is not selected.
    fs.writeFileSync(path.join(book, "end.md"), "---\ntags: [night]\n---\n\nThis is end.\n");
    await card("end").$('[data-tag="night"]').waitForDisplayed();
    await tag("night").click();
    await become(cards, "storm end");
    await card("storm").click();
    await press(Key.ArrowRight, { shift: true });
    await become(cards, "[storm] [end]");
    await tag("night").click();
    await become(cards, "start [storm] Part calm [end]");
    // A new one shows, although it has no tag, until something else is selected.
    await tag("night").click();
    await card("storm").click();
    await press("n", { ctrl: true });
    await expect(field()).toBeFocused();
    await type("untagged");
    await press(Key.Enter);
    await become(cards, "storm [untagged] end");
    await card("end").click();
    await become(cards, "storm [end]");
    await tag("night").click();
    await become(cards, "start storm untagged Part calm [end]");
    fs.rmSync(path.join(book, "untagged.md"));
    await become(async () => (await cards()).includes("untagged"), false);
  });

  it("have a place for a new one when none has all the tags", async () => {
    const tag = (name) => $(`//*[contains(@class,'filter')]/button[starts-with(normalize-space(),'${name}')]`);
    const storm = path.join(book, "storm.md");
    const old = fs.readFileSync(storm, "utf8");
    fs.writeFileSync(storm, old.replace("  - night\n", ""));
    await card("storm").$('[data-tag="night"]').waitForExist({ reverse: true });
    await tag("night").click();
    await tag("sea").click();
    await become(cards, "");
    await expect($("[data-view] .none")).toHaveText("No card has all of these tags.");
    await press("n", { ctrl: true });
    await expect($("[data-view] .naming input")).toBeFocused();
    await press(Key.Escape);
    await tag("sea").click();
    await tag("night").click();
    fs.writeFileSync(storm, old);
    await card("storm").$('[data-tag="night"]').waitForExist();
  });

  it("leave the Explorer hidden while a name is typed on them", async () => {
    const isShown = () => browser.execute(() => document.querySelector("[role=tree]")?.checkVisibility?.() ?? document.querySelector("[role=tree]") !== null);
    await press(Key.F8);
    await become(isShown, false);
    await card("calm").click();
    await press(Key.F2);
    await expect($("[data-view] .naming input")).toBeFocused();
    expect(await isShown()).toBe(false);
    await press(Key.Escape);
    await press(Key.F8);
    await become(isShown, true);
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

  it("keep to their half when both have cards", async () => {
    const at = (half, name) => $$(".half")[half].$(`.//*[@data-card][.//span[contains(@class,"name") and normalize-space()="${name}"]]`);
    const used = () => browser.execute(() => Array.from(document.querySelectorAll(".half")).findIndex((h) => h.contains(document.activeElement)));
    const fields = () => browser.execute(() => Array.from(document.querySelectorAll(".half"), (h) => h.querySelectorAll("[data-card] textarea").length).join(" "));
    await openCard(card("storm"));
    await become(row, "start Book · Cards [storm]");
    await press(Key.F4);
    await become(row, "start [Book · Cards] [storm]");
    await item("Publications").moveTo();
    await item("Publications").$("button.cards").click();
    await become(row, "start [Book · Cards] storm [Publications · Cards]");

    // What ends in one half leaves the focus and the selection there.
    await at(0, "quiet").click();
    await press(Key.F2, { shift: true });
    await become(fields, "1 0");
    await press(Key.Enter, { ctrl: true });
    await become(fields, "0 0");
    await browser.pause(300);
    expect(await used()).toBe(0);
    await become(onCard, "quiet");

    // A name that is being typed counts when the user goes on in the other half.
    await press("n", { ctrl: true });
    await expect(field()).toBeFocused();
    await type("left");
    await at(1, "Book").click();
    await browser.waitUntil(() => fs.existsSync(path.join(book, "left.md")));
    await at(0, "left").waitForDisplayed();
    expect(await used()).toBe(1);
    fs.rmSync(path.join(book, "left.md"));
    await at(0, "left").waitForExist({ reverse: true });

    // The same cards twice.
    await openCard(at(1, "Book"));
    await become(row, "start [Book · Cards] storm [Book · Cards]");
    await at(1, "quiet").click();
    await press(Key.F2, { shift: true });
    await become(fields, "0 1");
    await browser.pause(300);
    await become(fields, "0 1");
    await press(Key.Escape);
    await become(fields, "0 0");
    expect(await used()).toBe(1);
    await press("w", { ctrl: true });
    await press("w", { ctrl: true });
    await become(row, "start [Book · Cards]");
  });

  it("show the selected one of many", async () => {
    const tab = (name) => $(`//*[@data-tab-row]//*[@role="tab"][contains(.,"${name}")]`);
    const isInSight = () =>
      browser.execute(() => {
        const [card, desk] = [document.activeElement?.closest("[data-card]"), document.querySelector(".current .desk")];
        if (!card || !desk) return "no card";
        const [a, b] = [card.getBoundingClientRect(), desk.getBoundingClientRect()];
        return a.top >= b.top - 1 && a.bottom <= b.bottom + 1 && desk.scrollTop > 0;
      });
    fs.mkdirSync(path.join(book, "Long"));
    for (let i = 10; i < 60; i++) {
      fs.writeFileSync(path.join(book, "Long", `n${i}.md`), `---\nabstract: >-\n  ${"Long words. ".repeat(20)}\n---\n\nText.\n`);
    }
    await card("Long").waitForDisplayed();
    await openCard(card("Long"));
    await become(crumbs, "Publications›Book›Long");
    await press(Key.End);
    await press(Key.Enter);
    await become(row, "start Long · Cards [n59]");
    // A tab that is new has no place to come back to.
    await tab("Long").click();
    await press("w", { ctrl: true });
    await tab("n59").click();
    await become(row, "start [n59]");
    await press(Key.F8, { shift: true });
    await become(row, "start n59 [Long · Cards]");
    await become(onCard, "n59");
    // The abstracts come in later, and make the cards longer.
    await browser.pause(700);
    expect(await isInSight()).toBe(true);
    // The page stays where it is while the last abstract gets longer.
    await press(Key.F2, { shift: true });
    for (let i = 0; i < 12; i++) await press(Key.Enter);
    const places = await browser.execute(() => {
      const [desk, field] = [document.querySelector(".current .desk"), document.querySelector("[data-card] textarea")];
      desk.scrollTop = desk.scrollHeight;
      const before = desk.scrollTop;
      field.dispatchEvent(new InputEvent("input", { bubbles: true }));
      return [before, desk.scrollTop];
    });
    expect(places[1]).toBe(places[0]);
    await press(Key.Escape);
    await press(Key.Backspace);
    await become(crumbs, "Publications›Book");
    await tab("n59").click();
    await press("w", { ctrl: true });
    await tab("Book").click();
    await become(row, "start [Book · Cards]");
    fs.rmSync(path.join(book, "Long"), { recursive: true });
    await card("Long").waitForExist({ reverse: true });
  });

  // From here on with right clicks, after which Shift does nothing.

  it("show a new folder also without the tag that is chosen", async () => {
    const tag = $("//*[contains(@class,'filter')]/button[starts-with(normalize-space(),'night')]");
    await tag.click();
    await become(async () => (await cards()).replace(/[[\]]/g, ""), "storm end");
    await card("end").click({ button: "right" });
    await choice("New folder…").click();
    await expect(field()).toBeFocused();
    await type("other");
    await press(Key.Enter);
    await become(cards, "storm end [other]");
    await become(onCard, "other");
    await tag.click();
    fs.rmSync(path.join(book, "other"), { recursive: true });
    await become(async () => (await cards()).includes("other"), false);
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
