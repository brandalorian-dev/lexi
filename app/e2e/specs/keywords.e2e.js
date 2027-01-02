// The words of the Compendium in the text (M4_PLAN section 3.8): underlines, what they lead to,
// and where an entry is mentioned. Lexi starts with a project (wdio.conf.js).

import fs from "node:fs";
import path from "node:path";
import { browser, expect, $ } from "@wdio/globals";
import { become, book, item, root, row } from "../explorer.js";
import { commitComposition, editor, expectMarkdown, Key, press, showPart, type } from "../helpers.js";

const major = path.join(root, "Compendium", "Characters", "Major");
/** The underlined words, in order. */
const underlined = () =>
  browser.execute(() =>
    Array.from(CSS.highlights.get("mention") ?? [])
      .sort((a, b) => a.compareBoundaryPoints(Range.START_TO_START, b))
      .map((r) => r.toString())
      .join(", "),
  );
const card = () => browser.execute(() => document.querySelector("[role=tooltip]")?.innerText.split("\n").filter(Boolean).join(" · ") ?? null);
const listed = (label) =>
  browser.execute((l) => Array.from(document.querySelectorAll(`.details ul[aria-label="${l}"] .name`), (n) => n.textContent).join(", "), label);

/** Where an underlined word is, from the middle of the window as WebDriver counts for `move`. */
const placeOf = (word) =>
  browser.execute((w) => {
    const range = Array.from(CSS.highlights.get("mention") ?? []).find((r) => r.toString() === w);
    const box = range.getBoundingClientRect();
    return { x: Math.round((box.left + box.right) / 2), y: Math.round((box.top + box.bottom) / 2) };
  }, word);

async function pointAt(word) {
  const { x, y } = await placeOf(word);
  await browser.action("pointer").move({ x: x - 3, y }).move({ x, y }).perform(true);
}

async function clickWithCtrl(word) {
  const { x, y } = await placeOf(word);
  await browser.action("key").down(Key.Ctrl).perform(true);
  await browser.action("pointer").move({ x, y }).down().up().perform(true);
  await browser.action("key").up(Key.Ctrl).perform();
}

async function clear() {
  await press("a", { ctrl: true });
  await press(Key.Backspace);
  await expectMarkdown("");
}

