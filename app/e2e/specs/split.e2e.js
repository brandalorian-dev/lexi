// The split view: two halves with tabs of their own (M3_PLAN section 3.9). Lexi starts with a
// project (wdio.conf.js).

import fs from "node:fs";
import path from "node:path";
import { browser, expect, $ } from "@wdio/globals";
import { become, book, choice, item } from "../explorer.js";
import { editor, expectMarkdown, Key, press, showPart, type } from "../helpers.js";

const onDisk = (name) => fs.readFileSync(path.join(book, `${name}.md`), "utf8");
/** The names in both rows, the shown ones in brackets, with a > at the half that is used. */
const rows = () =>
  browser.execute(() =>
    Array.from(document.querySelectorAll("[data-half]"))
      .filter((half) => half.getClientRects().length > 0)
      .map((half) => {
        const names = Array.from(half.querySelectorAll("[role=tab]"), (t) => {
          const name = t.lastChild?.textContent?.trim() ?? "";
          return t.getAttribute("aria-selected") === "true" ? `[${name}]` : name;
        });
        return (half.classList.contains("current") ? ">" : "") + names.join(" ");
      })
      .join(" | "),
  );
const page = (half) => $(`[data-half="${half}"] .editor`);
const text = (half) => browser.execute((h) => document.querySelector(`[data-half="${h}"] .editor`).textContent, half);
const tab = (name) => $(`[data-tab]*=${name}`);
const carets = () =>
  browser.execute(() =>
    Array.from(document.querySelectorAll(".caret"))
      .filter((c) => c.getClientRects().length > 0)
      .map((c) => c.closest("[data-half]").dataset.half)
      .join(),
  );
const width = (half) => browser.execute((h) => document.querySelector(`[data-half="${h}"]`).getBoundingClientRect().width, half);
/** Drags a tab to a point given as parts of the width and height of the room for the pages. */
async function dragTab(name, x, y) {
  const from = await browser.execute((e) => {
    const box = e.getBoundingClientRect();
    return { x: Math.round(box.left + 20), y: Math.round(box.top + 10) };
  }, await tab(name));
  const to = await browser.execute(
    (x, y) => {
      const box = document.querySelector("main").getBoundingClientRect();
      return { x: Math.round(box.left + box.width * x), y: Math.round(box.top + box.height * y) };
    },
    x,
    y,
  );
  await browser
    .action("pointer")
    .move(from)
    .down()
    .move({ x: from.x + 10, y: from.y + 5, duration: 50 })
    .move({ ...to, duration: 100 })
    .pause(100)
    .up()
    .perform();
}

before(() => showPart("style"));

