// The moments of a project and the history of an entry (M4_PLAN section 3.6, ADR-0019).
// Lexi starts with a project (wdio.conf.js).

import fs from "node:fs";
import path from "node:path";
import { browser, expect, $ } from "@wdio/globals";
import { become, book, item, root, row } from "../explorer.js";
import { editor, Key, press, showPart, type } from "../helpers.js";

const major = path.join(root, "Compendium", "Characters", "Major");
const entry = (name) => path.join(major, `${name}.md`);
const settings = path.join(root, "lexi.yaml");
const read = (file) => fs.readFileSync(file, "utf8");
const has = (file, text) =>
  browser
    .waitUntil(() => fs.existsSync(file) && read(file).includes(text), { timeout: 10_000 })
    .catch(() => {
      throw new Error(`${file} has no ${text}, but: ${read(file)}`);
    });
const hasNot = (file, text) => browser.waitUntil(() => !read(file).includes(text), { timeout: 10_000, timeoutMsg: `${file} still has ${text}` });
const labelled = (label) => $(`.details [aria-label="${label}"]`);
const button = (text) => $(".details").$(`button=${text}`);
const value = (selector) => () => browser.execute((s) => document.querySelector(s)?.value, selector);
const undo = () => $(".status-bar").$("button=Undo").click();

const moments = () =>
  browser.execute(() => Array.from(document.querySelectorAll(".moments > li"), (li) => li.querySelector("input").value).join(", "));
/** What the history says, each moment with its rows. */
const history = () =>
  browser.execute(() =>
    Array.from(document.querySelectorAll(".history [role=group][aria-label^='Until ']"), (g) => {
      const rows = Array.from(g.querySelectorAll(".what"), (w) => w.textContent.trim().replace(/\s+/g, " "));
      return `${g.getAttribute("aria-label")}: ${rows.join(", ")}`;
    }).join("; "),
  );

async function fill(field, text) {
  await field.click();
  await press("a", { ctrl: true });
  await type(text);
  await press(Key.Enter);
}

/** Writes in a field of several lines, and leaves it. */
async function write(id, text) {
  await $(id).click();
  await press("a", { ctrl: true });
  await type(text);
  await press(Key.Tab);
}

/** Chooses from a list. The driver cannot open the ones of the system. */
async function choose(select, value) {
  await select.waitForExist();
  await browser.execute(
    (e, value) => {
      e.value = value;
      if (e.value !== value) throw new Error(`there is no ${value}`);
      e.dispatchEvent(new Event("change", { bubbles: true }));
    },
    await select,
    value,
  );
}

const asOf = (moment) => choose($("#details-as-of"), moment);
const OCCUPATION = '[id="details-field-Occupation"]';