describe("The words of the Compendium", () => {
  before(async () => {
    await item("start").waitForDisplayed({ timeout: 30_000 });
    fs.mkdirSync(major, { recursive: true });
    fs.writeFileSync(
      path.join(major, "Mara Voss.md"),
      "---\nabstract: Keeps the light\nnames:\n  - name: Mara\n    kind: given name\n  - name: Voss\n    kind: family name\n  - name: Captain\n    kind: formal rank\nkeywords:\n  - keeper\n---\n\nMara and Tom.\n",
    );
    fs.writeFileSync(path.join(major, "Tom Voss.md"), "---\nnames:\n  - name: Tom\n    kind: given name\n  - name: Voss\n    kind: family name\n  - name: Harbormaster\n    kind: guild rank\n---\n");
    await item("start").doubleClick();
    await become(row, "[start]");
    await editor().click();
    await clear();
    await type("Mara");
    await browser.waitUntil(async () => (await underlined()) === "Mara", { timeout: 30_000 });
  });

  it("are underlined as they are typed, whole words and the longest", async () => {
    await clear();
    await type("The captain saw Captain Mara Voss, Mara's KEEPER, a goalkeeper and voss");
    await become(underlined, "Captain Mara Voss, Mara, KEEPER");
    await press(Key.Home, { ctrl: true });
    await press(Key.Delete, { times: 23 });
    await become(underlined, "Mara Voss, Mara, KEEPER");
    // It can take more than one step back.
    await browser.waitUntil(async () => {
      await press("z", { ctrl: true });
      await browser.pause(100);
      return (await underlined()) === "Captain Mara Voss, Mara, KEEPER";
    });
    await browser.waitUntil(async () => {
      const starts = await browser.execute(() => document.querySelector(".current .editor").textContent.startsWith("The"));
      if (!starts) await press("z", { ctrl: true });
      return starts;
    });
    // Nothing of it is in the file.
    await expectMarkdown("The captain saw Captain Mara Voss, Mara’s KEEPER, a goalkeeper and voss\n");
  });

  for (const start of [true, false]) {
    it(`are found in what an input method writes ${start ? "" : "that sends no start"}`, async () => {
      await clear();
      await commitComposition("Mara", { start });
      await become(underlined, "Mara");
      await commitComposition("n", { start });
      await become(underlined, "");
    });
  }

  it("are not underlined in links, and a link takes the underline away", async () => {
    await clear();
    await type("[[Mara Voss]] and Mara");
    await become(underlined, "Mara");
  });

  it("have the card of their entry under the mouse and by a key", async () => {
    await pointAt("Mara");
    await become(card, "Mara Voss · Major character · Keeps the light");
    await type("!");
    await become(card, null);
    await press(Key.ArrowLeft, { times: 2 });
    await press("K", { ctrl: true, shift: true });
    await become(card, "Mara Voss · Major character · Keeps the light");
    await press(Key.Escape);
    await become(card, null);
  });

  it("lead to their entry with Ctrl and a click", async () => {
    await clickWithCtrl("Mara");
    await become(row, "[start] [Mara Voss]");
    // Its own names do not count in its notes.
    await $('[data-half="1"]').$("button=Edit the notes").click();
    await become(underlined, "Mara, Tom");
    await $('[data-half="1"]').$("button=Show the profile").click();
    await become(underlined, "Mara");
    await $('[data-half="0"] .editor').click();
    await press(Key.End);
    await type("!");
    await expectMarkdown("[[Mara Voss]] and Mara!!\n");
  });

  it("ask which entry is meant if there are several", async () => {
    await clear();
    await type("Voss");
    await press("K", { ctrl: true, shift: true });
    await become(card, "Voss · Several entries fit. Follow it to choose one. · Compendium/Characters/Major/Mara Voss · Compendium/Characters/Major/Tom Voss");
    await press(Key.Enter, { alt: true });
    await $("dialog[open]").waitForDisplayed();
    await $("dialog[open]").$("button=Compendium/Characters/Major/Tom Voss").click();
    await become(row, "[start] [Tom Voss]");
  });

  it("show each time, or only first, or not at all", async () => {
    await clear();
    await type(`Mara, Tom, Mara${Key.Enter}Mara`);
    await become(underlined, "Mara, Tom, Mara, Mara");
    const choose = async (choice) => {
      await press(",", { ctrl: true });
      await $("#settings-mention-choice").selectByAttribute("value", choice);
      await press(Key.Escape);
      // Closing it puts the caret back, a moment later: a key pressed before that can be lost.
      await $("dialog[open]").waitForExist({ reverse: true });
      await expect(editor()).toBeFocused();
      await browser.pause(100);
    };
    await choose("paragraph");
    await become(underlined, "Mara, Tom, Mara");
    await choose("file");
    await become(underlined, "Mara, Tom");
    await press(Key.Home, { ctrl: true });
    await press(Key.Delete, { times: 4 });
    await become(underlined, "Tom, Mara");
    await choose("all");
    await press("u", { alt: true });
    await become(underlined, "");
    await press("u", { alt: true });
    await become(underlined, "Tom, Mara, Mara");
    await press(Key.F11);
    await become(underlined, "");
    await press(Key.F11);
    await become(underlined, "Tom, Mara, Mara");
  });

  it("follow the kinds of names of the project", async () => {
    await clear();
    await type("Harbormaster and Tom");
    await become(underlined, "Harbormaster, Tom");
    fs.appendFileSync(path.join(major, "../../../lexi.yaml"), "name_kinds:\n  - name: guild rank\n    use: in front\n    for: characters\n");
    await become(underlined, "Tom");
  });

  it("are listed in the details, and can become links", async () => {
    await clear();
    await type("Mara and Tom");
    await showPart("details");
    await become(() => listed("Mentioned in the text"), "Mara Voss, Tom Voss");
    await $('button[aria-label="Link to Tom Voss"]').click();
    await expectMarkdown("---\nlinks:\n  - to: \"[[Tom Voss]]\"\n---\n\nMara and Tom\n");
    await become(() => listed("Mentioned in the text"), "Mara Voss");
    await become(() => listed("Characters"), "Tom Voss");
  });

  it("can be switched off for a name in the form of its entry", async () => {
    // Once it is saved, so that the other text comes in.
    const start = path.join(book, "start.md");
    await browser.waitUntil(() => fs.readFileSync(start, "utf8").includes("[[Tom Voss]]"));
    fs.writeFileSync(start, "Mara Voss, Mara\n");
    await become(underlined, "Mara Voss, Mara");
    await editor().click();
    await press(Key.Home, { ctrl: true });
    await press(Key.Enter, { alt: true });
    await become(row, "[start] [Mara Voss]");
    await $('//*[@role="tab"][contains(., "Mara Voss")]').click();
    await become(() => browser.execute(() => document.querySelector(".details .names input")?.value ?? null), "Mara");
    await become(() => listed("Mentioned in"), "start");
    await $('button[aria-label="Underline Mara in texts"]').click();
    await browser.waitUntil(() => /name: Mara\n\s+kind: given name\n\s+underline: false/.test(fs.readFileSync(path.join(major, "Mara Voss.md"), "utf8")));
    await become(underlined, "Mara Voss");
  });

  // The last one: after a right click the driver keeps the button down.
  it("are gone through with a right click on the name in the details", async () => {
    const start = path.join(book, "start.md");
    await item("start").click();
    await become(row, "[start] [Mara Voss]");
    fs.writeFileSync(start, "Tom saw Mara Voss.\n\nThe keeper saw Tom.\n\nTom slept.\n");
    await become(() => listed("Mentioned in the text"), "Mara Voss, Tom Voss");
    /** What is selected in which paragraph, and what the details say. */
    const shown = () =>
      browser.execute(() => {
        const { startContainer } = getSelection().getRangeAt(0);
        const block = startContainer.parentElement.closest("[data-block-id]");
        const note = document.querySelector('.details ul[aria-label="Mentioned in the text"] .note')?.textContent;
        return `${getSelection()} in “${block?.textContent}”, ${note}`;
      });
    const places = ["Tom in “Tom saw Mara Voss.”, 1 of 3", "Tom in “The keeper saw Tom.”, 2 of 3", "Tom in “Tom slept.”, 3 of 3"];
    let first = -1;
    await $('.details ul[aria-label="Mentioned in the text"]').$("button=Tom Voss").click({ button: "right" });
    // It begins where the caret was.
    await become(async () => ((first = places.indexOf(await shown())) >= 0 ? "found" : await shown()), "found");
    for (let i = 1; i <= 3; i++) {
      await browser.execute(() => {
        const names = document.querySelectorAll('.details ul[aria-label="Mentioned in the text"] .name');
        names[1].dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true }));
      });
      await become(shown, places[(first + i) % 3]);
    }
    await become(row, "[start] [Mara Voss]");
    expect(await $("[role=menu]").isDisplayed()).toBe(false);
  });
});
