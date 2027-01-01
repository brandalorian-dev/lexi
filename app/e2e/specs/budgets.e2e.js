// The budgets of M3 (M3_PLAN section 5.3) in the large sample project, first with the folders
// that are open at first, then with all 2,000 files in the Explorer. Like the timing suite it
// logs the numbers and does not fail on them. LEXI_SAMPLE names the folder with the project,
// made by `cargo run -p lexi-project --example sample_project -- FOLDER`; without it there is
// nothing to measure. Lexi starts with a copy of it (wdio.conf.js).
//
// Text lost in a crash is measured in recovery.e2e.js.

import fs from "node:fs";
import path from "node:path";
import { browser, expect, $ } from "@wdio/globals";
import { choice, field, root } from "../explorer.js";
import { editor, Key, press, showPart, type } from "../helpers.js";

const NOVELS = [1, 2, 3, 4, 5];
const at = (place) => $(`[data-path="${place}"]`);

/**
 * The Explorer has only the rows near what shows in the page. This walks down through it, a
 * screen at a time: to "find" the row of an item, which is scrolled to, or to "open" a
 * folder, those around it and those in it. It returns whether the row is there, or how many
 * folders it opened.
 */
const walk = (what, place) =>
  browser.execute(
    async (what, place) => {
      const pane = document.querySelector("[role=tree]").closest(".pane");
      const drawn = () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(done))));
      const closed = () =>
        Array.from(document.querySelectorAll('[role=treeitem][aria-expanded="false"]')).filter(
          ({ dataset: { path } }) => path.startsWith(place) || place.startsWith(`${path}/`),
        );
      let opened = 0;
      pane.scrollTop = 0;
      for (;;) {
        await drawn();
        if (what === "find") {
          const row = document.querySelector(`[data-path="${CSS.escape(place)}"]`);
          row?.scrollIntoView({ block: "center" });
          if (row) return true;
        } else {
          for (let next = closed(); next.length > 0; next = closed()) {
            opened += next.length;
            for (const row of next) row.querySelector(".arrow").click();
            await drawn();
          }
        }
        const before = pane.scrollTop;
        pane.scrollTop += pane.clientHeight;
        if (pane.scrollTop === before) return what === "find" ? false : opened;
      }
    },
    what,
    place,
  );

/** The row of an item, scrolled to. */
async function find(place) {
  expect(await walk("find", place)).toBe(true);
  return at(place);
}

const report = [];

/** Logs times: numbers, or the two that `time` gives. */
const log = (what, times) => {
  const line = (all) => `${Math.max(...all.map(Math.round))} ms at most (${all.map(Math.round).join(", ")})`;
  const painted = times.every((t) => t.painted) ? `; painted by ${line(times.map((t) => t.painted))}` : "";
  report.push(`  ${what}: ${line(times.map((t) => t.made ?? t))}${painted}`);
};

/**
 * How long it takes in the page from an event (a click, or a key by its name) until what
 * `wanted` names, with its arguments, shows. `act` causes the event. There are two times,
 * because the page cannot see when the webview puts a frame on the screen: `made`, when the
 * frame that shows it is laid out and handed over, and `painted`, when the frame after it
 * begins. WebKitGTK begins that once it has painted the one before, so `painted` is a little late.
 */