describe("The moments of a project", () => {
  before(async () => {
    await item("start").waitForDisplayed({ timeout: 30_000 });
    await browser.execute(() => {
      for (const key of Object.keys(localStorage)) if (key.startsWith("lexi.folds.")) localStorage.removeItem(key);
    });
    fs.mkdirSync(major, { recursive: true });
    const names = "names:\n  - kind: given name\n  - name: Voss\n    kind: family name\n  - name: Mara Voss\n    kind: full name\n";
    fs.writeFileSync(entry("Mara"), `---\n${names}links:\n  - to: '[[Tom]]'\n    kind: friend of\nfields:\n  Occupation: Pilot\n---\n\nKeeps the light.\n`);
    fs.writeFileSync(entry("Tom"), "Tom.\n");
    for (const folder of ["Compendium", "Characters", "Major"]) {
      await item(folder).waitForExist();
      if ((await item(folder).getAttribute("aria-expanded")) === "false") await item(folder).click();
    }
    await item("Mara").waitForExist();
  });

  it("are listed in the order of the story", async () => {
    await showPart("moments");
    // The field moves down with each one.
    await fill($("#moments-new"), "Book 2");
    await become(moments, "Book 2");
    // The next one can be typed at once.
    await type("Book 1");
    await press(Key.Enter);
    await become(moments, "Book 2, Book 1");
    await labelled("Move Book 1 up").click();
    await become(moments, "Book 1, Book 2");
    await has(settings, "moments:\n  - Book 1\n  - Book 2\n");
    await undo();
    await become(moments, "Book 2, Book 1");
    await labelled("Move Book 2 down").click();
    await become(moments, "Book 1, Book 2");
    await fill($("#moments-new"), "book 1");
    await $(".details .error").waitForDisplayed();
    expect(await $(".details .error").getText()).toBe("There is a moment with this name already.");
    expect(await value("#moments-new")()).toBe("book 1");
    await labelled("Name of the moment Book 2").click();
    await type("!!");
    await press(Key.Escape);
    await become(moments, "Book 1, Book 2");
    await fill($("#moments-new"), "Book 3");
    await become(moments, "Book 1, Book 2, Book 3");
    await labelled("Remove the moment Book 3").click();
    await become(moments, "Book 1, Book 2");
  });

  it("say which folders and scenes take place then", async () => {
    await labelled("Book 1: not used yet").click();
    const find = labelled("Folder or scene that takes place at Book 1");
    await find.click();
    await type("start");
    await $('.details [role="option"]').waitForDisplayed();
    await press(Key.Enter);
    await has(path.join(book, "start.md"), "tags:\n  - Book 1\n");
    await labelled("Book 1: 1 file").waitForExist();
    await find.click();
    await type("book");
    await $('.details [role="option"]').waitForDisplayed();
    await press(Key.Enter);
    await has(path.join(book, "folder.yaml"), "Book 1");
    await labelled("Book 1: 1 folder, 1 file").waitForExist();
    await labelled("Take Book out of Book 1").click();
    await labelled("Book 1: 1 file").waitForExist();
    await hasNot(path.join(book, "folder.yaml"), "Book 1");
  });

  it("keep the old value of a field", async () => {
    await item("Mara").doubleClick();
    await become(row, "[Mara]");
    await showPart("details");
    await $("#details-as-of").waitForExist();
    if (!(await $(OCCUPATION).isExisting())) {
      await browser.execute(() => document.querySelectorAll('.details h3 .fold[aria-expanded="false"]').forEach((b) => b.click()));
    }
    await become(value(OCCUPATION), "Pilot");
    // Half a word is no old value.
    const personality = '[id="details-field-Personality"]';
    await $(personality).click();
    await type("Stub");
    await has(entry("Mara"), "Personality: Stub\n");
    await type("born");
    await press(Key.Tab);
    await has(entry("Mara"), "Personality: Stubborn\n");
    expect(await button("Keep “Stub” in the history").isExisting()).toBe(false);
    await write(OCCUPATION, "Captain");
    await button("Keep “Pilot” in the history").click();
    await choose(labelled("Keep “Pilot” until"), "Book 1");
    await become(history, "Until Book 1: Occupation: Pilot");
    await has(entry("Mara"), "history:\n  - until: Book 1\n    fields:\n      Occupation: Pilot\n");
    // One step for each.
    await $("[data-view] h1").click();
    await press("z", { ctrl: true });
    await become(history, "");
    await become(value(OCCUPATION), "Captain");
    await press("y", { ctrl: true });
    await become(history, "Until Book 1: Occupation: Pilot");
  });

  it("show an entry as it was, and change that", async () => {
    await asOf("Book 1");
    await become(value(OCCUPATION), "Pilot");
    await write(OCCUPATION, "Cadet");
    await has(entry("Mara"), "      Occupation: Cadet\n");
    await asOf("Book 2");
    await become(value(OCCUPATION), "Captain");
    await asOf("");
    await become(value(OCCUPATION), "Captain");
    await fill(labelled("What happened: Book 1"), "made captain");
    await has(entry("Mara"), "    note: made captain\n");
  });

  it("keep an old name, until a new moment", async () => {
    await fill($('[id="details-names-main-family-name"]'), "Hale");
    await button("Keep “Voss, Mara Voss” in the history").click();
    await choose(labelled("Keep “Voss, Mara Voss” until"), " new");
    await labelled("New moment").waitForExist();
    await type("Wedding");
    await press(Key.Enter);
    await has(settings, "  - Wedding\n");
    await become(history, "Until Book 1: Occupation: Cadet; Until Wedding: family name: Voss, full name: Mara Voss");
    await has(entry("Mara"), "  - name: Mara Voss\n    kind: full name\n    until: Wedding\n");
    expect(read(entry("Mara"))).toContain("  - name: Hale\n    kind: family name\n    after: Wedding\n");
    await become(value('[id="details-names-main-full-name"]'), "Mara Hale");
    await asOf("Book 2");
    const then = () => browser.execute(() => Array.from(document.querySelectorAll('[aria-label="Names then"] li'), (l) => l.textContent.trim()).join(", "));
    await become(then, "Mara given name, Voss family name, Mara Voss full name");
    await asOf("");
  });

  it("say when a relationship holds", async () => {
    await labelled("When the relationship with Tom holds").click();
    await choose(labelled("friend of Tom: until"), "Book 2");
    await become(
      history,
      "Until Book 1: Occupation: Cadet; Until Book 2: friend of: Tom; Until Wedding: family name: Voss, full name: Mara Voss",
    );
    await has(entry("Mara"), "    kind: friend of\n    until: Book 2\n");
    expect(await labelled("Relationship with Tom").isExisting()).toBe(false);
    await labelled("When friend of Tom held").click();
    await choose(labelled("friend of Tom: until"), "");
    await labelled("Relationship with Tom").waitForExist();
    await hasNot(entry("Mara"), "until: Book 2");
    await labelled("When the relationship with Tom holds").click();
    await choose(labelled("friend of Tom: until"), "Book 2");
    await has(entry("Mara"), "    kind: friend of\n    until: Book 2\n");
    // From the other side it is the same.
    await item("Tom").doubleClick();
    await become(row, "Mara [Tom]");
    await become(history, "Until Book 2: friend of: Mara");
  });

  it("get another name everywhere", async () => {
    await showPart("moments");
    await labelled("Book 1: 1 file, 1 profile").waitForExist();
    await fill(labelled("Name of the moment Book 1"), "Part 1");
    await become(moments, "Part 1, Book 2, Wedding");
    await has(entry("Mara"), "  - until: Part 1\n");
    await has(path.join(book, "start.md"), "  - Part 1\n");
    // Mara is open, and goes on with its undo history.
    await item("Mara").doubleClick();
    await become(row, "[Mara] Tom");
    await showPart("details");
    await become(history, "Until Part 1: Occupation: Cadet; Until Book 2: friend of: Tom; Until Wedding: family name: Voss, full name: Mara Voss");
    await undo();
    await become(history, "Until Book 1: Occupation: Cadet; Until Book 2: friend of: Tom; Until Wedding: family name: Voss, full name: Mara Voss");
    await hasNot(settings, "Part 1");
  });

  it("go only if another one takes their place", async () => {
    await showPart("moments");
    await labelled("Remove the moment Book 2").click();
    await choose(labelled("What takes the place of Book 2"), "Book 1");
    await become(moments, "Book 1, Wedding");
    await has(entry("Mara"), "    kind: friend of\n    until: Book 1\n");
    await hasNot(entry("Mara"), "Book 2");
    // A scene that has it goes to the one before all others, and shows there.
    await labelled("Remove the moment Book 1").click();
    await choose(labelled("What takes the place of Book 1"), "Earlier");
    await labelled("Take start out of Earlier").waitForExist();
    await undo();
    await become(moments, "Book 1, Wedding");
    await labelled("Take start out of Earlier").waitForExist({ reverse: true });
    await has(path.join(book, "start.md"), "  - Book 1\n");
  });

  it("are offered for the list if another program has written them", async () => {
    fs.writeFileSync(entry("Tom"), "---\nhistory:\n  - until: The storm\n    fields:\n      Age: '30'\n---\n\nTom.\n");
    await button("Add to the list").waitForExist({ timeout: 15_000 });
    await button("Add to the list").click();
    await become(moments, "Book 1, Wedding, The storm");
    await button("Add to the list").waitForExist({ reverse: true });
  });
});