describe("The split view", () => {
  before(async () => {
    await item("start").waitForDisplayed({ timeout: 30_000 });
    await item("start").doubleClick();
    await become(rows, ">[start]");
  });

  it("opens with a tab that is dragged to the right", async () => {
    await item("storm").doubleClick();
    await become(rows, ">start [storm]");
    await editor().click();
    await press(Key.End);
    await type(" Wind.");
    await dragTab("storm", 0.8, 0.6);
    await become(rows, "[start] | >[storm]");
    // The focus, the caret and undo came along.
    await type("!");
    await expectMarkdown("This is storm. Wind.!\n");
    await become(carets, "1");
    await press("z", { ctrl: true });
    await press("z", { ctrl: true });
    await expectMarkdown("This is storm.\n");
    expect(Math.abs((await width(0)) - (await width(1)))).toBeLessThan(10);
  });

  it("uses the half that has the focus", async () => {
    await page(0).click();
    await become(rows, ">[start] | [storm]");
    await become(carets, "0");
    await press(Key.End);
    await type(" Left.");
    await expectMarkdown("This is start. Left.\n");
    await expect($(".path")).toHaveAttribute("title", expect.stringContaining("start.md"));
    await become(() => browser.execute(() => document.querySelector(".words").textContent), "4 words");
    // The keyboard goes from the left one to the right one, with the caret where it was.
    await press(Key.F6);
    await become(rows, "[start] | >[storm]");
    await press(Key.End);
    await press(Key.F6, { shift: true });
    await type("x");
    await press(Key.F6);
    await type(" Right.");
    await expectMarkdown("This is storm. Right.\n");
    expect(await text(0)).toBe("This is start. Left.x");
    // Both are saved.
    await browser.waitUntil(() => onDisk("start") === "This is start. Left.x\n" && onDisk("storm") === "This is storm. Right.\n", {
      timeout: 10_000,
    });
    // The toolbar is about the half that is used, and leaves the focus there.
    await press("a", { ctrl: true });
    await $("button[aria-label=Bold]").click();
    await expectMarkdown("**This is storm. Right.**\n");
    expect(await text(0)).toBe("This is start. Left.x");
    await press("z", { ctrl: true });
  });

  it("finds in the half that is used", async () => {
    await press("f", { ctrl: true });
    await type("this");
    const message = () => browser.execute(() => document.querySelector("[role=search] [role=status]").textContent);
    await become(message, "1 of 1");
    /** The halves with marks in them. */
    const marked = () =>
      browser.execute(() => {
        const ranges = [...CSS.highlights.values()].flatMap((h) => [...h]);
        return [...new Set(ranges.map((r) => r.startContainer.parentElement.closest("[data-half]").dataset.half))].join();
      });
    await become(marked, "1");
    await page(0).click();
    await become(marked, "0");
    await press(Key.Escape);
    await become(marked, "");
    await expect($("[role=search]")).not.toBeExisting();
    await become(rows, ">[start] | [storm]");
  });

  it("gives a value typed in the style panel to the file it is about", async () => {
    await $("#style-size").click();
    await press("a", { ctrl: true });
    await type("20");
    await page(1).click();
    await become(rows, "[start] | >[storm]");
    await expectMarkdown("This is storm. Right.\n");
    await expect($("#style-size")).toHaveValue("12");
    await page(0).click();
    await expectMarkdown(/size: 20pt/);
    await press("z", { ctrl: true });
    await expectMarkdown("This is start. Left.x\n");
  });

  it("opens files of the Explorer in the half that is used, or in the other one", async () => {
    await item("storm").doubleClick();
    // It has a tab already.
    await become(rows, "[start] | >[storm]");
    await item("calm").click();
    await become(rows, "[start] | >storm [calm]");
    await item("end").click({ button: "right" });
    await choice("Open in the other half").click();
    await become(rows, ">start [end] | storm [calm]");
    await expectMarkdown("This is end.\n");
  });

  it("changes how the halves share the room, and keeps the place in focus mode", async () => {
    const edge = $('[aria-label="Width of the left half"]');
    await browser.execute((e) => e.focus(), await edge);
    const before = await width(0);
    await press(Key.ArrowLeft, { times: 4 });
    // Four steps of 16 pixels, each rounded.
    expect(Math.abs(before - (await width(0)) - 64)).toBeLessThan(4);
    await browser.execute(() => localStorage.removeItem("lexi.split"));
    await page(0).click();
    await press(Key.F11);
    // Only the used half.
    const shown = () =>
      browser.execute(() =>
        Array.from(document.querySelectorAll(".editor"))
          .filter((e) => e.getClientRects().length > 0 && getComputedStyle(e).visibility === "visible")
          .map((e) => e.closest("[data-half]").dataset.half)
          .join(),
      );
    await become(shown, "0");
    await press(Key.Escape);
    await become(shown, "0,1");
    await become(rows, ">start [end] | storm [calm]");
  });

  it("follows a rename and a deleted file in the half that is not used", async () => {
    fs.renameSync(path.join(book, "calm.md"), path.join(book, "quiet.md"));
    await become(rows, ">start [end] | storm [quiet]");
    fs.writeFileSync(path.join(book, "quiet.md"), "Theirs.\n");
    await become(() => text(1), "Theirs.");
    await become(rows, ">start [end] | storm [quiet]");
  });

  it("is one page again when a half has no tabs", async () => {
    await press("w", { ctrl: true });
    await become(rows, ">[start] | storm [quiet]");
    await press("w", { ctrl: true });
    await become(rows, ">storm [quiet]");
    await type("x");
    await expectMarkdown(/x/);
    await press("z", { ctrl: true });
    // With the keyboard, there and back.
    await press(Key.F4);
    await become(rows, "[storm] | >[quiet]");
    await press(Key.F4);
    await become(rows, ">storm [quiet]");
    await type("y");
    await expectMarkdown(/y/);
    await press("z", { ctrl: true });
    // Alone it has nowhere to go.
    await press("w", { ctrl: true });
    await become(rows, ">[storm]");
    await press(Key.F4);
    await dragTab("storm", 0.8, 0.6);
    await browser.pause(200);
    await become(rows, ">[storm]");
  });

  it("moves a tab from its menu", async () => {
    await item("end").doubleClick();
    await become(rows, ">storm [end]");
    await tab("storm").click({ button: "right" });
    await choice("Move to the other half").click();
    await become(rows, "[end] | >[storm]");
    await expectMarkdown("This is storm. Right.\n");
  });

  it("comes back after Lexi was ended", async () => {
    await page(0).click();
    await become(rows, ">[end] | [storm]");
    await press(Key.Home);
    await press(Key.ArrowRight, { times: 4 });
    // What is open is kept a moment after a change.
    await browser.pause(1_500);
    await browser.reloadSession();
    await item("start").waitForDisplayed({ timeout: 30_000 });
    await become(rows, ">[end] | [storm]");
    expect(await text(0)).toBe("This is end.");
    expect(await text(1)).toBe("This is storm. Right.");
    await become(carets, "0");
    await type("x");
    await expectMarkdown("Thisx is end.\n");
  });
});
