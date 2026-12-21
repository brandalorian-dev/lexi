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
    const open50k = await openTime("50,000 words");

    await $("button=Time typing").click();
    const output = await $('[aria-label="Typing times"]');
    await browser.waitUntil(async () => !(await output.getText()).startsWith("Timing 500"), {
      timeout: 280_000,
      interval: 1_000,
    });
    const report = await output.getText();

    console.log(
      [
        "",
        "Lexi timing (debug build of the engine; logged, not checked):",
        `  Open 100,000 words: ${open100k.replace("Open ", "")}`,
        `  Open 50,000 words: ${open50k.replace("Open ", "")}`,
        ...report.split("\n").map((line) => `  ${line}`),
        "",
      ].join("\n"),
    );
    if (report.startsWith("Timing failed")) throw new Error(report);
  });
});
