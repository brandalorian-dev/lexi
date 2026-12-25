// The style of a file and the zoom (M2_PLAN section 3.5, ADR-0012).

import { browser, expect, $ } from "@wdio/globals";
import { editor, emptyDocument, expectMarkdown, focused, Key, press, type } from "../helpers.js";

const field = (name) => $(`#style-${name}`);

/** Sets a field of the style panel as typing in it and leaving it would. */
async function fill(selector, value) {
  await browser.execute(
    (selector, value) => {
      const field = document.querySelector(selector);
      field.focus();
      field.value = value;
      field.dispatchEvent(new Event("change", { bubbles: true }));
    },
    selector,
    value,
  );
}

/** The computed first-line indent, size, line height and space after of each block, in px. */
const layout = () =>
  browser.execute(() =>
    Array.from(document.querySelectorAll('.current .editor > *'), (el) => {
      const style = getComputedStyle(el);
      const px = (name) => Math.round(parseFloat(style[name]) * 10) / 10;
      return [px("textIndent"), px("fontSize"), px("lineHeight"), px("marginBottom")];
    }),
  );

const caret = () =>
  browser.execute(() => {
    const box = document.querySelector(".current .caret").getBoundingClientRect();
    const page = document.querySelector('.current .editor').getBoundingClientRect();
    const padding = parseFloat(getComputedStyle(document.querySelector('.current .editor')).paddingLeft);
    // From where the lines start.
    return { left: Math.round(box.left - page.left - padding), top: Math.round(box.top), height: Math.round(box.height) };
  });

/** The block at the top of the view, and how much of it is above. */
const top = () =>
  browser.execute(() => {
    const y = document.querySelector(".current .desk").getBoundingClientRect().top;
    const blocks = [...document.querySelectorAll('.current .editor > *')];
    const at = blocks.findIndex((b) => b.getBoundingClientRect().bottom > y);
    const box = blocks[at].getBoundingClientRect();
    return at + (y - box.top) / box.height;
  });

/** What has the focus: the field's id, or the label. */
const focusedField = async () => (await browser.execute(() => document.activeElement?.id)) || (await focused());

