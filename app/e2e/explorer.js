// What the tests of the Explorer share. Lexi starts with a project (wdio.conf.js).

import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { browser, $ } from "@wdio/globals";

export const root = process.env.LEXI_OPEN ?? "";
export const book = path.join(root, "Publications", "Book");
export const item = (name) => $(`//*[@role="treeitem"][span[@class and normalize-space()="${name}"]]`);
export const field = () => $(".naming input");
export const choice = (label) => $(`//*[@role="menu"]//button[span[normalize-space()="${label}"]]`);

/** The items under Publications, with those selected in brackets. */
export const tree = () =>
  browser.execute(() =>
    Array.from(document.querySelectorAll("[role=treeitem], .naming"), (t) => {
      if (t.matches(".naming")) return "…";
      const name = t.querySelector(".name").textContent;
      return t.getAttribute("aria-selected") === "true" ? `[${name}]` : name;
    }).join(" "),
  );
export const row = () =>
  browser.execute(() =>
    Array.from(document.querySelectorAll("[data-tab-row] [role=tab]"), (t) => {
      const name = t.lastChild?.textContent?.trim() ?? "";
      return t.getAttribute("aria-selected") === "true" ? `[${name}]` : name;
    }).join(" "),
  );
export const focused = () => browser.execute(() => document.activeElement?.querySelector(".name")?.textContent ?? null);

export async function become(read, expected) {
  let last;
  await browser
    .waitUntil(async () => (last = await read()) === expected)
    .catch(() => {
      throw new Error(`expected ${expected}, but it was ${last}`);
    });
}

export const rest = "Compendium Research Archive";

export async function clickWith(key, name) {
  await browser.action("key").down(key).perform(true);
  await item(name).click();
  await browser.action("key").up(key).perform();
}

/** Opens the right-click menu of an item and chooses from it. */
export async function choose(name, label) {
  await item(name).click({ button: "right" });
  await choice(label).click();
}

/** Takes what the tests deleted out of the recycle bin again, where that is simple. */
export function emptyBin() {
  if (process.platform !== "linux") return;
  const data = process.env.XDG_DATA_HOME || path.join(os.homedir(), ".local", "share");
  const info = path.join(data, "Trash", "info");
  if (!fs.existsSync(info)) return;
  for (const name of fs.readdirSync(info)) {
    const from = fs.readFileSync(path.join(info, name), "utf8");
    if (!from.includes(encodeURI(root))) continue;
    fs.rmSync(path.join(info, name));
    fs.rmSync(path.join(data, "Trash", "files", name.replace(/\.trashinfo$/, "")), { recursive: true, force: true });
  }
}