async function time(event, wanted, args, act) {
  await browser.execute(
    (event, wanted, args) => {
      const at = (place) => document.querySelector(`[data-path="${place}"]`);
      const done = {
        rows: (count) => {
          const tree = document.querySelector("[role=tree]");
          const row = tree?.querySelector("[role=treeitem]");
          return Boolean(row) && Math.round(tree.offsetHeight / row.getBoundingClientRect().height) >= count;
        },
        chapter: (name) =>
          document.querySelector(".half.current [role=tab][aria-selected=true]")?.textContent.includes(name) &&
          document.querySelector(".current .editor").textContent.length > 20_000,
        item: (place) => at(place) !== null,
        question: () => document.querySelector("dialog[open] input[name=rename-choice]") !== null,
        details: (name) =>
          document.querySelector(".half.current [role=tab][aria-selected=true]")?.textContent.includes(name) &&
          document.querySelectorAll(".details .links li").length >= 20,
        cards: (count) => document.querySelectorAll("[data-card] .abstract").length === count,
        sections: (count) => document.querySelectorAll("[data-card]:not(.head) .abstract").length === count,
        list: () => document.querySelector("#link-list:not([aria-busy=true]) [role=option]") !== null,
        order: (place, next) =>
          Boolean(at(place) && at(next) && at(place).compareDocumentPosition(at(next)) & Node.DOCUMENT_POSITION_FOLLOWING),
      }[wanted];
      window.budget = null;
      const isClick = event === "click";
      const started = (e) => {
        if (!isClick && e.key !== event) return;
        const start = performance.now();
        removeEventListener(isClick ? "click" : "keydown", started, true);
        const look = () => {
          if (!done(...args)) return;
          observer.disconnect();
          requestAnimationFrame(() => {
            let made;
            setTimeout(() => (made = performance.now() - start));
            requestAnimationFrame(() => {
              const painted = performance.now() - start;
              setTimeout(() => (window.budget = { made, painted }));
            });
          });
        };
        const observer = new MutationObserver(look);
        observer.observe(document.body, { subtree: true, childList: true, attributes: true, characterData: true });
      };
      addEventListener(isClick ? "click" : "keydown", started, true);
    },
    event,
    wanted,
    args,
  );
  await act();
  let times;
  await browser.waitUntil(async () => (times = await browser.execute(() => window.budget)) !== null, {
    timeout: 30_000,
    timeoutMsg: `never done: ${wanted} ${JSON.stringify(args)}`,
  });
  // Until the rest that follows is done too: keeping the session, the watcher.
  await browser.pause(1_500);
  return times;
}

/** How many rows the Explorer has, from its height: not all of them are in the page. */
const rows = () =>
  browser.execute(() => {
    const tree = document.querySelector("[role=tree]");
    return Math.round(tree.offsetHeight / tree.querySelector("[role=treeitem]").getBoundingClientRect().height);
  });

/** The files of a folder in their order, from its `folder.yaml`. */
const filesOf = (place) =>
  Array.from(fs.readFileSync(path.join(root, place, "folder.yaml"), "utf8").matchAll(/^ *- "?(.*?\.md)"?$/gm), (m) => m[1]);

/** Opens a folder, those around it and those in it. */
async function openFolders(wanted) {
  // Until there was nothing left to open from top to bottom.
  await browser.waitUntil(async () => (await walk("open", wanted)) === 0, { timeout: 120_000 });
  await browser.execute(() => (document.querySelector("[role=tree]").closest(".pane").scrollTop = 0));
}

/** To the item of the open file, from the page or after a click on it. */
async function toExplorer() {
  const isThere = () => browser.execute(() => document.activeElement?.matches("[role=treeitem]"));
  if (!(await isThere())) await press(Key.F6, { shift: true });
  await browser.waitUntil(isThere);
}