describe("Style", () => {
  beforeEach(async () => {
    await emptyDocument();
    await fill('[aria-label="Unit of length"]', "in");
    await editor().click();
  });

  it("indents paragraphs, except a new start and centred text", async () => {
    await type("a");
    await press(Key.Enter);
    // An empty paragraph has its caret at the indent: 0.2in is 19.2px.
    expect((await caret()).left).toBe(19);
    await type("b");
    await press(Key.Enter, { ctrl: true });
    await type("c");
    await press(Key.Enter);
    await type("d");
    await press("e", { ctrl: true });
    const blocks = await layout();
    expect(blocks.map(([indent]) => indent).filter((_, i) => i !== 2)).toEqual([0, 19.2, 0, 0]);
    // 12pt with 1.25 line spacing, and no space between paragraphs.
    expect(blocks[1]).toEqual([19.2, 16, 24, 0]);
    // Nothing is written for the defaults.
    await expectMarkdown("a\n\nb\n\n***\n\nc\n\n<!-- center -->\nd\n");
  });

  it("changes the style from the panel, writes it to the header and undoes it", async () => {
    await type("a");
    await press(Key.Enter);
    await type("b");
    await fill("#style-size", "15");
    await fill("#style-line-spacing", "2");
    await fill("#style-paragraph-spacing", "6");
    await fill('[aria-label="Unit of length"]', "cm");
    await expect(field("indent")).toHaveValue("0.51");
    await fill("#style-indent", "1");
    await fill("#style-font", "Gelasio");
    await expectMarkdown(
      "---\nstyle:\n  font: Gelasio\n  size: 15pt\n  indent: 1cm\n  line-spacing: 2\n  paragraph-spacing: 6pt\n---\n\na\n\nb\n",
    );
    expect((await layout())[1]).toEqual([37.8, 20, 48, 8]);
    // Changing the unit shown leaves the file alone.
    await fill('[aria-label="Unit of length"]', "in");
    await expect(field("indent")).toHaveValue("0.39");
    await expectMarkdown(/indent: 1cm/);

    await editor().click();
    await press("z", { ctrl: true, times: 5 });
    await expectMarkdown("a\n\nb\n");
    await expect(field("size")).toHaveValue("12");
    await press("y", { ctrl: true });
    await expectMarkdown("---\nstyle:\n  size: 15pt\n---\n\na\n\nb\n");
    await $("button=Use the defaults").click();
    await expectMarkdown("a\n\nb\n");
  });

  it("takes a value typed with real keys, and refuses one out of range", async () => {
    await field("size").click();
    await press("a", { ctrl: true });
    await type("20");
    await press(Key.Enter);
    await expectMarkdown("---\nstyle:\n  size: 20pt\n---\n");
    await fill("#style-size", "500");
    await expect(field("size")).toHaveValue("20");
    await expect($(".messages .error")).toBeExisting();
    await expectMarkdown("---\nstyle:\n  size: 20pt\n---\n");
  });

  it("keeps the rest of the header", async () => {
    await $("button=Sample").click();
    await fill("#style-size", "14");
    await expectMarkdown(/^---\ntitle: The lighthouse keeper's daughter\nstyle:\n {2}size: 14pt\n---\n\n# The/);
  });

  it("has the bundled font and the system's fonts", async () => {
    await fill("#style-font", "Gelasio");
    await type("a");
    await browser.waitUntil(() =>
      browser.execute(() => [...document.fonts].some((f) => f.family.includes("Gelasio") && f.status === "loaded")),
    );
    await browser.waitUntil(() =>
      browser.execute(() => document.querySelectorAll("#style-font option").length > 3),
    );
  });

  it("zooms the page and the caret without changing the file", async () => {
    await type("a");
    const [[, size]] = await layout();
    const before = await caret();
    await press("=", { ctrl: true, times: 4 });
    expect((await layout())[0][1]).toBe(size * 1.75);
    const after = await caret();
    expect(after.height / before.height).toBeGreaterThan(1.6);
    expect(after.left).toBeGreaterThan(before.left * 1.5);
    await press("-", { ctrl: true });
    expect((await layout())[0][1]).toBe(size * 1.5);
    await press("0", { ctrl: true });
    expect((await layout())[0][1]).toBe(size);
    await expectMarkdown("a\n");
  });

  it("keeps the focus in the panel, with real keys", async () => {
    await type("a");
    await field("size").click();
    await press(Key.ArrowUp, { times: 2 });
    expect(await focusedField()).toBe("style-size");
    await expect(field("size")).toHaveValue("14");
    // Undo reaches the document from a field whose value is taken, and leaves the focus.
    await press("z", { ctrl: true });
    await expect(field("size")).toHaveValue("13");
    expect(await focusedField()).toBe("style-size");
    await press("a", { ctrl: true });
    await type("20");
    await press(Key.Tab);
    expect(await focusedField()).toBe("style-indent");
    await expectMarkdown("---\nstyle:\n  size: 20pt\n---\n\na\n");
  });

  it("undoes the defaults and a font from anywhere", async () => {
    await type("a");
    await fill("#style-size", "20");
    await $("button=Use the defaults").click();
    await expectMarkdown("a\n");
    expect(await focusedField()).toBe("Document");
    await press("z", { ctrl: true });
    await expectMarkdown("---\nstyle:\n  size: 20pt\n---\n\na\n");
    await fill("#style-font", "Gelasio");
    await type("b");
    await expectMarkdown("---\nstyle:\n  font: Gelasio\n  size: 20pt\n---\n\nab\n");
  });

  it("does not give a value still being typed to the next document", async () => {
    await field("size").click();
    await press("a", { ctrl: true });
    await type("20");
    await press("n", { ctrl: true });
    await expectMarkdown("");
    await expect(field("size")).toHaveValue("12");
    // It is a change to the text that was open.
    await press(Key.Tab, { ctrl: true });
    await expectMarkdown(/size: 20pt/);
    await expect(field("size")).toHaveValue("20");
    await press(Key.Tab, { ctrl: true });
    await expectMarkdown("");
    await editor().click();
    await type("b");
    await expectMarkdown("b\n");
  });

  it("gives the lines the room of the margins when the page fills the pane", async () => {
    const width = () =>
      browser.execute(() => {
        const page = document.querySelector('.current .editor');
        const style = getComputedStyle(page);
        return page.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
      });
    const before = await width();
    await press("=", { ctrl: true, times: 5 });
    expect(await width()).toBeGreaterThanOrEqual(before);
    await press("0", { ctrl: true });
  });

  it("keeps the whole caret in view when zooming at the start of a text", async () => {
    await $("button=Sample").click();
    await editor().click();
    await press("=", { ctrl: true, times: 5 });
    const { top, height } = await caret();
    const bottom = await browser.execute(() => document.querySelector("main").getBoundingClientRect().bottom);
    expect(top + height).toBeLessThanOrEqual(bottom + 1);
    await press("0", { ctrl: true });
  });

  it("keeps the reader's place when the size or the zoom changes", async () => {
    await $("button=50,000 words").click();
    await browser.execute(() => {
      const pane = document.querySelector(".current .desk");
      pane.scrollTop = pane.scrollHeight / 2;
    });
    await editor().click();
    const before = await caret();
    await press("=", { ctrl: true, times: 3 });
    expect(Math.abs((await caret()).top - before.top)).toBeLessThan(4);
    await press("0", { ctrl: true });
    expect(Math.abs((await caret()).top - before.top)).toBeLessThan(4);

    // With the focus in the panel there is no caret to go by.
    const place = await top();
    expect(place).toBeGreaterThan(10);
    await fill("#style-size", "18");
    expect(Math.abs((await top()) - place)).toBeLessThan(0.1);
  });

  it("does not move the page on a resize after a paragraph became shorter", async () => {
    await $("button=50,000 words").click();
    const scrolled = () => browser.execute(() => document.querySelector(".current .desk").scrollTop);
    // The top of the window cuts a paragraph of several lines in the middle.
    const at = await browser.execute(() => {
      const pane = document.querySelector(".current .desk");
      const blocks = [...document.querySelectorAll('.current .editor > p')];
      const block = blocks.slice(blocks.length / 2).find((b) => b.clientHeight > 100);
      const top = pane.getBoundingClientRect().top;
      pane.scrollTop += block.getBoundingClientRect().top + block.clientHeight / 2 - top;
      const box = block.getBoundingClientRect();
      return { x: Math.round(box.left + box.width / 2), y: Math.round(top + 30) };
    });
    await browser.pause(200);
    await browser.action("pointer").move(at).down().up().perform();
    await press(Key.Enter);
    await browser.pause(200);
    const before = await scrolled();
    expect(before).toBeGreaterThan(1000);
    await browser.execute(() => window.dispatchEvent(new Event("resize")));
    await browser.pause(200);
    expect(Math.abs((await scrolled()) - before)).toBeLessThan(2);
  });

  it("keeps the reader's place when the panes go and in focus mode", async () => {
    await $("button=50,000 words").click();
    // So large that the lines change with the width of the page.
    await press("=", { ctrl: true, times: 7 });
    await browser.execute(() => {
      const pane = document.querySelector(".current .desk");
      pane.scrollTop = pane.scrollHeight / 2;
      document.querySelector("#style-size").focus();
    });
    const place = await top();
    const width = () => browser.execute(() => document.querySelector('.current .editor').clientWidth);
    const narrow = await width();
    for (const key of [Key.F8, Key.F11, Key.Escape, Key.F8]) {
      await press(key);
      // The window can take a while to fill the screen.
      await browser.pause(500);
      expect(Math.abs((await top()) - place)).toBeLessThan(0.1);
      if (key === Key.F11) expect(await width()).toBeGreaterThan(narrow);
    }
    await press("0", { ctrl: true });
  });
});
