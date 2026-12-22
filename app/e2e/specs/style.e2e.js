// The style of a file and the zoom (M2_PLAN section 3.5, ADR-0012).

import { browser, expect, $ } from "@wdio/globals";
import { editor, emptyDocument, expectMarkdown, Key, press, type } from "../helpers.js";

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
    Array.from(document.querySelectorAll('[aria-label="Document"] > *'), (el) => {
      const style = getComputedStyle(el);
      const px = (name) => Math.round(parseFloat(style[name]) * 10) / 10;
      return [px("textIndent"), px("fontSize"), px("lineHeight"), px("marginBottom")];
    }),
  );

const caret = () =>
  browser.execute(() => {
    const box = document.querySelector(".caret").getBoundingClientRect();
    const page = document.querySelector('[aria-label="Document"]').getBoundingClientRect();
    return { left: Math.round(box.left - page.left), height: Math.round(box.height) };
  });

describe("Style", () => {
  beforeEach(async () => {
    await emptyDocument();
    await fill('[aria-label="Unit of length"]', "in");
    await editor().click();
  });

  it("indents paragraphs, except a new start and centred text", async () => {
    await type("a");
    await press(Key.Enter);
    // An empty paragraph has its caret at the indent: 0.2in is 19.2px, after 1in of margin.
    expect((await caret()).left).toBe(96 + 19);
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
    expect(after.left).toBeGreaterThan(before.left * 1.6);
    await press("-", { ctrl: true });
    expect((await layout())[0][1]).toBe(size * 1.5);
    await press("0", { ctrl: true });
    expect((await layout())[0][1]).toBe(size);
    await expectMarkdown("a\n");
  });
});
