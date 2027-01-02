// What is asked when an entry gets another name, goes to the Archive or is deleted, or a rank
// changes (M4_PLAN section 3.4). Lexi starts with a project (wdio.conf.js).

import fs from "node:fs";
import path from "node:path";
import { browser, expect, $ } from "@wdio/globals";
import { become, book, choice, field, item, root, row } from "../explorer.js";
import { editor, Key, press, showPart, type } from "../helpers.js";

const major = path.join(root, "Compendium", "Characters", "Major");
const organizations = path.join(root, "Compendium", "Organizations");
const entry = (name) => path.join(major, `${name}.md`);
const scene = path.join(book, "start.md");
const read = (file) => fs.readFileSync(file, "utf8");
const has = (file, text) =>
  browser
    .waitUntil(() => fs.existsSync(file) && read(file).includes(text), { timeout: 10_000 })
    .catch(() => {
      throw new Error(`${file} has no ${text}, but: ${fs.existsSync(file) ? read(file) : "is not there"}`);
    });
const labelled = (label) => $(`.details [aria-label="${label}"]`);
const value = (selector) => () => browser.execute((s) => document.querySelector(s)?.value, selector);
const undo = () => $(".status-bar").$("button=Undo").click();

const dialog = () => $("dialog[aria-labelledby=rename-title]");
const title = () => $("#rename-title");
const pick = (choice) => $(`dialog input[value=${choice}]`).click();
const confirm = () => dialog().$("button[type=submit]").click();
/** What the window lists: each name before and after, with how often it is in the text. */
const table = () =>
  browser.execute(() =>
    Array.from(document.querySelectorAll("dialog tbody tr"), (tr) => {
      const [label, before, , count] = Array.from(tr.cells, (c) => c.textContent.trim());
      return `${label}: ${before} > ${tr.querySelector("input").value} (${count})`;
    }).join("; "),
  );

/** Chooses from a list. The driver cannot open the ones of the system. */
async function choose(select, value) {
  await select.waitForExist();
  await browser.execute(
    (e, value) => {
      e.value = value;
      e.dispatchEvent(new Event("change", { bubbles: true }));
    },
    await select,
    value,
  );
}

async function rename(name, to) {
  await item(name).click();
  await press(Key.F2);
  await field().waitForExist();
  await press("a", { ctrl: true });
  await type(to);
  await press(Key.Enter);
}

async function fill(selector, text) {
  await $(selector).click();
  await press("a", { ctrl: true });
  await type(text);
  await press(Key.Tab);
}

const TEXT = "[[Mara Voss|Mara]] met Captain [[Mara Voss]]. [[Mara Voss|Voss]] and [[Mara Voss|the keeper]] left. Mara came back.\n";

