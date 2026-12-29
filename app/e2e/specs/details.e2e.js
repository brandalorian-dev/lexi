// What the Information pane says about a file (M4_PLAN section 3.5). Lexi starts with a
// project (wdio.conf.js).

import fs from "node:fs";
import path from "node:path";
import { browser, expect, $ } from "@wdio/globals";
import { become, book, clickWith, item, root, row } from "../explorer.js";
import { editor, expectMarkdown, Key, press, showPart, type } from "../helpers.js";

const major = path.join(root, "Compendium", "Characters", "Major");
const settings = path.join(root, "Compendium", "Settings");
const file = (name) => path.join(book, `${name}.md`);
const read = (at) => fs.readFileSync(at, "utf8");
const written = (at, text) =>
  browser.waitUntil(() => read(at) === text, { timeout: 10_000, timeoutMsg: `${at} is not as expected` });

/** The links as they show: the heading of each list, and what is in it. */
const links = () =>
  browser.execute(() =>
    Array.from(document.querySelectorAll(".details h3, .details h4, .details .links li, .details .none"), (e) => {
      const text = e.textContent.replace(/\s+/g, " ").replace(" ×", "×").trim();
      return e.matches("h3") ? `# ${text}` : e.matches("h4") ? `${text}:` : text;
    }).join(" "),
  );
const words = (entry) =>
  browser.execute(
    (entry) =>
      Array.from(document.getElementById(`details-${entry}`)?.parentElement.querySelectorAll(".words li") ?? [], (li) =>
        li.firstChild.textContent.trim(),
      ).join(", "),
    entry,
  );
const abstract = () => browser.execute(() => document.querySelector("#details-abstract").value);
const find = () => $(".details [role=combobox]");
const offered = () =>
  browser.execute(() =>
    Array.from(document.querySelectorAll("#details-found [role=option]"), (o) => {
      const text = o.textContent.replace(/\s+/g, " ").trim();
      return o.getAttribute("aria-selected") === "true" ? `[${text}]` : text;
    }).join(" / "),
  );
const remove = (label) => $(`.details button[aria-label="${label}"]`).click();

