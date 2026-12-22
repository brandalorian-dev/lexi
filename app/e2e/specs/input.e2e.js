// Typing in the real webview through trusted key presses (M1_PLAN section 3.6).
// Each test starts from an empty document and checks the engine's Markdown,
// which is what saving would write.

import { expect } from "@wdio/globals";
import {
  commitComposition,
  emptyDocument,
  expectMarkdown,
  insertText,
  Key,
  press,
  selectedText,
  type,
} from "../helpers.js";

describe("Typing in the editor", () => {
  beforeEach(async () => {
    await emptyDocument();
  });

  it("types text", async () => {
    await type("Hello world");
    await expectMarkdown("Hello world\n");
  });

  it("deletes with Backspace and Delete", async () => {
    await type("abcdef");
    await press(Key.Backspace);
    await expectMarkdown("abcde\n");
    await press(Key.Home);
    await press(Key.Delete);
    await expectMarkdown("bcde\n");
    await press(Key.ArrowRight);
    await press(Key.Backspace);
    await press(Key.Delete);
    await expectMarkdown("de\n");
  });

  it("splits paragraphs with Enter at the end, middle and start", async () => {
    await type("one");
    await press(Key.Enter);
    await type("twothree");
    await press(Key.ArrowLeft, { times: 5 });
    await press(Key.Enter);
    await expectMarkdown("one\n\ntwo\n\nthree\n");
    // An empty paragraph is not saved, so fill it to see it.
    await press(Key.Home);
    await press(Key.Enter);
    await press(Key.ArrowUp);
    await type("gap");
    await expectMarkdown("one\n\ntwo\n\ngap\n\nthree\n");
  });

  it("joins paragraphs with Backspace and Delete", async () => {
    await type("one");
    await press(Key.Enter);
    await type("two");
    await press(Key.Home);
    await press(Key.Backspace);
    await expectMarkdown("onetwo\n");
    await press(Key.Enter);
    await press(Key.ArrowUp);
    await press(Key.End);
    await press(Key.Delete);
    await expectMarkdown("onetwo\n");
  });

  it("moves the caret with the arrow keys, Home and End", async () => {
    await type("acd");
    await press(Key.ArrowLeft, { times: 2 });
    await type("b");
    await expectMarkdown("abcd\n");
    await press(Key.End);
    await press(Key.Enter);
    await type("second");
    await press(Key.ArrowUp);
    await press(Key.End);
    await type("!");
    await press(Key.ArrowDown);
    await press(Key.Home);
    await type(">");
    await expectMarkdown("abcd!\n\n\\>second\n");
  });

  it("selects with Shift+arrow and types over the selection", async () => {
    await type("Hello world");
    await press(Key.ArrowLeft, { shift: true, times: 5 });
    expect(await selectedText()).toBe("world");
    await type("there");
    await expectMarkdown("Hello there\n");
  });

  it("selects across paragraphs and replaces everything", async () => {
    await type("one");
    await press(Key.Enter);
    await type("two");
    await press(Key.ArrowUp, { shift: true });
    await press(Key.Delete);
    await expectMarkdown("one\n");
    await press(Key.Enter);
    await type("two");
    await press("a", { ctrl: true });
    await type("x");
    await expectMarkdown("x\n");
  });

  it("copies, cuts and pastes", async () => {
    await type("copy me");
    await press(Key.Home, { shift: true });
    await press("c", { ctrl: true });
    await press(Key.End);
    await type(" ");
    await press("v", { ctrl: true });
    await expectMarkdown("copy me copy me\n");

    await press(Key.Home, { shift: true });
    await press("x", { ctrl: true });
    await expectMarkdown("");
    await press("v", { ctrl: true });
    await press("v", { ctrl: true });
    await expectMarkdown("copy me copy mecopy me copy me\n");
  });

  it("copies and pastes paragraphs", async () => {
    await type("one");
    await press(Key.Enter);
    await type("two");
    await press("a", { ctrl: true });
    await press("c", { ctrl: true });
    await press(Key.End, { ctrl: true });
    await press(Key.Enter);
    await press("v", { ctrl: true });
    await expectMarkdown("one\n\ntwo\n\none\n\ntwo\n");
  });

  it("undoes and redoes text and selection", async () => {
    await type("Hello world");
    await press(Key.ArrowLeft, { shift: true, times: 5 });
    await type("there");
    await expectMarkdown("Hello there\n");
    // Replacing the selection is one undo group and the typing after it another
    // (the engine's grouping from step 3).
    await press("z", { ctrl: true });
    await expectMarkdown("Hello t\n");
    await press("z", { ctrl: true });
    await expectMarkdown("Hello world\n");
    expect(await selectedText()).toBe("world");
    await press("y", { ctrl: true });
    await expectMarkdown("Hello t\n");
    await press("z", { ctrl: true, shift: true });
    await expectMarkdown("Hello there\n");

    for (let i = 0; i < 10; i++) await press("z", { ctrl: true });
    await expectMarkdown("");
    for (let i = 0; i < 10; i++) await press("y", { ctrl: true });
    await expectMarkdown("Hello there\n");
  });

  it("inserts emoji as text and treats each as one character", async () => {
    // A face, a family (joined with zero-width joiners) and a flag, inserted as
    // text; the caret and deletion then use real key presses.
    await type("a");
    await insertText("😀");
    await insertText("👨‍👩‍👧");
    await insertText("🇯🇵");
    await type("b");
    await expectMarkdown("a😀👨‍👩‍👧🇯🇵b\n");
    await press(Key.ArrowLeft);
    await press(Key.Backspace);
    await expectMarkdown("a😀👨‍👩‍👧b\n");
    await press(Key.ArrowLeft);
    await press(Key.Delete);
    await expectMarkdown("a😀b\n");
    await press(Key.Backspace);
    await expectMarkdown("ab\n");
  });

  it("applies a composition with compositionstart", async () => {
    await type("ab");
    await press(Key.ArrowLeft);
    await commitComposition("日本語", { start: true });
    await expectMarkdown("a日本語b\n");
    await press(Key.ArrowLeft);
    await type("x");
    await expectMarkdown("a日本x語b\n");
  });

  it("applies a composition committed without compositionstart", async () => {
    // WebKitGTK with Fcitx under WSLg: only insertFromComposition and compositionend.
    await type("ab");
    await press(Key.ArrowLeft);
    await commitComposition("日本語");
    await expectMarkdown("a日本語b\n");
    await press(Key.ArrowLeft);
    await type("x");
    await expectMarkdown("a日本x語b\n");
    await press("z", { ctrl: true });
    await expectMarkdown("a日本語b\n");
    await press("z", { ctrl: true });
    await expectMarkdown("ab\n");
  });

  it("applies a composition that sends only compositionend", async () => {
    await commitComposition("私", { beforeinput: false });
    await expectMarkdown("私\n");
    await type("!");
    await expectMarkdown("私!\n");
  });
});