describe("Another name", () => {
  before(async () => {
    await item("start").waitForDisplayed({ timeout: 30_000 });
    fs.mkdirSync(major, { recursive: true });
    fs.mkdirSync(organizations, { recursive: true });
    const names = "names:\n  - kind: full name\n  - name: Mara\n    kind: given name\n  - name: Voss\n    kind: family name\n";
    const rank = "  - name: Lantern Captain\n    kind: formal rank\n";
    fs.writeFileSync(entry("Mara Voss"), `---\n${names}${rank}links:\n  - to: '[[Harbor Guard]]'\n    kind: member of\n---\n\nKeeps the light.\n`);
    fs.writeFileSync(
      path.join(organizations, "Harbor Guard.md"),
      "---\nfields:\n  Ranks and positions:\n    - Name: Lantern Captain\n      Abbreviation: LCpt\n---\n\nGuards.\n",
    );
    fs.writeFileSync(scene, TEXT);
    for (const folder of ["Compendium", "Characters", "Major", "Organizations"]) {
      await item(folder).waitForExist();
      if ((await item(folder).getAttribute("aria-expanded")) === "false") await item(folder).click();
    }
    await item("Mara Voss").waitForExist();
    await item("start").doubleClick();
    await become(row, "[start]");
    // The index has read all of it.
    await showPart("details");
    await $('.details [aria-label="Characters"]').waitForExist();
  });

  it("asks in the Explorer, and corrects the linked words", async () => {
    await rename("Mara Voss", "Nora Voss");
    await dialog().waitForDisplayed();
    expect(await title().getText()).toBe("Rename Mara Voss to Nora Voss?");
    await become(table, "Full name: Mara Voss > Nora Voss (1); Given name: Mara > Nora (1); Family name: Voss > Voss (1, stay)");
    // "Mara came back" has no link.
    await dialog().$("p[role=status]").waitForExist();
    expect(await dialog().getText()).toContain("1 place with other words stays as it is.");
    await press(Key.Escape);
    await dialog().waitForDisplayed({ reverse: true });
    expect(read(scene)).toBe(TEXT);
    // The name can still be corrected.
    await field().waitForExist();
    await press(Key.Enter);
    await dialog().waitForDisplayed();
    // None can be empty, and a line stays while something else is typed in it.
    const given = dialog().$('input[aria-label^="Given name after"]');
    const submits = () => dialog().$("button[type=submit]").isEnabled();
    await given.click();
    await press("a", { ctrl: true });
    await press(Key.Backspace);
    await browser.waitUntil(async () => !(await submits()));
    await type("Mara");
    await browser.waitUntil(submits);
    expect(await given.getValue()).toBe("Mara");
    await press("a", { ctrl: true });
    await type("Nora");
    await confirm();
    await item("Nora Voss").waitForExist();
    const now = "[[Nora Voss|Nora]] met Captain [[Nora Voss]]. [[Nora Voss|Voss]] and [[Nora Voss|the keeper]] left. Mara came back.\n";
    await has(scene, now);
    await has(entry("Nora Voss"), "name: Nora\n");
    await item("start").click();
    await become(row, "[start] Nora Voss");
    expect(await editor().getText()).toContain("Nora met Captain Nora Voss. Voss and the keeper left. Mara came back.");
  });

  it("does not come back with an undo in an open file, and goes with that of the operation", async () => {
    await editor().click();
    await press(Key.End, { ctrl: true });
    await type(" End");
    await browser.waitUntil(async () => (await editor().getText()).includes("End"));
    await press("z", { ctrl: true });
    await press("z", { ctrl: true });
    expect(await editor().getText()).toContain("Nora met Captain Nora Voss.");
    await undo();
    await item("Mara Voss").waitForExist();
    await has(scene, "[[Mara Voss|Mara]] met Captain [[Mara Voss]].");
    expect(await editor().getText()).toContain("Mara met Captain Mara Voss.");
    expect(await $(".notice").isExisting()).toBe(false);
  });

  it("asks in the form, and keeps the old name until a moment", async () => {
    await item("Mara Voss").doubleClick();
    await become(row, "start [Mara Voss]");
    await $('[id="details-names-main-family-name"]').waitForExist();
    await fill('[id="details-names-main-family-name"]', "Hale");
    await dialog().waitForDisplayed();
    expect(await title().getText()).toBe("Change the name of Mara Voss?");
    expect(await dialog().$$("input[type=radio]").length).toBe(3);
    await press(Key.Escape);
    await become(value('[id="details-names-main-family-name"]'), "Voss");
    await fill('[id="details-names-main-family-name"]', "Hale");
    await dialog().waitForDisplayed();
    await pick("keep");
    expect(await dialog().$("button[type=submit]").isEnabled()).toBe(false);
    await choose(dialog().$("select"), " new");
    await dialog().$(".until input").waitForExist();
    await type("Book 1");
    await press(Key.Enter);
    await browser.waitUntil(() => dialog().$("button[type=submit]").isEnabled());
    await confirm();
    await has(entry("Mara Voss"), "name: Hale\n");
    await has(entry("Mara Voss"), "until: Book 1");
    expect(read(scene)).toContain("[[Mara Voss|Voss]]");
    await become(value('[id="details-names-main-family-name"]'), "Hale");
    await $("[data-view] h1").click();
    await press("z", { ctrl: true });
    await become(value('[id="details-names-main-family-name"]'), "Voss");
  });

  it("renames the file with the name in the form, in one step", async () => {
    await fill('[id="details-names-main-given-name"]', "Nora");
    await dialog().waitForDisplayed();
    await confirm();
    await item("Nora Voss").waitForExist();
    await become(row, "start [Nora Voss]");
    await become(value('[id="details-names-main-full-name"]'), "Nora Voss");
    await has(scene, "[[Nora Voss|Nora]] met");
    await undo();
    await item("Mara Voss").waitForExist();
    await become(value('[id="details-names-main-given-name"]'), "Mara");
    await has(scene, TEXT.trim());
  });

  it("asks the characters when a rank changes", async () => {
    await item("Harbor Guard").doubleClick();
    await become(row, "start Mara Voss [Harbor Guard]");
    const section = $('.details [aria-label="Ranks and positions"][role=group]');
    await section.waitForExist();
    const heading = section.$("h3 .fold");
    if ((await heading.getAttribute("aria-expanded")) === "false") await heading.click();
    await section.$("li .fold").click();
    const rank = '[id="details-group-Ranks and positions-0-Name"]';
    await $(rank).click();
    await press("a", { ctrl: true });
    await type("Lamp Captain");
    // Nothing is asked while the user types.
    await browser.pause(1_200);
    expect(await dialog().isDisplayed()).toBe(false);
    await press(Key.Tab);
    await dialog().waitForDisplayed();
    expect(await title().getText()).toBe("Change Lantern Captain to Lamp Captain?");
    expect(await dialog().$$('input[type="checkbox"]').length).toBe(1);
    await confirm();
    await has(path.join(organizations, "Harbor Guard.md"), "Name: Lamp Captain\n");
    await has(entry("Mara Voss"), "name: Lamp Captain\n");
    await undo();
    await has(path.join(organizations, "Harbor Guard.md"), "Name: Lantern Captain\n");
    await has(entry("Mara Voss"), "name: Lantern Captain\n");
    await become(value(rank), "Lantern Captain");
  });

  it("asks about the links when an entry is archived", async () => {
    await item("start").click();
    await become(row, "[start] Mara Voss Harbor Guard");
    await editor().click();
    await press(Key.End, { ctrl: true });
    await type(" End");
    await item("Mara Voss").click();
    await press(Key.Delete);
    const ask = $("dialog[open] #ask-text");
    await ask.waitForDisplayed();
    expect(await ask.getText()).toContain("4 places in the text, in 1 file, lead there.");
    await $("dialog[open]").$("button=Cancel").click();
    await item("Mara Voss").click({ button: "right" });
    await choice("Move to Archive").click();
    await $("dialog[open]").$("button=Archive and Remove the Links").click();
    await has(scene, "Mara met Captain Mara Voss. Voss and the keeper left.");
    // What was just written is saved, and comes along both ways with its undo history.
    expect(read(scene)).toContain("Mara came back. End");
    await undo();
    await has(scene, `${TEXT.trim()} End`);
    await item("start").click();
    await become(row, "[start] Mara Voss Harbor Guard");
    await browser.waitUntil(async () => (await editor().$$(".link").length) === 4);
    await editor().click();
    await press("z", { ctrl: true });
    await has(scene, TEXT);
    expect(await editor().getText()).not.toContain("End");
    expect(await $(".notice").isExisting()).toBe(false);
  });
});
