// The style of a file and the zoom (M2_PLAN section 3.5, ADR-0012).

import { browser, expect, $ } from "@wdio/globals";
import { editor, emptyDocument, expectMarkdown, focused, Key, press, showPart, type } from "../helpers.js";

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

/** Chooses what the style panel is about. */
const scope = (label) => $(`label=${label}`).click();

/** How far a block's text is set in from the left and the right, in px. */
const sides = (index) =>
  browser.execute((index) => {
    const style = getComputedStyle(document.querySelectorAll(".current .editor > *")[index]);
    return [parseFloat(style.paddingLeft), parseFloat(style.paddingRight)];
  }, index);

/** What has the focus: the field's id, or the label. */
const focusedField = async () => (await browser.execute(() => document.activeElement?.id)) || (await focused());

before(() => showPart("style"));

describe("Style", () => {
  beforeEach(async () => {
    await emptyDocument();
    await scope("This file");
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

  it("gives the selected paragraphs indents and spacing of their own", async () => {
    await type("a");
    await press(Key.Enter);
    await type("b");
    await press(Key.Enter);
    await type("c");
    await press(Key.ArrowUp, { shift: true });
    await scope("Selected paragraphs");
    await fill("#style-left-indent", "0.5");
    await fill("#style-right-indent", "1");
    await fill("#style-indent", "-0.25");
    await fill("#style-line-spacing", "1");
    await fill("#style-paragraph-spacing", "6");
    const comment = "<!-- indent: -0.25in; left-indent: 0.5in; right-indent: 1in; line-spacing: 1; paragraph-spacing: 6pt -->";
    await expectMarkdown(`a\n\n${comment}\nb\n\n${comment}\nc\n`);
    expect((await layout()).slice(1)).toEqual([
      [-24, 16, 19.2, 8],
      [-24, 16, 19.2, 8],
    ]);
    expect(await sides(1)).toEqual([48, 96]);

    // The zoom counts for them too.
    await press("=", { ctrl: true, times: 5 });
    expect((await layout())[1]).toEqual([-48, 32, 38.4, 16]);
    await press("0", { ctrl: true });

    // Each change is one step, and all of them go at once with the button.
    await $("button=Use the file's style").click();
    await expectMarkdown("a\n\nb\n\nc\n");
    await expect($("button=Use the file's style")).toBeDisabled();
    await press("z", { ctrl: true, times: 2 });
    await expectMarkdown(/line-spacing: 1 -->/);
    await expect(field("paragraph-spacing")).toHaveValue("0");
  });

  it("gives the selected paragraphs a font and size of their own", async () => {
    await type("a");
    await press(Key.Enter);
    await type("b");
    await press("q", { ctrl: true, shift: true });
    const quote = () => browser.execute(() => getComputedStyle(document.querySelector(".current .editor blockquote")).marginLeft);
    expect(await quote()).toBe("32px");
    await scope("Selected paragraphs");
    await fill("#style-font", "Gelasio");
    await fill("#style-size", "24");
    await expectMarkdown("a\n\n> <!-- font: Gelasio; size: 24pt -->\n> b\n");
    // The lines go with the size, the indents of the quote do not.
    expect((await layout())[1].slice(1, 3)).toEqual([32, 48]);
    expect(await quote()).toBe("32px");
    const family = (index) =>
      browser.execute((i) => getComputedStyle(document.querySelectorAll(".current .editor > *")[i]).fontFamily, index);
    expect(await family(1)).toMatch(/^"?Gelasio/);
    expect(await family(0)).toMatch(/^"?Georgia/);
    await press("=", { ctrl: true, times: 5 });
    expect((await layout())[1][1]).toBe(64);
    await press("0", { ctrl: true });

    // Where the paragraphs differ, neither is shown. A choice is for both, and one step.
    await editor().click();
    await press("a", { ctrl: true });
    const shownFont = () =>
      browser.execute(() => document.querySelector("#style-font").selectedOptions[0]?.textContent.trim());
    await browser.waitUntil(async () => (await shownFont()) === "Mixed");
    await expect(field("size")).toHaveValue("");
    await fill("#style-size", "10");
    await expectMarkdown("<!-- size: 10pt -->\na\n\n> <!-- font: Gelasio; size: 10pt -->\n> b\n");
    await fill("#style-font", "Gelasio");
    await browser.waitUntil(async () => (await shownFont()) === "Gelasio");
    await press("z", { ctrl: true });
    await expectMarkdown("<!-- size: 10pt -->\na\n\n> <!-- font: Gelasio; size: 10pt -->\n> b\n");
    await $("button=Use the file's style").click();
    await expectMarkdown("a\n\n> b\n");
  });

  it("says which font of a paragraph is not installed", async () => {
    await browser.execute(() => {
      const clipboardData = new DataTransfer();
      clipboardData.setData("text/html", '<p data-lexi data-lexi-settings="font: No Such: Font">a</p>');
      const e = new ClipboardEvent("paste", { clipboardData, bubbles: true, cancelable: true });
      document.querySelector(".current .editor").dispatchEvent(e);
    });
    await expectMarkdown("<!-- font: No Such: Font -->\na\n");
    const messages = $('[aria-label="Style"] .messages');
    await expect(messages).not.toHaveText(expect.stringContaining("No Such: Font"));
    await scope("Selected paragraphs");
    await expect(messages).toHaveText(expect.stringContaining("No Such: Font is not installed here"));
    await expect(field("font")).toHaveValue("No Such: Font");
  });

  it("keeps a first line that starts further out on the paper", async () => {
    await type("Out");
    await scope("Selected paragraphs");
    await fill("#style-indent", "-2");
    await expectMarkdown("<!-- indent: -2in -->\nOut\n");
    const out = () =>
      browser.execute(() => {
        const page = document.querySelector(".current .editor");
        const range = document.createRange();
        range.selectNodeContents(page.firstElementChild);
        return Math.round(range.getBoundingClientRect().left - page.getBoundingClientRect().left);
      });
    expect(await out()).toBe(0);
    await press("=", { ctrl: true, times: 5 });
    expect(await out()).toBe(0);
    await press("0", { ctrl: true });
  });

  it("shows what the selected paragraphs have, and nothing where they differ", async () => {
    await type("a");
    await press(Key.Enter);
    await scope("Selected paragraphs");
    await fill("#style-left-indent", "1");
    // The caret of an empty paragraph stands where its text will: 1in and 0.2in.
    await editor().click();
    expect((await caret()).left).toBe(115);
    await type("b");
    // Enter carries it on, and a heading has none.
    await press(Key.Enter);
    await type("c");
    await expect(field("left-indent")).toHaveValue("1");
    await expect(field("indent")).toHaveValue("0.2");
    await press("1", { ctrl: true, alt: true });
    await expect(field("left-indent")).toBeDisabled();
    await expectMarkdown("a\n\n<!-- left-indent: 1in -->\nb\n\n# c\n");
    await press("z", { ctrl: true });
    await press("a", { ctrl: true });
    await expect(field("left-indent")).toHaveValue("");
    await expect(field("line-spacing")).toHaveValue("1.25");
    // A value for all of them.
    await fill("#style-left-indent", "0");
    await expectMarkdown("a\n\nb\n\nc\n");
    await scope("This file");
    await expect(field("size")).toHaveValue("12");
  });

  it("changes paragraphs with real keys, and keeps the focus in the panel", async () => {
    await type("a");
    await scope("Selected paragraphs");
    await field("paragraph-spacing").click();
    await press(Key.ArrowUp, { times: 3 });
    await expectMarkdown("<!-- paragraph-spacing: 3pt -->\na\n");
    expect(await focusedField()).toBe("style-paragraph-spacing");
    await press("a", { ctrl: true });
    await type("99");
    await press(Key.Enter);
    await expect(field("paragraph-spacing")).toHaveValue("3");
    await expect($(".messages .error")).toBeExisting();
    // Undo and redo leave the focus too, so that no number gets into the text.
    await press("z", { ctrl: true });
    await expect(field("paragraph-spacing")).toHaveValue("2");
    await press("y", { ctrl: true });
    await expect(field("paragraph-spacing")).toHaveValue("3");
    expect(await focusedField()).toBe("style-paragraph-spacing");
    await press("a", { ctrl: true });
    await type("7");
    await press(Key.Tab);
    await expectMarkdown("<!-- paragraph-spacing: 7pt -->\na\n");
  });

  it("puts the caret where the click went that ended a value being typed", async () => {
    for (const word of ["first", "second", "third", "fourth"]) {
      await type(`${word} paragraph`);
      if (word !== "fourth") await press(Key.Enter);
    }
    await press(Key.ArrowUp);
    await scope("Selected paragraphs");
    await field("paragraph-spacing").click();
    await press("a", { ctrl: true });
    await type("9");
    // Between "third" and the space.
    const at = await browser.execute(() => {
      const range = document.createRange();
      const text = document.querySelectorAll(".current .editor > *")[2].firstChild;
      range.setStart(text, 5);
      range.setEnd(text, 6);
      const box = range.getBoundingClientRect();
      return { x: Math.round(box.left), y: Math.round(box.top + box.height / 2) };
    });
    await browser.action("pointer").move(at).down().up().perform();
    await type("X");
    await expectMarkdown(
      "first paragraph\n\nsecond paragraph\n\n<!-- paragraph-spacing: 9pt -->\nthirdX paragraph\n\nfourth paragraph\n",
    );
  });

  it("steps the indent through zero in either unit", async () => {
    await type("a");
    await scope("Selected paragraphs");
    for (const unit of ["cm", "in"]) {
      await fill('[aria-label="Unit of length"]', unit);
      await fill("#style-indent", "0");
      await field("indent").click();
      await press(Key.ArrowUp);
      await expect(field("indent")).toHaveValue("0.1");
      await press(Key.ArrowDown, { times: 2 });
      await expect(field("indent")).toHaveValue("-0.1");
      await press(Key.ArrowUp);
      await expect(field("indent")).toHaveValue("0");
      await expectMarkdown(`<!-- indent: 0${unit} -->\na\n`);
    }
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
    // In the right half the Explorer was hidden before. Not to be kept for the suites after this one.
    await browser.execute(() => localStorage.removeItem("lexi.pane.explorer"));
    await press("0", { ctrl: true });
  });
});

describe("The details of a text without a file", () => {
  it("have an abstract and tags, but no links", async () => {
    await emptyDocument();
    await showPart("details");
    await $("#details-abstract").click();
    await type("New");
    await editor().click();
    await expectMarkdown("---\nabstract: New\n---\n");
    await expect($("#details-tags")).toBeEnabled();
    await expect($(".details [role=combobox]")).not.toExist();
    // The arrow keys go from one part to the other.
    await $("#information-details").click();
    await press(Key.ArrowRight);
    await expect($("#style-size")).toHaveValue("12");
    await press(Key.ArrowLeft);
    await expect($("#details-abstract")).toHaveValue("New");
    await editor().click();
    await press("z", { ctrl: true });
    await expect($("#details-abstract")).toHaveValue("");
    await expectMarkdown("");
    await showPart("style");
  });
});
