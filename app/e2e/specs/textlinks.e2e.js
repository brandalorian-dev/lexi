// Links in the text (M4_PLAN section 3.7): the list after two brackets, following a link, the
// card over one, and links that lead nowhere. Lexi starts with a project (wdio.conf.js).

import fs from "node:fs";
import path from "node:path";
import { browser, expect, $, $$ } from "@wdio/globals";
import { become, book, choice, item, root, row } from "../explorer.js";
import { commitComposition, editor, expectMarkdown, insertText, Key, press, showPart, type } from "../helpers.js";

const isRight = process.env.LEXI_E2E_HALF === "right";
const major = path.join(root, "Compendium", "Characters", "Major");
const page = isRight ? "right" : "left";
/** The lines of the list, the chosen one in brackets. */
const list = () =>
  browser.execute(() =>
    Array.from(document.querySelectorAll("#link-list [role=option]"), (o) => {
      const name = o.querySelector("span").textContent;
      return o.getAttribute("aria-selected") === "true" ? `[${name}]` : name;
    }).join(", "),
  );
const listShown = () => $("#link-list").isExisting();
const card = () => browser.execute(() => document.querySelector("[role=tooltip]")?.innerText.split("\n").filter(Boolean).join(" · ") ?? null);
const link = (words) => editor().$(`.//*[contains(@class, "link") and normalize-space()="${words}"]`);
const linkClass = (name) => browser.execute((n) => Array.from(document.querySelectorAll(`.current .editor .${n}`), (l) => l.textContent).join(", "), name);

/** Not a new document: only a file in a project has files to link to. */
async function clear() {
  await press("a", { ctrl: true });
  await press(Key.Backspace);
  await expectMarkdown("");
}

async function clickWithCtrl(element) {
  await browser.action("key").down(Key.Ctrl).perform(true);
  await element.click();
  await browser.action("key").up(Key.Ctrl).perform();
}

