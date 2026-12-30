// The panes, focus mode, the word count and the project's style (M3_PLAN section 3.8).
// Lexi starts with a project (wdio.conf.js).

import fs from "node:fs";
import path from "node:path";
import { browser, expect, $ } from "@wdio/globals";
import { become, field, item, root, row } from "../explorer.js";
import { editor, expectMarkdown, Key, press, showPart, type } from "../helpers.js";

const settings = path.join(root, "lexi.yaml");
const edge = (name) => $(`[role=separator][aria-label="Width of the ${name}"]`);
const words = () => browser.execute(() => document.querySelector(".words")?.textContent ?? null);
const pageSize = () => browser.execute(() => getComputedStyle(document.querySelector('.current .editor > *')).fontSize);
const width = (selector) => browser.execute((s) => Math.round(document.querySelector(s).getBoundingClientRect().width), selector);
const height = () => browser.execute(() => window.innerHeight);
const isFullscreen = () =>
  browser.execute(() => window.__TAURI_INTERNALS__.invoke("plugin:window|is_fullscreen", { label: "main" }));
/** Which part of the window has the focus. */
const pane = () =>
  browser.execute(() => {
    const at = document.activeElement?.closest(".explorer, .information, [aria-label=Document], [role=separator], [role=search]");
    return at ? (at.getAttribute("aria-label") ?? "") : null;
  });
/** What shows around the page. */
const chrome = () =>
  browser.execute(() =>
    [".header", ".tools", ".explorer", "[data-tab-row]", ".information", ".status-bar", "[role=separator]", "[role=search]"]
      .filter((s) => document.querySelector(s)?.getClientRects().length > 0)
      .join(" "),
  );
const ALL = ".header .tools .explorer [data-tab-row] .information .status-bar [role=separator]";

before(() => showPart("style"));