/** The entry that the most files link to by its name, with how many those are. */
function mostLinked() {
  const linking = new Map();
  const names = new Map();
  for (const place of fs.readdirSync(root, { recursive: true })) {
    if (!place.endsWith(".md")) continue;
    names.set(path.basename(place, ".md"), place.split(path.sep).join("/"));
    const text = fs.readFileSync(path.join(root, place), "utf8");
    for (const target of new Set(Array.from(text.matchAll(/\[\[([^\]|#]*)/g), (m) => m[1]))) {
      linking.set(target, (linking.get(target) ?? 0) + 1);
    }
  }
  const [name, count] = [...linking].filter(([name]) => names.has(name)).sort((a, b) => b[1] - a[1])[0];
  return { name, count, place: names.get(name) };
}

/** Opens the entry with the most links and a scene in turn, until their links show beside the page. */
async function openDetails() {
  const { name, count, place } = mostLinked();
  const folder = path.posix.dirname(place);
  const short = "Publications/Novel 1/Part 1";
  await openFolders(folder);
  await openFolders(short);
  await showPart("details");
  const times = [];
  for (let i = 0; i < 4; i++) {
    await (await find(`${short}/${filesOf(short)[i]}`)).click();
    await browser.pause(500);
    const row = await find(place);
    times.push(await time("click", "details", [name], () => row.click()));
  }
  log(`Details of an entry that ${count} files link to (100 ms)`, times);
}

/** Renames the entry with the most links, and takes it back. */
async function renameLinked() {
  const { name, count, place } = mostLinked();
  const folder = path.posix.dirname(place);
  await openFolders(folder);
  const times = [];
  const questions = [];
  // In small letters: Shift does nothing after a right click.
  for (const i of [1, 2]) {
    await (await find(place)).click();
    await browser.pause(500);
    await toExplorer();
    await press(Key.F2);
    await expect(field()).toBeFocused();
    await type(`linked ${i}`);
    questions.push(await time("Enter", "question", [], () => press(Key.Enter)));
    await $("dialog[open] form > [role=status]").waitForExist();
    const submit = $("dialog[open] button[type=submit]");
    times.push(await time("click", "item", [`${folder}/linked ${i}.md`], () => submit.click()));
    expect(mostLinked()).toMatchObject({ name: `linked ${i}`, count });
    times.push(await time("click", "item", [place], () => $(".status-bar").$("button=Undo").click()));
    expect(mostLinked()).toMatchObject({ name, count });
  }
  log("Ask what happens to the links to it (100 ms)", questions);
  log(`Rename an entry that ${count} files link to with its linked words, and undo it (2 s)`, times);
}

/** Shows a folder of 40 files as cards, and one of 200, each file with an abstract and tags. */
async function openCards() {
  const folders = [
    ["Publications/Novel 3/Part 1", "Publications/Novel 3/Part 2"],
    ["Compendium/Settings", "Publications/Novel 3/Part 2"],
  ];
  const about = "abstract: >-\n  The keeper waits for a ship that never comes, and the harbour\n  goes quiet while the storm turns to the island.\ntags: [night, sea]\n";
  const counts = new Map();
  for (const folder of new Set(folders.flat())) {
    const files = fs.readdirSync(path.join(root, folder)).filter((f) => f.endsWith(".md"));
    counts.set(folder, files.length);
    for (const file of files) {
      const place = path.join(root, folder, file);
      const text = fs.readFileSync(place, "utf8");
      fs.writeFileSync(place, text.startsWith("---\n") ? `---\n${about}${text.slice(4)}` : `---\n${about}---\n\n${text}`);
    }
    await openFolders(path.posix.dirname(folder));
  }
  await browser.pause(3_000);
  const choose = async (folder) => {
    await (await find(folder)).click();
    await browser.pause(300);
  };
  const showCards = () => press(Key.F8, { shift: true });
  const show = async (folder) => {
    await choose(folder);
    return time("F8", "cards", [counts.get(folder)], showCards);
  };
  for (const [folder, other] of folders) {
    const times = [];
    await show(other);
    for (let i = 0; i < 4; i++) {
      times.push(await show(folder));
      // Of another number, so that the cards that go are not taken for the new ones.
      await choose("Publications");
      await showCards();
      await browser.pause(500);
    }
    const count = counts.get(folder);
    log(`A folder with ${count} cards (${count > 40 ? 300 : 100} ms)`, times);
  }
}

/** Shows a manuscript of 200 scenes as cards in sections, each scene with an abstract and tags. */
async function openSections() {
  const novel = "Publications/Novel 3";
  const parts = fs.readdirSync(path.join(root, novel)).filter((p) => fs.statSync(path.join(root, novel, p)).isDirectory());
  let count = 0;
  for (const part of parts) {
    for (const file of filesOf(`${novel}/${part}`)) {
      const place = path.join(root, novel, part, file);
      const text = fs.readFileSync(place, "utf8");
      count++;
      if (text.includes("\nabstract:")) continue;
      const about = "abstract: >-\n  The keeper waits for a ship that never comes, and the harbour\n  goes quiet while the storm turns to the island.\ntags: [night, sea]\n";
      fs.writeFileSync(place, text.startsWith("---\n") ? `---\n${about}${text.slice(4)}` : `---\n${about}---\n\n${text}`);
    }
  }
  await browser.pause(3_000);
  await (await find(novel)).click();
  await browser.pause(300);
  await press(Key.F8, { shift: true });
  await $(".switch").waitForDisplayed();
  const [one, all] = [await $(".switch").$("button=This folder"), await $(".switch").$("button=Everything in it")];
  const [switched, opened] = [[], []];
  for (let i = 0; i < 4; i++) {
    switched.push(await time("click", "sections", [count], () => all.click()));
    if (i < 3) await one.click();
    await browser.pause(500);
  }
  for (let i = 0; i < 4; i++) {
    await (await find("Compendium")).click();
    await press(Key.F8, { shift: true });
    await browser.pause(1_000);
    await (await find(novel)).click();
    await browser.pause(300);
    opened.push(await time("F8", "sections", [count], () => press(Key.F8, { shift: true })));
  }
  log(`Switching to ${count} cards in sections (300 ms)`, switched);
  log(`A manuscript with ${count} cards in sections (300 ms)`, opened);
  await (await $(".switch").$("button=This folder")).click();
}

/** Opens the list of files for a link in a chapter, and types a name in it. */
async function linkInText() {
  const folder = "Publications/Novel 1/Part 1";
  await openFolders(folder);
  await (await find(`${folder}/${filesOf(folder)[0]}`)).click();
  await browser.pause(500);
  await editor().click();
  const opened = [];
  const typed = [];
  for (const name of ["mar", "the"]) {
    await type("[");
    opened.push(await time("[", "list", [], () => type("[")));
    for (const letter of name) typed.push(await time(letter, "list", [], () => type(letter)));
    await press(Key.Escape);
  }
  log("The list of files after two brackets (50 ms)", opened);
  log("Each letter typed in it (50 ms)", typed);
}

/** Types in a text of 50,000 words that is full of names and keywords, with their underlines and without. */
async function typeAmongKeywords() {
  const folder = "Publications/Novel 1/Part 1";
  const texts = filesOf(folder).map((f) => fs.readFileSync(path.join(root, folder, f), "utf8").replace(/^---\n[^]*?\n---\n/, ""));
  // Not in the Compendium, where a file shows as a profile.
  const long = "Research/Long.md";
  fs.writeFileSync(path.join(root, long), texts.join("\n").split(" ").slice(0, 50_000).join(" "));
  await openFolders("Research");
  await browser.waitUntil(() => walk("find", long));
  await at(long).click();
  await browser.waitUntil(() => browser.execute(() => document.querySelector(".current .editor").textContent.length > 200_000));
  await browser.pause(1_500);
  const count = () => browser.execute(() => CSS.highlights.get("mention")?.size ?? 0);
  const output = await $('[aria-label="Typing times"]');
  const timed = async () => {
    const shown = await count();
    await $("button=Time typing").click();
    await browser.waitUntil(async () => !(await output.getText()).startsWith("Timing 500"), { timeout: 280_000, interval: 1_000 });
    const lines = (await output.getText()).split("\n").slice(-2);
    report.push(`  A keystroke in 50,000 words, ${shown} underlined near the screen (16 ms)`, ...lines.map((l) => `    ${l}`));
  };
  await timed();
  await press("u", { alt: true });
  await browser.waitUntil(async () => (await count()) === 0);
  await timed();
  await press("u", { alt: true });
}

async function reopen(count) {
  await $('button[aria-label="Project menu"]').click();
  await $('//*[@role="menuitem"][span="Close project"]').click();
  await $("button.recent").waitForDisplayed();
  await browser.pause(500);
  return time("click", "rows", [count], () => $("button.recent").click());
}

async function measure(part, novels) {
  const count = await rows();
  report.push(`${count} items in the Explorer`);
  const times = [];
  for (let i = 0; i < 4; i++) times.push(await reopen(count));
  log("Open the project (1 s)", times);

  times.length = 0;
  for (const n of novels) {
    const folder = `Publications/Novel ${n}/Part 1`;
    const [first] = filesOf(folder);
    const row = await find(`${folder}/${first}`);
    const name = await browser.execute((el) => el.querySelector(".name").textContent, row);
    // A short one in between: the next chapter must not look like the one before.
    times.push(await time("click", "chapter", [name], () => row.click()));
    await (await find(`${folder}/${filesOf(folder)[1]}`)).click();
    await browser.pause(500);
  }
  log("Open a chapter of 5,000 words (100 ms)", times);

  times.length = 0;
  const folder = `Publications/Novel 1/Part ${part}`;
  const unsaved = [];
  // The last three with text that is not saved.
  for (const i of [3, 10, 20, 5, 12, 22]) {
    const old = filesOf(folder)[i];
    await (await find(`${folder}/${old}`)).click();
    await browser.pause(500);
    const isUnsaved = [5, 12, 22].includes(i);
    if (isUnsaved) {
      await editor().click();
      await type("x");
    }
    await toExplorer();
    await press(Key.F2);
    await expect(field()).toBeFocused();
    await type(`renamed ${i}`);
    (isUnsaved ? unsaved : times).push(await time("Enter", "item", [`${folder}/renamed ${i}.md`], () => press(Key.Enter)));
  }
  log("Rename an open file (100 ms)", times);
  log("Rename one with text that is not saved yet", unsaved);

  times.length = 0;
  for (const i of [10, 9, 8]) {
    const [above, file] = filesOf(folder).slice(i - 1);
    if (i === 10) {
      await (await find(`${folder}/${file}`)).click();
      await browser.pause(500);
      await toExplorer();
    }
    const moved = "renamed 10.md";
    expect(file).toBe(moved);
    const places = [`${folder}/${moved}`, `${folder}/${above}`];
    times.push(await time("ArrowUp", "order", places, () => press(Key.ArrowUp, { alt: true })));
  }
  log("Reorder a file (100 ms)", times);

  times.length = 0;
  for (const from of [`Publications/Novel 1/Part ${part}`, "Publications/Novel 2"]) {
    await (await find(from)).click({ button: "right" });
    await choice("Move to…").click();
    await type("Themes");
    await browser.pause(300);
    const to = `Compendium/Themes/${path.posix.basename(from)}`;
    times.push(await time("Enter", "item", [to], () => press(Key.Enter)));
    times.push(await time("click", "item", [from], () => $(".status-bar").$("button=Undo").click()));
  }
  log("Move a folder of 40 or 200 files, and undo it (100 ms)", times);

  times.length = 0;
  for (const i of [1, 2, 3]) {
    const place = `${folder}/other ${part}${i}.md`;
    const before = await rows();
    const start = Date.now();
    fs.writeFileSync(path.join(root, place), "Made by another program.\n");
    await browser.waitUntil(async () => (await rows()) > before, { interval: 20, timeout: 30_000 });
    times.push(Date.now() - start);
    await browser.pause(1_000);
  }
  log("A file made by another program (2 s)", times);
}

// In parts, as each has only so much time. They go in this order: after a right click Shift
// does nothing.
(root ? describe : describe.skip)("Budgets in the large sample project", () => {
  before(async () => {
    await at("Publications").waitForDisplayed({ timeout: 60_000 });
    await browser.setTimeout({ script: 120_000 });
  });

  after(() => console.log(["", "Lexi budgets (logged, not checked):", ...report, ""].join("\n")));

  it("logs the times for files and folders", async () => {
    for (const n of NOVELS) await openFolders(`Publications/Novel ${n}/Part 1`);
    await openFolders("Publications/Novel 1/Part 2");
    await openFolders("Compendium/Themes");
    await measure(2, NOVELS);
    await openFolders("");
    await measure(3, NOVELS);
  });

  it("logs the times in texts", async () => {
    await openDetails();
    await linkInText();
    await typeAmongKeywords();
  });

  it("logs the times for cards", async () => {
    await openCards();
    await openSections();
  });

  it("logs the time for an entry with many links", async () => {
    await renameLinked();
  });
});
