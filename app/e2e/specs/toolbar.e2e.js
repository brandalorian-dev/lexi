// The toolbar above the page (M2_PLAN section 3.4).

import { browser, expect, $ } from "@wdio/globals";
import { commitComposition, editor, emptyDocument, expectMarkdown, Key, press, selectedText, type } from "../helpers.js";

const button = (label) => $(`[role="toolbar"] [aria-label="${label}"]`);
const styles = () => button("Paragraph style");

const expectPressed = (label, value) => expect(button(label)).toHaveAttribute("aria-pressed", value);
const expectStyle = (value) => expect(styles()).toHaveValue(value);

/** The label of the control with the focus. */
const focused = () => browser.execute(() => document.activeElement?.getAttribute("aria-label"));

/**
 * Chooses from the style list as its menu does. The menu itself belongs to the
 * system, where no driver can click.
 */
async function chooseStyle(value) {
  await browser.execute((value) => {
    const list = document.querySelector('[aria-label="Paragraph style"]');
    list.focus();
    list.value = value;
    list.dispatchEvent(new Event("change", { bubbles: true }));
  }, value);
}

describe("Toolbar", () => {
  beforeEach(async () => {
    await emptyDocument();
  });

  it("formats the selection and keeps it, with the focus in the page", async () => {
    await type("one two");
    await press(Key.ArrowLeft, { shift: true, times: 3 });
    await button("Bold").click();
    await expectMarkdown("one **two**\n");
    await expectPressed("Bold", "true");
    expect(await selectedText()).toBe("two");
    await button("Strikethrough").click();
    await button("Bold").click();
    await expectMarkdown("one ~~two~~\n");
    await expectPressed("Bold", "false");
    await press(Key.ArrowRight);
    await type("!");
    await expectMarkdown("one ~~two!~~\n");
  });

  it("applies a mark chosen at the caret to the text typed next", async () => {
    await type("a");
    await button("Italic").click();
    await expectPressed("Italic", "true");
    await type("b");
    await button("Italic").click();
    await type("c");
    await expectMarkdown("a*b*c\n");
  });

  it("keeps the formatting of text that is typed over", async () => {
    await type("one two");
    await press(Key.ArrowLeft, { shift: true, times: 3 });
    await button("Bold").click();
    await type("six");
    await expectMarkdown("one **six**\n");
    await press(Key.ArrowLeft, { shift: true, times: 3 });
    await commitComposition("日本", { start: true });
    await expectMarkdown("one **日本**\n");
  });

  it("shows what is on in part of the selection", async () => {
    await type("ab");
    await press(Key.ArrowLeft, { shift: true });
    await button("Underline").click();
    await press("a", { ctrl: true });
    await expectPressed("Underline", "mixed");
    await button("Underline").click();
    await expectPressed("Underline", "true");
    await expectMarkdown("<u>ab</u>\n");
  });

  it("sets the style from the list and shows it as the caret moves", async () => {
    await type("Title");
    await chooseStyle("heading1");
    await expectMarkdown("# Title\n");
    await expectStyle("heading1");
    // The focus is back in the page.
    await press(Key.Enter);
    await type("text");
    await expectMarkdown("# Title\n\ntext\n");
    await expectStyle("paragraph");
    await press(Key.ArrowUp);
    await expectStyle("heading1");
    await press("a", { ctrl: true });
    await expectStyle("");
    await chooseStyle("quote");
    await expectMarkdown("> Title\n>\n> text\n");
    await expectStyle("quote");
  });

  it("aligns, inserts a scene break, undoes and redoes", async () => {
    await expect(button("Undo")).toBeDisabled();
    await type("one");
    await button("Align right").click();
    await expectMarkdown("<!-- right -->\none\n");
    await expectPressed("Align right", "true");
    await expectPressed("Align left", "false");
    await button("Undo").click();
    await expectMarkdown("one\n");
    await expectPressed("Align left", "true");
    await button("Redo").click();
    await expectMarkdown("<!-- right -->\none\n");
    await expect(button("Redo")).toBeDisabled();
    await button("Scene break").click();
    await button("Align left").click();
    await type("two");
    await expectMarkdown("<!-- right -->\none\n\n***\n\ntwo\n");
    // On the scene break itself there is no style to set.
    await press(Key.ArrowUp, { ctrl: true, times: 2 });
    await expect(styles()).toBeDisabled();
    await expect(button("Justify")).toBeDisabled();
  });

  it("keeps the focus in the page when a disabled button or a gap is clicked", async () => {
    await type("a");
    const clickAt = async (label, dx) => {
      const { x, y, width, height } = await browser.execute(
        (label) => document.querySelector(`[aria-label="${label}"]`).getBoundingClientRect().toJSON(),
        label,
      );
      await browser
        .action("pointer")
        .move({ x: Math.round(x + width / 2 + dx), y: Math.round(y + height / 2) })
        .down()
        .up()
        .perform();
    };
    await expect(button("Redo")).toBeDisabled();
    await clickAt("Redo", 0);
    expect(await focused()).toBe("Document");
    // The empty part of the toolbar, right of the last button.
    await clickAt("Scene break", 60);
    expect(await focused()).toBe("Document");
    await type("b");
    await expectMarkdown("ab\n");
  });

  it("changes only the paragraph that a triple click selects", async () => {
    await type("title");
    await press(Key.Enter);
    await type("text");
    const { x, y } = await browser.execute(() => {
      const first = document.querySelector('[aria-label="Document"]').firstElementChild.getBoundingClientRect();
      return { x: Math.round(first.x + 15), y: Math.round(first.y + first.height / 2) };
    });
    await browser.action("pointer").move({ x, y }).down().up().down().up().down().up().perform();
    expect((await selectedText()).trim()).toBe("title");
    await button("Centre").click();
    await expectMarkdown("<!-- center -->\ntitle\n\ntext\n");
    await chooseStyle("heading1");
    await expectMarkdown("<!-- center -->\n# title\n\ntext\n");
  });

  it("moves through the style list with keys and applies the choice with Enter", async () => {
    await type("a");
    await press(Key.F10);
    await press(Key.ArrowDown, { times: 3 });
    await expectStyle("heading3");
    expect(await focused()).toBe("Paragraph style");
    await expectMarkdown("a\n");
    await press(Key.Enter);
    await expectMarkdown("### a\n");
    expect(await focused()).toBe("Document");
    // A letter finds a style, and Escape leaves the text as it was.
    await press(Key.F10);
    await press("b");
    await expectStyle("quote");
    await press(Key.Escape);
    await expectStyle("heading3");
    await type("b");
    await expectMarkdown("### ab\n");
  });

  it("works with the keyboard alone", async () => {
    await type("word");
    await press(Key.Home, { shift: true });
    await press(Key.F10);
    expect(await focused()).toBe("Paragraph style");
    await press(Key.ArrowRight);
    expect(await focused()).toBe("Bold");
    await press(Key.ArrowRight);
    await press(Key.Enter);
    await expectMarkdown("*word*\n");
    expect(await focused()).toBe("Document");
    expect(await selectedText()).toBe("word");
    // It comes back to the control used last, and Escape leaves it.
    await press(Key.F10);
    expect(await focused()).toBe("Italic");
    await press(Key.End);
    expect(await focused()).toBe("Scene break");
    await press(Key.Escape);
    await expect(editor()).toBeFocused();
    await press(Key.ArrowRight);
    await type("s");
    await expectMarkdown("*words*\n");
  });
});