describe("The layout", () => {
  before(async () => {
    await item("start").waitForDisplayed({ timeout: 30_000 });
    await item("start").doubleClick();
    await become(row, "[start]");
    await editor().click();
  });

  after(() =>
    browser.execute(() => {
      for (const name of ["explorer", "information"]) localStorage.removeItem(`lexi.pane.${name}`);
    }),
  );

  it("counts the words of the file and of the selection", async () => {
    await become(words, "3 words");
    await press(Key.End);
    await type(" Don't count—well-known");
    await become(words, "6 words");
    await press(Key.ArrowLeft, { shift: true, ctrl: true });
    await browser.waitUntil(async () => / of 6 words$/.test(await words()));
    await press("a", { ctrl: true });
    await become(words, "6 of 6 words");
    await press(Key.End);
    await become(words, "6 words");
    // The curly apostrophe is a step of its own.
    await press("z", { ctrl: true, times: 3 });
    await expectMarkdown("This is start.\n");
    await become(words, "3 words");
  });

  it("goes from pane to pane with F6", async () => {
    await become(pane, "Document");
    await press(Key.F6);
    await become(pane, "Information");
    await press(Key.F6);
    await become(pane, "Project Explorer");
    await press(Key.F6);
    await become(pane, "Document");
    await press(Key.F6, { shift: true });
    await become(pane, "Project Explorer");
    // From the toolbar to the page.
    await press(Key.F10);
    await become(pane, null);
    await press(Key.F6);
    await become(pane, "Document");
    await type("x");
    await expectMarkdown(/x/);
    await press("z", { ctrl: true });
  });

  it("hides and shows the panes", async () => {
    await press(Key.F9);
    await become(chrome, ALL.replace(" .information", ""));
    await press(Key.F6);
    await become(pane, "Project Explorer");
    // What had the focus goes: the page has it now.
    await press(Key.F8);
    await become(pane, "Document");
    await become(chrome, ".header .tools [data-tab-row] .status-bar");
    // A new file asks for its name in the tree.
    await press("n", { ctrl: true });
    await expect(field()).toBeFocused();
    await press(Key.Escape);
    await become(chrome, ALL.replace(" .information", ""));
    await $('[aria-label="Show the information pane"]').click();
    await become(chrome, ALL);
    await expect($('[aria-label="Show the information pane"]')).toHaveAttribute("aria-pressed", "true");
  });

  it("shows the field for a name again when that is asked again", async () => {
    await press("n", { ctrl: true });
    await expect(field()).toBeFocused();
    // The field stays in the tree without the focus.
    await press(Key.F8);
    await become(pane, "Document");
    await press("n", { ctrl: true });
    await expect(field()).toBeFocused();
    await press(Key.F11);
    await become(chrome, "");
    await press("n", { ctrl: true });
    await expect(field()).toBeFocused();
    await become(chrome, ALL);
    await press(Key.Escape);
    // Hidden before focus mode began.
    await editor().click();
    await press(Key.F8);
    await press(Key.F11);
    await become(chrome, "");
    await press("n", { ctrl: true });
    await expect(field()).toBeFocused();
    await become(chrome, ALL);
    await press(Key.Escape);
  });

  it("gives the page the focus when an edge that had it goes", async () => {
    for (const [key, back] of [[Key.F8, Key.F8], [Key.F11, Key.F11]]) {
      await browser.execute((e) => e.focus(), await edge("Project Explorer"));
      await become(pane, "Width of the Project Explorer");
      await press(key);
      await become(pane, "Document");
      await press(back);
      await become(chrome, ALL);
    }
  });

  it("changes the width of a pane with the mouse and with the keys, and keeps it", async () => {
    const drag = async (name, by, end) => {
      let action = browser.action("pointer").move({ origin: await edge(name) }).down();
      for (let i = 1; i <= 4; i++) action = action.move({ origin: "pointer", x: by / 4, y: 0 }).pause(40);
      if (end) await end(action);
      else await action.up().perform();
    };
    // Lexi keeps the widths, also those of an earlier run that failed.
    for (const name of ["Project Explorer", "information pane"]) {
      await browser.execute((e) => e.focus(), await edge(name));
      await press(Key.Home);
    }
    expect(await width(".explorer")).toBe(160);
    await drag("Project Explorer", 140);
    expect(await width(".explorer")).toBe(300);
    await drag("information pane", -160);
    expect(await width(".information")).toBe(320);
    // Escape puts it back.
    await drag("information pane", -40, (action) => action.perform(true));
    await browser.action("key").down(Key.Escape).up(Key.Escape).perform(true);
    await browser.action("pointer").up().perform();
    expect(await width(".information")).toBe(320);

    await browser.execute(() => document.querySelector('[role=separator]').focus());
    await press(Key.ArrowLeft, { times: 2 });
    expect(await width(".explorer")).toBe(268);
    await press(Key.Home);
    expect(await width(".explorer")).toBe(160);
    await press(Key.ArrowLeft);
    expect(await width(".explorer")).toBe(160);
    await expect(edge("Project Explorer")).toHaveAttribute("aria-valuenow", "160");
    await press(Key.ArrowRight);
    const kept = await browser.execute(() => [localStorage.getItem("lexi.pane.explorer"), localStorage.getItem("lexi.pane.information")]);
    expect(kept).toEqual(["176", "320"]);
  });

  it("shows only the page in focus mode", async () => {
    await editor().click();
    await press(Key.End);
    const before = await height();
    await press(Key.F11);
    await become(chrome, "");
    await become(pane, "Document");
    await browser.waitUntil(isFullscreen);
    // Without a window manager, as in CI on Linux, the window keeps its size.
    if (process.platform === "win32") await browser.waitUntil(async () => (await height()) > before);
    await type(" ");
    await press("b", { ctrl: true });
    await type("Bold");
    await expectMarkdown("This is start. **Bold**\n");

    // Escape closes the find bar first.
    await press("f", { ctrl: true });
    await become(chrome, "[role=search]");
    await press(Key.Escape);
    await become(chrome, "");
    // There is no toolbar and no pane to go to.
    for (const key of [Key.F10, Key.F6, Key.F8]) await press(key);
    await become(pane, "Document");
    await press(Key.Escape);
    await become(chrome, ALL);
    await browser.waitUntil(async () => !(await isFullscreen()) && (await height()) === before);
    await become(pane, "Document");

    await press(Key.F11);
    await become(chrome, "");
    await press(Key.F11);
    await become(chrome, ALL);
  });

  it("ends focus mode for a new name and with the last tab", async () => {
    await press(Key.F11);
    await press("n", { ctrl: true });
    await expect(field()).toBeFocused();
    await become(chrome, ALL);
    await press(Key.Escape);
    await editor().click();
    await press(Key.F11);
    await become(chrome, "");
    await press("w", { ctrl: true });
    await become(row, "");
    await browser.waitUntil(async () => (await chrome()).includes(".header"));
    await expect($('[aria-label^="Focus mode"]')).toBeDisabled();
  });

  it("gives the whole project a style, which a file can have otherwise", async () => {
    // No file is open.
    await $("label=Whole project").click();
    await expect($("#style-size")).toHaveValue("12");
    await $("#style-size").click();
    await press("a", { ctrl: true });
    await type("15");
    await press(Key.Enter);
    await browser.waitUntil(() => fs.readFileSync(settings, "utf8") === "format: 1\nname: My Saga\nstyle:\n  size: 15pt\n");

    await item("storm").doubleClick();
    await become(row, "[storm]");
    await become(pageSize, "20px");
    await expectMarkdown("This is storm.\n");
    await $("label=This file").click();
    await expect($("#style-size")).toHaveValue("15");
    await expect($("button=Use the project's style")).toBeDisabled();
    // Lexi's own size is a choice here.
    await $("#style-size").click();
    await press("a", { ctrl: true });
    await type("12");
    await press(Key.Enter);
    await expectMarkdown("---\nstyle:\n  size: 12pt\n---\n\nThis is storm.\n");
    await become(pageSize, "16px");

    // Changed for all by another program: this file keeps its own.
    fs.writeFileSync(settings, "format: 1\nname: My Saga\nstyle:\n  size: 18pt\n");
    await $("label=Whole project").click();
    await expect($("#style-size")).toHaveValue("18");
    await become(pageSize, "16px");
    await $("label=This file").click();
    await $("button=Use the project's style").click();
    await expectMarkdown("This is storm.\n");
    await become(pageSize, "24px");

    await $("label=Whole project").click();
    await $("#style-size").click();
    await press("a", { ctrl: true });
    await type("500");
    await press(Key.Enter);
    await expect($(".messages .error")).toHaveText(expect.stringContaining("could not be changed"));
    await expect($("#style-size")).toHaveValue("18");
    await $("button=Use the defaults").click();
    await browser.waitUntil(() => fs.readFileSync(settings, "utf8") === "format: 1\nname: My Saga\n");
    await browser.waitUntil(async () => (await pageSize()) === "16px");
  });

  it("scrolls the page and the panes with the mouse wheel", async () => {
    await editor().click();
    await press(Key.End, { ctrl: true });
    await press(Key.Enter, { times: 60 });
    await press(Key.Home, { ctrl: true });
    // Something to scroll in the pane, whatever the size of the window.
    await browser.execute(() => {
      const filler = Object.assign(document.createElement("div"), { id: "filler" });
      filler.style.height = "3000px";
      document.querySelector(".information").append(filler);
    });
    for (const part of [".current .desk", ".information"]) {
      const top = () => browser.execute((s) => document.querySelector(s).scrollTop, part);
      const { x, y } = await browser.execute((s) => {
        const box = document.querySelector(s).getBoundingClientRect();
        return { x: Math.round(box.x + box.width / 2), y: Math.round(box.y + box.height / 2) };
      }, part);
      const wheel = (deltaY) => browser.action("wheel").scroll({ x, y, deltaX: 0, deltaY, duration: 0 }).perform();
      await browser.execute((s) => (document.querySelector(s).scrollTop = 0), part);
      await wheel(200);
      await browser.waitUntil(async () => (await top()) > 0, { timeoutMsg: `the wheel did not scroll ${part}` });
      await wheel(-400);
      await become(top, 0);
    }
    await browser.execute(() => document.querySelector("#filler").remove());
  });

  it("says which version it is, with the licenses of what is in it", async () => {
    const { version } = JSON.parse(fs.readFileSync(new URL("../../package.json", import.meta.url), "utf8"));
    await editor().click();
    await $(".about:not(.settings)").click();
    const about = $("dialog[aria-labelledby=about-title]");
    await expect(about).toBeDisplayed();
    await expect($("#about-title")).toHaveText(`Lexi ${version}`);
    await about.$("summary").click();
    await about.$("pre").waitForExist();
    const notices = await browser.execute(() => document.querySelector("dialog pre").textContent);
    // The interface, the shell, the engine, the standard library and the font.
    for (const name of ["svelte ", "tauri ", "pulldown-cmark ", "Rust standard library ", "Gelasio "]) {
      expect(notices).toContain(`\n${name}`);
    }
    await press(Key.Escape);
    await expect(about).not.toBeDisplayed();
    await type("Back.");
    await expectMarkdown(/Back\./);
  });
});
