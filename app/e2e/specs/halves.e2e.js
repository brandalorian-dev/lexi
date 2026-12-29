// Which half of a split window is used, and where the focus, the caret and the place are when
// the user goes from one to the other (M3_PLAN section 3.9). Lexi starts with a project.

import fs from "node:fs";
import path from "node:path";
import { browser, expect, $ } from "@wdio/globals";
import { become, book, choice, item } from "../explorer.js";
import { Key, press, showPart, type } from "../helpers.js";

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
/** The half whose page has the focus. */
const focusedPage = () =>
  browser.execute(() => {
    const e = document.activeElement;
    return e?.matches(".editor") ? e.closest("[data-half]").dataset.half : null;
  });
/** Undoes everything in the used half, so that the next test starts with its first text. */
async function undoAll(half, first) {
  await page(half).click();
  await browser.waitUntil(async () => {
    if ((await text(half)) === first) return true;
    await press("z", { ctrl: true });
    return false;
  });
}

before(() => showPart("style"));

describe("The two halves", () => {
  before(async () => {
    const lines = Array.from({ length: 100 }, (_, i) => `Line ${i} ${"has many words ".repeat(60)}`);
    fs.writeFileSync(path.join(book, "calm.md"), `${lines.join("\n\n")}\n`);
    await item("start").waitForDisplayed({ timeout: 30_000 });
    await item("start").doubleClick();
    await become(rows, ">[start]");
    await item("storm").doubleClick();
    await become(rows, ">start [storm]");
    await press(Key.F4);
    await become(rows, "[start] | >[storm]");
  });

  for (const [how, go] of [
    ["the page", () => page(1).click()],
    ["a tab", () => tab("storm").click()],
  ]) {
    it(`stay as clicked when a composition ends after a click on ${how}`, async () => {
      await page(0).click();
      await press(Key.End);
      // As an input method writes, which the click elsewhere ends.
      await browser.execute(() => {
        const host = document.querySelector('[data-half="0"] .editor');
        host.dispatchEvent(new CompositionEvent("compositionstart", { data: "", bubbles: true }));
        host.querySelector(".block").append(document.createTextNode("日本"));
        host.addEventListener(
          "blur",
          () => host.dispatchEvent(new CompositionEvent("compositionend", { data: "日本", bubbles: true })),
          { once: true },
        );
      });
      await go();
      await browser.pause(300);
      await become(rows, "[start] | >[storm]");
      await become(focusedPage, "1");
      await press(Key.End);
      await type("x");
      await become(() => text(1), "This is storm.x");
      expect(await text(0)).toBe("This is start.日本");
      await undoAll(1, "This is storm.");
      await undoAll(0, "This is start.");
    });
  }

  it("get a paste where it was asked for", async () => {
    await page(0).click();
    await press("a", { ctrl: true });
    await press("c", { ctrl: true });
    await press(Key.End);
    // The click into the other page comes while the clipboard is still being read.
    await browser.execute(() => {
      const [left, right] = document.querySelectorAll(".editor");
      const keys = { key: "V", code: "KeyV", ctrlKey: true, shiftKey: true, bubbles: true, cancelable: true };
      left.dispatchEvent(new KeyboardEvent("keydown", keys));
      right.focus();
    });
    await become(() => text(0), "This is start.This is start.");
    expect(await text(1)).toBe("This is storm.");
    expect(await focusedPage()).toBe("1");
    await undoAll(0, "This is start.");
  });

  it("keep the caret of a page when the keyboard comes back to it over a field", async () => {
    await page(0).click();
    await press(Key.Home);
    await press(Key.ArrowRight, { times: 4 });
    await $("#style-size").click();
    await page(1).click();
    await become(focusedPage, "1");
    // Over the information pane to the Explorer, and from there with Tab.
    await press(Key.F6, { times: 2 });
    for (let i = 0; i < 12 && (await focusedPage()) !== "0"; i++) await press(Key.Tab);
    expect(await focusedPage()).toBe("0");
    await type("x");
    await become(() => text(0), "Thisx is start.");
    await undoAll(0, "This is start.");
  });

  it("keep the place in a long text when the used one changes in focus mode", async () => {
    // A text without a file on the right, which closing the window asks about.
    await page(1).click();
    await $("button=Empty").click();
    await become(rows, "[start] | >storm [Untitled]");
    await type("new");
    await page(0).click();
    await item("calm").click();
    await become(rows, ">start [calm] | storm [Untitled]");
    await press(Key.F11);
    await browser.waitUntil(() => browser.execute(() => document.querySelector("[data-tab-row]") === null));
    await browser.execute(() => (document.querySelector(".current .desk").scrollTop = 12_000));
    /** The first line in view on the left. */
    const line = () =>
      browser.execute(() => {
        const { top } = document.querySelector('[data-half="0"] .desk').getBoundingClientRect();
        const blocks = Array.from(document.querySelectorAll('[data-half="0"] .block'));
        return blocks.findIndex((b) => b.getBoundingClientRect().bottom > top);
      });
    await browser.pause(300);
    const before = await line();
    expect(before).toBeGreaterThan(10);
    // The driver cannot close the window and go on. This is what the system's button sends.
    await browser.execute(() => {
      const target = { kind: "Window", label: "main" };
      void window.__TAURI_INTERNALS__.invoke("plugin:event|emit_to", { target, event: "tauri://close-requested", payload: null });
    });
    await $("dialog[open]").$("button=Cancel").waitForClickable();
    await $("dialog[open]").$("button=Cancel").click();
    await become(focusedPage, "1");
    expect(Math.abs((await line()) - before)).toBeLessThanOrEqual(1);
    await press(Key.F11);
    await become(rows, "start [calm] | >storm [Untitled]");
    expect(Math.abs((await line()) - before)).toBeLessThanOrEqual(1);
    await press("w", { ctrl: true });
    await $("button=Don't save").click();
    await become(rows, "start [calm] | >[storm]");
    // Not with a click: the driver finds no place for one in a page this long.
    await press(Key.F6, { shift: true });
    await become(rows, ">start [calm] | [storm]");
    await press("w", { ctrl: true });
    await become(rows, ">[start] | [storm]");
  });

  it("come back with the one that was used", async () => {
    await page(1).click();
    await become(rows, "[start] | >[storm]");
    await $('button[aria-label="Project menu"]').click();
    await choice("Close project").click();
    await $("button.recent").waitForClickable();
    await $("button.recent").click();
    await become(rows, "[start] | >[storm]");
    await become(focusedPage, "1");
  });

  it("let a finger move a tab", async () => {
    await item("end").doubleClick();
    await become(rows, "[start] | >storm [end]");
    await browser.execute(() => {
      const tabs = document.querySelectorAll('[data-half="1"] [data-tab]');
      const [to, from] = Array.from(tabs, (t) => t.getBoundingClientRect());
      const send = (target, type, x) =>
        target.dispatchEvent(
          new PointerEvent(type, {
            pointerType: "touch",
            clientX: x,
            clientY: from.top + 10,
            button: type === "pointermove" ? -1 : 0,
            buttons: type === "pointerup" ? 0 : 1,
            bubbles: true,
          }),
        );
      send(tabs[1], "pointerdown", from.left + 20);
      for (const x of [from.left, to.left + 2]) send(tabs[1], "pointermove", x);
      send(tabs[1], "pointerup", to.left + 2);
    });
    await become(rows, "[start] | >[end] storm");
  });

  it("do not take the plain click that can follow a right one", async () => {
    await item("end").doubleClick();
    await become(async () => (await rows()).includes("[end]"), true);
    const before = await rows();
    for (const part of ["[role=tab]", ".close"]) {
      await browser.execute((part) => {
        const button = document.querySelector('[data-half="1"] [data-tab]:not(.active)').querySelector(part);
        button.dispatchEvent(new PointerEvent("pointerdown", { button: 2, buttons: 2, bubbles: true }));
        button.dispatchEvent(new MouseEvent("click", { detail: 1, bubbles: true, cancelable: true }));
      }, part);
      await browser.pause(300);
      expect(await rows()).toBe(before);
    }
  });

  it("do not change with a menu that is closed without a choice", async () => {
    await page(0).click();
    await press(Key.End);
    await type("a");
    await tab("storm").click({ button: "right" });
    await expect(choice("Close tab")).toBeDisplayed();
    await press(Key.Escape);
    await become(rows, ">[start] | [end] storm");
    expect(await focusedPage()).toBe("0");
    await type("b");
    await become(() => text(0), "This is start.ab");
    await press("z", { ctrl: true });
    await become(() => text(0), "This is start.");
    // Closing one there does not either.
    await tab("storm").click({ button: "right" });
    await choice("Close tab").click();
    await become(rows, ">[start] | [end]");
    expect(await focusedPage()).toBe("0");
  });
});