describe("Details", () => {
  before(async () => {
    await item("start").waitForDisplayed({ timeout: 30_000 });
    for (const folder of [major, settings]) fs.mkdirSync(folder, { recursive: true });
    fs.writeFileSync(path.join(major, "Mara Voss.md"), "---\nkeywords:\n  - the keeper\n---\n\nKeeps the light.\n");
    fs.writeFileSync(path.join(major, "Tamar.md"), "Tamar.\n");
    fs.writeFileSync(path.join(settings, "Harbour.md"), "Of [[Mara Voss]].\n");
    fs.writeFileSync(file("storm"), "[[Tamar]] and [[Nobody]].\n");
    await showPart("details");
    await expect($(".information .muted")).toHaveText("Open a file to see what it says about itself.");
  });

  it("change the abstract and the tags, one undo step each", async () => {
    await item("storm").doubleClick();
    await become(row, "[storm]");
    await become(links, "# Links to Characters: Tamar in the text Not found: Nobody in the text # Linked from No other file links here.");
    await $("#details-abstract").click();
    await type("The lamp");
    await press(Key.Enter);
    await type("goes out.");
    // It counts after a while too, and the field keeps the focus.
    await expectMarkdown("---\nabstract: |-\n  The lamp\n  goes out.\n---\n\n[[Tamar]] and [[Nobody]].\n");
    await type(" Dark.");
    await $("#details-tags").click();
    await type("night, needs work,");
    await become(() => words("tags"), "night, needs work");
    await type("sea");
    await press(Key.Enter);
    await become(() => words("tags"), "night, needs work, sea");
    await remove("Remove needs work");
    await become(() => words("tags"), "night, sea");
    // Only entries of the Compendium have keywords.
    await expect($("#details-keywords")).not.toExist();
    const all = "---\ntags:\n  - night\n  - sea\nabstract: |-\n  The lamp\n  goes out. Dark.\n---\n\n[[Tamar]] and [[Nobody]].\n";
    await expectMarkdown(all);
    await written(file("storm"), all);
    await editor().click();
    await press("z", { ctrl: true });
    await become(() => words("tags"), "night, needs work, sea");
    await press("z", { ctrl: true, times: 4 });
    await become(abstract, "The lamp\ngoes out.");
    await press("z", { ctrl: true });
    await become(abstract, "");
    await expectMarkdown("[[Tamar]] and [[Nobody]].\n");
  });

  it("assign entries, found by name or keyword", async () => {
    await find().click();
    await type("mar");
    await become(offered, "[Mara Voss Characters] / Tamar Characters");
    await press(Key.ArrowDown);
    await become(offered, "Mara Voss Characters / [Tamar Characters]");
    await press(Key.Escape);
    await become(offered, "");
    await press("a", { ctrl: true });
    await type("keeper");
    await become(offered, "[Mara Voss the keeper · Characters]");
    await press(Key.Enter);
    await type("harb");
    await become(offered, "[Harbour Settings]");
    await $("#details-found li").click();
    await become(links, "# Links to Characters: Mara Voss× Tamar in the text Settings: Harbour× Not found: Nobody in the text # Linked from No other file links here.");
    const text = '---\nlinks:\n  - to: "[[Mara Voss]]"\n  - to: "[[Harbour]]"\n---\n\n[[Tamar]] and [[Nobody]].\n';
    await expectMarkdown(text);
    await written(file("storm"), text);
    await remove("Remove the link to Harbour");
    await expectMarkdown(text.replace('  - to: "[[Harbour]]"\n', ""));
    await become(() => browser.execute(() => document.activeElement.getAttribute("role")), "combobox");
    await press("z", { ctrl: true });
  });

  it("go to the file, which shows what links to it", async () => {
    await editor().click();
    await browser.waitUntil(() => read(file("storm")).includes("Harbour"), { timeout: 10_000 });
    await $(".details").$("button=Mara Voss").click();
    await become(row, "storm [Mara Voss]");
    await become(() => words("keywords"), "the keeper");
    await become(links, "# Links to # Linked from Settings: Harbour in the text Publications: storm×");
    // The text of the file that links there is open: it goes through its document.
    await remove("Remove the link from storm");
    await become(links, "# Links to # Linked from Settings: Harbour in the text");
    await browser.waitUntil(() => !read(file("storm")).includes("Mara"));
    await item("storm").click();
    await become(row, "[storm] Mara Voss");
    await editor().click();
    await press("z", { ctrl: true });
    await browser.waitUntil(() => read(file("storm")).includes("Mara"), { timeout: 10_000 });
  });

  it("change a file that is not open on disk, which can be undone", async () => {
    await press("w", { ctrl: true });
    await become(row, "[Mara Voss]");
    await become(links, "# Links to # Linked from Settings: Harbour in the text Publications: storm×");
    const before = read(file("storm"));
    await remove("Remove the link from storm");
    await become(links, "# Links to # Linked from Settings: Harbour in the text");
    expect(read(file("storm"))).not.toContain("Mara");
    // `getText` returns nothing there.
    await become(
      () => browser.execute(() => document.querySelector(".status-bar .last .what")?.textContent),
      "Removed the link to Mara Voss from storm",
    );
    await $(".status-bar .last").$("button=Undo").click();
    await become(links, "# Links to # Linked from Settings: Harbour in the text Publications: storm×");
    expect(read(file("storm"))).toBe(before);
  });

  it("follow what another program writes, and the half that is used", async () => {
    fs.writeFileSync(file("calm"), "---\nlinks:\n  - to: '[[Mara Voss]]'\n    kind: about\n---\n\nCalm.\n");
    await become(links, "# Links to # Linked from Settings: Harbour in the text Publications: storm× calm about×");
    await browser.action("key").down(Key.Ctrl).perform(true);
    await $(".details").$("button=calm").click();
    await browser.action("key").up(Key.Ctrl).perform();
    await become(links, "# Links to Characters: Mara Voss about× # Linked from No other file links here.");
    await $("[data-half='0'] .editor").click();
    await become(() => words("keywords"), "the keeper");
    // What is still being typed counts for the file it was typed for.
    await $("#details-keywords").click();
    await type("she");
    await $("[data-half='1'] .editor").click();
    await become(links, "# Links to Characters: Mara Voss about× # Linked from No other file links here.");
    await browser.waitUntil(() => read(path.join(major, "Mara Voss.md")).includes("  - she\n"), { timeout: 10_000 });
  });

  it("say what cannot be changed", async () => {
    fs.writeFileSync(file("end"), "---\na: b: c\n---\n\nEnd.\n");
    await item("end").click();
    await expect($(".details .messages")).toHaveText(/cannot be read or changed, because the header .* is not valid YAML/s);
    await expect($("#details-abstract")).toBeDisabled();
    await expect($("#details-tags")).toBeDisabled();
    await expect(find()).toBeDisabled();
    await expectMarkdown("---\na: b: c\n---\n\nEnd.\n");
  });
});
