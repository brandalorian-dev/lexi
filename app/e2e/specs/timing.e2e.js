// Runs the timing harness and the open measurement in the real webview and logs
// the numbers (M1_PLAN section 3.6). It does not fail on them: CI machines are
// slow and uneven, and the budgets are checked on the owner's machine with a
// release build of the engine.

import { browser, $ } from "@wdio/globals";

/** Opens a document from the debug panel and returns the panel's open time. */
async function openTime(label) {
  await $(`button=${label}`).click();
  // Opening blocks the page until the document is drawn; the stat follows a frame later.
  await browser.pause(2_000);
  return $("span*=Open ").getText();
}

describe("Timing", () => {
  it("logs the open times and the typing times", async () => {
    await $("button=Empty").waitForClickable({ timeout: 30_000 });
    const open100k = await openTime("100,000 words");
    const output = await $('[aria-label="Typing times"]');
    await $("button=Time find").click();
    await browser.waitUntil(async () => (await output.isExisting()) && /Replace|failed/.test(await output.getText()), {
      timeout: 60_000,
    });
    const find = await output.getText();
    const open50k = await openTime("50,000 words");

    // Typing with everything on: the matches of a common word are kept up to date and marked.
    await $('[role="toolbar"] [aria-label="Find"]').click();
    await $('input[aria-label="Find"]').setValue("the");
    await $("button=Time typing").click();
    await browser.waitUntil(async () => !(await output.getText()).startsWith("Timing 500"), {
      timeout: 280_000,
      interval: 1_000,
    });
    const report = await output.getText();

    console.log(
      [
        "",
        "Lexi timing (debug build of the app, release build of the engine; logged, not checked):",
        `  Open 100,000 words: ${open100k.replace("Open ", "")}`,
        ...find.split("\n").map((line) => `  In 100,000 words: ${line}`),
        `  Open 50,000 words: ${open50k.replace("Open ", "")}`,
        ...report.split("\n").map((line) => `  ${line}`),
        "",
      ].join("\n"),
    );
    for (const text of [find, report]) if (text.startsWith("Timing failed")) throw new Error(text);
  });
});