describe(`Links in the text of the ${page} half`, () => {
  before(async () => {
    // Not while Lexi reads the project: it could find lexi.yaml empty.
    await item("start").waitForDisplayed({ timeout: 30_000 });
    const header = (fields, more = "") => `---\nabstract: Keeps the light\nfields:\n${fields}${more}---\n\n# Youth\n\nBy the sea.\n`;
    const past = "history:\n  - until: Book 1\n    fields:\n      Age: '24'\n";
    fs.mkdirSync(major, { recursive: true });
    fs.mkdirSync(path.join(root, "Research"), { recursive: true });
    fs.writeFileSync(path.join(root, "lexi.yaml"), "format: 1\nname: My Saga\nmoments:\n  - Book 1\n  - Book 2\n");
    fs.writeFileSync(path.join(major, "Mara Voss.md"), header("  Age: '40'\n  Occupation: Harbor master\n", past));
    fs.writeFileSync(path.join(major, "Marlin.md"), "");
    fs.writeFileSync(path.join(root, "Research", "Marsh.md"), "Wet.\n");
    await item("start").doubleClick();
    await become(row, "[start]");
    if (isRight) {
      // One more on the left, so that the text is in the right half.
      await item("storm").doubleClick();
      await item("start").click();
      await press(Key.F4);
      await become(row, "[storm] [start]");
    }
    await editor().click();
    // Until Lexi knows the new files: the list does not change by itself.
    await browser.waitUntil(async () => {
      await clear();
      await type("[[marsh");
      await browser.pause(300);
      return (await list()).startsWith("[Marsh]");
    }, { timeout: 30_000 });
    await clear();
  });

  it("begin with two brackets: a list to choose from, entries first", async () => {
    await type("See [[mar");
    await become(list, "[Mara Voss], Marlin, Marsh, New entry “mar”…");
    await press(Key.ArrowDown);
    await become(list, "Mara Voss, [Marlin], Marsh, New entry “mar”…");
    await press(Key.ArrowUp);
    await press(Key.Enter);
    await type(" now");
    await expectMarkdown("See [[Mara Voss]] now\n");
    expect(await listShown()).toBe(false);
  });

  it("take the first one if Enter comes before it is found", async () => {
    await clear();
    // The user goes on writing, however long it takes.
    await type(`[[marl${Key.Enter} walked`);
    await expectMarkdown("[[Marlin]] walked\n");
    await type(".");
    await expectMarkdown("[[Marlin]] walked.\n");
    await clear();
    await type("[[Mara Voss#Youth|her]] and [[Nobody]]");
    await expectMarkdown("[[Mara Voss#Youth|her]] and [[Nobody]]\n");
  });

  it("leave the brackets as text after Escape", async () => {
    await clear();
    await type("[[mar");
    await become(list, "[Mara Voss], Marlin, Marsh, New entry “mar”…");
    await press(Key.Escape);
    await type("k");
    await press(Key.Enter);
    await expectMarkdown("\\[\\[mark\n\n&nbsp;\n");
    expect(await listShown()).toBe(false);
  });

  it("stay open while the page is zoomed", async () => {
    await clear();
    await type("[[mar");
    await become(list, "[Mara Voss], Marlin, Marsh, New entry “mar”…");
    await press("+", { ctrl: true });
    await press("-", { ctrl: true });
    await press(Key.ArrowDown);
    await become(list, "Mara Voss, [Marlin], Marsh, New entry “mar”…");
    await press("0", { ctrl: true });
    await press(Key.Enter);
    await expectMarkdown("[[Marlin]]\n");
  });

  // As the events of each webview come: with a start and without one (ADR-0011).
  for (const start of [true, false]) {
    it(`work with an input method ${start ? "" : "that sends no start"}`, async () => {
      await clear();
      await insertText("[[");
      await become(async () => (await list()).includes("Mara Voss"), true);
      await commitComposition("mara", { start });
      await become(list, "[Mara Voss], New entry “mara”…");
      await press(Key.Enter);
      await commitComposition("海", { start });
      await expectMarkdown("[[Mara Voss]]海\n");
    });
  }

  it("are chosen with the mouse, which leaves the caret behind them", async () => {
    await clear();
    await type("[[mar");
    await become(list, "[Mara Voss], Marlin, Marsh, New entry “mar”…");
    await $$("#link-list [role=option]")[2].click();
    await type("es");
    await expectMarkdown("[[Marsh]]es\n");
  });

  it("make a new entry with the name that was typed", async () => {
    await clear();
    await type("[[Tamsin Grey");
    await become(list, "[New entry “Tamsin Grey”…]");
    await press(Key.Enter);
    await become(() => browser.execute(() => document.querySelector("dialog[open] h2")?.textContent), "New entry “Tamsin Grey” in…");
    await type("major");
    await press(Key.Enter);
    await expectMarkdown("[[Tamsin Grey]]\n");
    expect(fs.existsSync(path.join(major, "Tamsin Grey.md"))).toBe(true);
    // It does not open, and the user goes on writing.
    await type(" waits");
    await expectMarkdown("[[Tamsin Grey]] waits\n");
  });

  it("keep selected words, and can lead to a web address", async () => {
    await clear();
    await type("the keeper");
    await press("a", { ctrl: true });
    await press("k", { ctrl: true });
    await $("input[aria-label='Link to']").waitForDisplayed();
    await type("mara");
    await become(list, "[Mara Voss], New entry “mara”…");
    await press(Key.Enter);
    await expectMarkdown("[[Mara Voss|the keeper]]\n");
    await press(Key.End);
    await press("k", { ctrl: true });
    await $("input[aria-label='Link to']").waitForDisplayed();
    await type("https://tides.example");
    await become(list, "[https://tides.example]");
    await press(Key.Enter);
    await expectMarkdown("[the keeper](https://tides.example)\n");
  });

  it("show which lead nowhere, until there is a file", async () => {
    await clear();
    await type("[[Ada]] [[Mara Voss]] ");
    await become(() => linkClass("nowhere"), "Ada");
    fs.writeFileSync(path.join(major, "Ada.md"), "");
    await become(() => linkClass("nowhere"), "");
    fs.writeFileSync(path.join(root, "Research", "Ada.md"), "");
    await become(() => linkClass("unclear"), "Ada");
  });

  it("have a card with what the entry says of itself", async () => {
    await press(Key.Home);
    await press(Key.End);
    await press(Key.ArrowLeft);
    await press("K", { ctrl: true, shift: true });
    await become(card, "Mara Voss · Major character · Keeps the light");
    await press(Key.Escape);
    await become(card, null);
  });

  it("ask which file is meant if several fit, and open it next to the text", async () => {
    await press(Key.Home);
    await press(Key.Enter, { alt: true });
    await $("dialog[open]").waitForDisplayed();
    await $("dialog[open]").$("button=Research/Ada").click();
    await expectMarkdown("[[Research/Ada|Ada]] [[Mara Voss]]\n");
    await become(row, isRight ? "storm [Ada] [start]" : "[start] [Ada]");
  });

  it("are followed by a click with Ctrl, and a click alone only goes there", async () => {
    const before = await row();
    await link("Mara Voss").click();
    await browser.pause(300);
    expect(await row()).toBe(before);
    await clickWithCtrl(link("Mara Voss"));
    await become(row, isRight ? "storm [Mara Voss] [start]" : "[start] [Mara Voss]");
    // The user is still in the text with the link.
    await press(Key.End);
    await type("!");
    await expectMarkdown("[[Research/Ada|Ada]] [[Mara Voss]] !\n");
  });

  it("go to a heading far down in the file", async () => {
    const text = fs.readFileSync(path.join(major, "Mara Voss.md"), "utf8");
    fs.writeFileSync(path.join(major, "Tamsin Grey.md"), `${"Wind.\n\n".repeat(80)}# Past\n\nCalm.\n`);
    fs.writeFileSync(path.join(major, "Mara Voss.md"), `${text}\n[[#Late years]] [[Tamsin Grey#Past]]\n\n${"Waves.\n\n".repeat(80)}# Late years\n\nInland.\n`);
    await clear();
    await type("[[Mara Voss#Late years]] ");
    await expectMarkdown("[[Mara Voss#Late years]]\n");
    const shows = (name = "Late years") =>
      browser.execute((name) => {
        const heading = Array.from(document.querySelectorAll(".editor h1")).find((h) => h.textContent === name);
        const box = heading?.getBoundingClientRect();
        return Boolean(box && box.height > 0 && box.top > 0 && box.bottom < innerHeight);
      }, name);
    // Its profile shows it among the notes. The link leads to the text itself.
    await browser.waitUntil(() => browser.execute(() => Array.from(document.querySelectorAll("[data-view] .notes h1"), (h) => h.textContent).includes("Late years")));
    expect(await shows()).toBe(false);
    await clickWithCtrl(link("Mara Voss#Late years"));
    await browser.waitUntil(() => shows());
    await press(Key.End);
    await type("!");
    await expectMarkdown("[[Mara Voss#Late years]] !\n");
    // Back from the profile, the notes are where they were.
    // (Not with the mouse, for which the driver would scroll.)
    const pushed = (label) => browser.execute((l) => Array.from(document.querySelectorAll("button")).find((b) => b.textContent.trim() === l).click(), label);
    await pushed("Show the profile");
    await $("[data-view] .bar").waitForExist();
    await pushed("Edit the notes");
    await browser.waitUntil(() => shows());
    // And from there by a link in them.
    await $("button=Show the profile").click();
    await $('[data-view] .notes .link[data-link="#Late years"][role=link]').click();
    await browser.waitUntil(() => shows());
    await $("button=Show the profile").click();
    await $('[data-view] .notes .link[data-link="Tamsin Grey#Past"][role=link]').click();
    await browser.waitUntil(() => shows("Past"));
    await $('//*[@role="tab"][contains(., "start")]').click();
  });

  it("show a character as of the moment of the scene", async () => {
    const start = path.join(book, "start.md");
    await browser.waitUntil(() => fs.readFileSync(start, "utf8").endsWith("!\n"));
    fs.writeFileSync(start, "---\ntags:\n  - Book 1\n---\n\n[[Mara Voss]] came.\n");
    await expectMarkdown("---\ntags:\n  - Book 1\n---\n\n[[Mara Voss]] came.\n");
    await showPart("details");
    await link("Mara Voss").moveTo();
    await become(card, "Mara Voss · Major character · Keeps the light");
    // A key goes to the page in WebKitGTK, and in WebView2 to the tab that was clicked.
    await press(Key.Shift);
    await become(card, null);
    const details = () => browser.execute(() => document.querySelector('.details ul[aria-label="Characters"] li')?.innerText.replace(/\s+/g, " ").trim() ?? null);
    await become(details, "Mara Voss 24, Harbor master in the text");
  });

  // Last: after a right click WebKitWebDriver ignores Shift.
  it("go from the menu, and their words stay", async () => {
    await link("Mara Voss").click({ button: "right" });
    await choice("Remove link").click();
    await expectMarkdown("---\ntags:\n  - Book 1\n---\n\nMara Voss came.\n");
    expect(await editor().$(".link").isExisting()).toBe(false);
  });
});
