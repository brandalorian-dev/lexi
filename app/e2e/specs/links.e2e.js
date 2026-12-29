// Links that follow the files they name (M4_PLAN section 3.4). Lexi starts with a project
// (wdio.conf.js); here Node is the other program.

import fs from "node:fs";
import path from "node:path";
import { browser, expect, $ } from "@wdio/globals";
import { become, book, item, rest, row, tree } from "../explorer.js";
import { editor, expectMarkdown, Key, press, type } from "../helpers.js";

const file = (name) => path.join(book, `${name}.md`);
const read = (name) => fs.readFileSync(file(name), "utf8");
const what = (place) => browser.execute((p) => document.querySelector(`.status-bar ${p} .what`)?.textContent ?? null, place);
const left = () => what(".links");
const button = (label, place = ".links") => $(`.status-bar ${place}`).$(`button=${label}`);
const written = (name, text) =>
  browser.waitUntil(() => read(name) === text, { timeout: 10_000, timeoutMsg: `${name} is not ${text}` });

/** Windows refuses while Lexi reads the file. */
const rename = (from, to) =>
  browser.waitUntil(() => {
    try {
      fs.renameSync(file(from), file(to));
      return true;
    } catch (error) {
      if (error.code === "EPERM" || error.code === "EBUSY") return false;
      throw error;
    }
  });

describe("Links", () => {
  it("follow a file that gets another name, in open files and in others", async () => {
    await item("start").waitForDisplayed({ timeout: 30_000 });
    fs.writeFileSync(file("start"), "[[calm]] came.\n");
    fs.writeFileSync(file("storm"), "---\nlinks:\n  - to: '[[calm]]' # mine\n---\n\nSee [[calm|her]].\n");
    await item("start").doubleClick();
    await become(row, "[start]");
    await expectMarkdown("[[calm]] came.\n");
    await editor().click();
    await press(Key.End, { ctrl: true });
    await type(" Yes.");
    await item("calm").click();
    await press(Key.F2);
    await type("quiet");
    await press(Key.Enter);
    await become(tree, `Publications Book start storm [quiet] end ${rest}`);
    await written("storm", "---\nlinks:\n  - to: '[[quiet]]' # mine\n---\n\nSee [[quiet|her]].\n");
    await written("start", "[[quiet|calm]] came. Yes.\n");
  });

  it("follow in what can be undone in the page too", async () => {
    await item("start").click();
    await become(row, "[start] quiet");
    await expectMarkdown("[[quiet|calm]] came. Yes.\n");
    await editor().click();
    await press("z", { ctrl: true });
    await expectMarkdown("[[quiet|calm]] came.\n");
    await press("y", { ctrl: true });
    await expectMarkdown("[[quiet|calm]] came. Yes.\n");
    await written("start", "[[quiet|calm]] came. Yes.\n");
  });

  it("go back with the operation", async () => {
    await button("Undo", ".last").click();
    await become(tree, `Publications Book start storm [calm] end ${rest}`);
    await expectMarkdown("[[calm]] came. Yes.\n");
    await written("start", "[[calm]] came. Yes.\n");
    await written("storm", "---\nlinks:\n  - to: '[[calm]]' # mine\n---\n\nSee [[calm|her]].\n");
  });

  it("wait for the user when another program renames the file", async () => {
    await rename("calm", "silent");
    await item("silent").waitForExist();
    await become(left, "silent was renamed or moved outside Lexi, and links still name the old file");
    expect(read("start")).toBe("[[calm]] came. Yes.\n");
    await button("Update Links").click();
    await expectMarkdown("[[silent|calm]] came. Yes.\n");
    await written("start", "[[silent|calm]] came. Yes.\n");
    await written("storm", "---\nlinks:\n  - to: '[[silent]]' # mine\n---\n\nSee [[silent|her]].\n");
    await become(left, null);

    // What Lexi did last can be undone all the same.
    await item("end").click();
    await press(Key.F2);
    await type("last");
    await press(Key.Enter);
    await item("last").waitForExist();
    await rename("silent", "calm");
    await browser.waitUntil(async () => (await left())?.startsWith("calm was renamed"));
    await button("Undo", ".last").click();
    await item("end").waitForExist();
    await button("Dismiss").click();
    await become(left, null);
    expect(read("start")).toBe("[[silent|calm]] came. Yes.\n");
  });
});
