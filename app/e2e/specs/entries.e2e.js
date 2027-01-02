// The forms of the entries of the Compendium (M4_PLAN section 3.6, docs/profiles), and the
// name of the Compendium in the Settings. Lexi starts with a project (wdio.conf.js).

import fs from "node:fs";
import path from "node:path";
import { browser, expect, $ } from "@wdio/globals";
import { become, field, item, root, row } from "../explorer.js";
import { editor, Key, press, showPart, type } from "../helpers.js";

const major = path.join(root, "Compendium", "Characters", "Major");
const minor = path.join(root, "Compendium", "Characters", "Minor");
const entry = (name) => path.join(major, `${name}.md`);
const read = (name) => fs.readFileSync(entry(name), "utf8");
const has = (name, text) =>
  browser
    .waitUntil(() => fs.existsSync(entry(name)) && read(name).includes(text), { timeout: 10_000 })
    .catch(() => {
      throw new Error(`${name} has no ${text}, but: ${read(name)}`);
    });
const labelled = (label) => $(`.details [aria-label="${label}"]`);
const detail = (text) => $(".details").$(`button=${text}`);
/** The page of the entry, each part with its texts. */
const profile = () =>
  browser.execute(() =>
    Array.from(document.querySelectorAll("[data-view] article > section"), (s) => {
      const [heading, ...rest] = Array.from(s.querySelectorAll("h2, h3, h4, dt, dd, p, li"), (e) => e.textContent.trim());
      return `${heading}: ${rest.join(", ")}`;
    }).join("; "),
  );

/** The rows of a list, each with the values of its fields. */
const rows = (label) =>
  browser.execute(
    (label) =>
      Array.from(document.querySelectorAll(`.details ul[aria-label="${label}"] > li`), (li) =>
        Array.from(li.querySelectorAll(".name, input, select, .note"), (e) => (e.value || e.textContent).trim())
          .filter((text) => text !== "")
          .join(" / "),
      ).join(", "),
    label,
  );
/** The given name, the family name and the full name. */
const mainNames = () =>
  browser.execute(() => Array.from(document.querySelectorAll("[id^=details-names-main-]"), (e) => e.value).join(" / "));
const nameField = (kind) => $(`[id="details-names-main-${kind}-name"]`);
/** What the file can be called. */
const choices = () => browser.execute(() => Array.from(document.getElementById("details-primary-name").options, (o) => o.value).join(", "));
/** The fields of the user's own. */
const own = () =>
  browser.execute(() =>
    Array.from(document.querySelectorAll(".details .own"), (f) => {
      const text = f.querySelector("textarea")?.value ?? "-";
      return `${f.querySelector("label")?.textContent}: ${text}`;
    }).join(", "),
  );
const labels = () =>
  browser.execute(() => Array.from(document.querySelectorAll(".details .field > label, .details .fold span:first-child"), (e) => e.textContent));
const focused = () => browser.execute(() => document.activeElement?.id);

/** Types into a field, in place of what is there. */
async function fill(field, text) {
  await field.click();
  await press("a", { ctrl: true });
  await type(text);
  await press(Key.Enter);
}

/** Chooses from a list. The driver cannot open the ones of the system. */
async function choose(select, value) {
  await select.waitForExist();
  await browser.execute(
    (e, value) => {
      e.value = value;
      if (e.value !== value) throw new Error(`there is no ${value}`);
      e.dispatchEvent(new Event("change", { bubbles: true }));
    },
    await select,
    value,
  );
}

/** Answers the question about the links: Tom has a relationship with Mara. */
async function correct() {
  await $("dialog[open] button[type=submit]").click();
}

describe("The form of an entry", () => {
  before(async () => {
    await item("start").waitForDisplayed({ timeout: 30_000 });
    // What an earlier run has left open.
    await browser.execute(() => {
      for (const key of Object.keys(localStorage)) if (key.startsWith("lexi.folds.")) localStorage.removeItem(key);
    });
    fs.mkdirSync(major, { recursive: true });
    fs.mkdirSync(minor, { recursive: true });
    fs.writeFileSync(entry("Mara"), "Keeps the light.\n");
    fs.writeFileSync(entry("Tamar"), "---\nfields:\n  Fear: The sea\n  Occupation: Pilot\n  Pets:\n    - cat\n---\n\nTamar.\n");
    fs.writeFileSync(entry("Tom"), "---\nlinks:\n  - to: '[[Mara]]'\n    kind: guards\n---\n\nTom.\n");
    fs.writeFileSync(path.join(minor, "Jory Hale.md"), "Sells maps.\n");
    await showPart("details");
    for (const folder of ["Compendium", "Characters", "Major", "Minor"]) {
      await item(folder).waitForExist();
      if ((await item(folder).getAttribute("aria-expanded")) === "false") await item(folder).click();
    }
    await item("Mara").waitForExist();
    await expect(item("Referenced")).toBeExisting();
  });

  it("builds the full name, and offers to name the file so", async () => {
    await item("Mara").doubleClick();
    await become(row, "[Mara]");
    await become(mainNames, "Mara /  / ");
    await fill(await nameField("family"), "Voss");
    await become(mainNames, "Mara / Voss / Mara Voss");
    await has("Mara", "names:\n  - kind: given name\n  - name: Voss\n    kind: family name\n  - name: Mara Voss\n    kind: full name\n");
    await expect(detail("Rename it to “Mara Voss”")).toBeExisting();
    // It can stay as it is, and then nobody asks again.
    await detail("Keep “Mara”").click();
    await has("Mara", "names:\n  - kind: primary name\n  - name: Mara\n    kind: given name\n");
    await expect(detail("Rename it to “Mara Voss”")).not.toBeExisting();
    await become(choices, "Mara Voss, Mara, Voss");
    await choose($("#details-primary-name"), "Mara Voss");
    await item("Mara Voss").waitForExist();
    await become(row, "[Mara Voss]");
    await become(mainNames, "Mara / Voss / Mara Voss");
    await has("Mara Voss", "names:\n  - kind: full name\n  - name: Mara\n    kind: given name\n  - name: Voss\n    kind: family name\n");
    expect(fs.existsSync(entry("Mara"))).toBe(false);
    // The link of another file has followed.
    expect(read("Tom")).toContain("[[Mara Voss]]");
  });

  it("has names of other kinds, and ranks", async () => {
    await choose($("#details-add-name"), "nickname");
    await become(focused, "details-new-name");
    await type("Red");
    // Leaving the field counts too.
    await $("[data-view] h1").click();
    await has("Mara Voss", "  - name: Red\n    kind: nickname\n");
    // What only joins other names is not to be filled in, and titles have a place of their own.
    const offered = (of) => browser.execute((of) => Array.from(document.getElementById(of).options, (o) => o.value), of);
    expect(await offered("details-add-name")).toContain("middle name");
    for (const kind of ["full nickname", "legal name", "formal name", "middle initial", "primary name", "formal rank"]) {
      expect(await offered("details-add-name")).not.toContain(kind);
    }
    expect((await offered("details-add-suffix")).slice(1)).toEqual(["generational suffix", "honorific suffix", "professional qualifications"]);
    await choose($("#details-add-prefix"), "formal rank");
    await become(focused, "details-new-name");
    await type("Major (Maj)");
    await press(Key.Enter);
    await become(() => rows("Prefixes"), "formal rank / Major, rank abbreviation / Maj");
    await become(() => rows("Other names"), "nickname / Red");
    await labelled("Remove the name Maj").click();
    await become(focused, "details-add-prefix");
    await labelled("Remove the name Major").click();
    await become(() => rows("Prefixes"), "");
    // The file goes along, and the form must know its new name at once: the next change is worked
    // out from it. Nor may a line with another name come in, which would move the fields.
    await browser.execute(() => {
      window.outOfStep = [];
      const look = () => {
        const tab = document.querySelector('[data-tab-row] [role=tab][aria-selected="true"]')?.textContent ?? "";
        const full = document.querySelector('[id="details-names-main-full-name"]')?.value ?? "";
        const line = document.querySelector(".details .names .line .name")?.textContent;
        if (!tab.includes(full) || line) window.outOfStep.push(`${tab.trim()}, ${full}, ${line}`);
        if (window.outOfStep) requestAnimationFrame(look);
      };
      look();
    });
    // A built name follows its parts, and the text stays the only thing to undo.
    await fill(await nameField("family"), "Hale");
    await correct();
    await become(mainNames, "Mara / Hale / Mara Hale");
    await become(() => rows("Other names"), "nickname / Red");
    await fill(await nameField("family"), "Voss");
    await correct();
    await become(mainNames, "Mara / Voss / Mara Voss");
    await item("Mara Voss").waitForExist();
    const seen = await browser.execute(() => {
      const all = window.outOfStep;
      window.outOfStep = null;
      return [...new Set(all)];
    });
    expect(seen).toEqual([]);
  });

  it("calls the file by the primary name", async () => {
    await choose($("#details-primary-name"), "Red Voss");
    await item("Red Voss").waitForExist();
    await become(row, "[Red Voss]");
    await become(mainNames, "Mara / Voss / Mara Voss");
    await has("Red Voss", "names:\n  - kind: primary name\n");
    await has("Red Voss", "  - kind: full name\n    name: Mara Voss\n");
    await browser.waitUntil(() => read("Tom").includes("[[Red Voss]]"));
    // On the page it stands above everything.
    expect(await profile()).not.toContain("Primary name");
    await choose($("#details-primary-name"), "Mara Voss");
    await item("Mara Voss").waitForExist();
    await become(row, "[Mara Voss]");
    await has("Mara Voss", "names:\n  - kind: full name\n");
    expect(read("Mara Voss")).not.toContain("primary name");
    expect(read("Tom")).toContain("[[Mara Voss]]");
  });

  it("shows examples in empty fields, or none", async () => {
    const example = (field) => browser.execute((f) => document.getElementById(`details-${f}`).placeholder, field);
    await become(() => example("field-Race"), "Human");
    expect(await example("abstract")).toContain("Private consulting detective.");
    await detail("Hide prompts").click();
    await become(() => example("field-Race"), "");
    expect(await example("abstract")).toBe("");
    await detail("Show prompts").click();
    await become(() => example("field-Race"), "Human");
  });

  it("takes own kinds of names", async () => {
    await choose($("#details-add-name"), "new");
    await become(focused, "details-new-name-kind");
    await type("house name");
    await choose(labelled("How it is used"), "built");
    await labelled("What it is built from").click();
    await browser.execute(() => {
      const field = document.querySelector('[aria-label="What it is built from"]');
      field.value = "{given name} of House {family name}";
      field.dispatchEvent(new InputEvent("input", { bubbles: true }));
    });
    await become(() => $(".details .make p").getText(), "For example: Mara of House Voss");
    await detail("Add this kind").click();
    await browser.waitUntil(() => fs.readFileSync(path.join(root, "lexi.yaml"), "utf8").includes("name: house name"));
    await become(() => rows("Other names"), "nickname / Red, house name / Mara of House Voss");
    await has("Mara Voss", "    kind: house name\n");
  });

  it("takes the name of a file apart", async () => {
    await item("Jory Hale").click();
    await become(mainNames, " /  / ");
    await detail("Use these parts").click();
    await become(mainNames, "Jory / Hale / Jory Hale");
    // A minor character has the short form, and can have what a major one has.
    expect(await labels()).toEqual(["Role", "Personality", "Appearance"]);
    await $("#details-new-field").click();
    await type("age");
    await press(Key.Enter);
    await become(focused, "details-field-Age");
    await type("61");
    await become(own, "Age: 61");
    await browser.waitUntil(() => fs.readFileSync(path.join(minor, "Jory Hale.md"), "utf8").includes("fields:\n  Age: 61\n"), {
      timeout: 10_000,
    });
  });

  it("has sections that fold, and offers what others have", async () => {
    await item("Mara Voss").click();
    await become(own, "");
    const face = () => browser.execute(() => document.querySelector('.details [aria-label="Face"]').textContent.trim().replace(/\s+/g, " "));
    await become(face, "Face 0 of 10");
    await labelled("Face").$("button").click();
    await $('[id="details-field-Hair color"]').click();
    await type("Red");
    await has("Mara Voss", "fields:\n  Hair color: Red\n");
    await labelled("Face").$("button").click();
    await become(face, "Face 1 of 10");
    await $("#details-field-Occupation").click();
    await type("pi");
    await $("#details-field-Occupation-values").$("[role=option]").waitForDisplayed();
    await press(Key.ArrowDown);
    await press(Key.Enter);
    await has("Mara Voss", "  Occupation: Pilot\n");
    await become(focused, "details-field-Occupation");
  });

  it("has fields of its own", async () => {
    await $("#details-new-field").click();
    await type("Fear");
    await press(Key.Enter);
    await become(focused, "details-field-Fear");
    await type("Storms");
    await press("s", { ctrl: true });
    await has("Mara Voss", "  Fear: Storms\n");
    await become(focused, "details-field-Fear");
    await labelled("Rename the field Fear").click();
    await become(focused, "details-rename");
    await type("Role");
    await press(Key.Enter);
    await become(() => $(".details .error").getText(), "There is a field “Role” already.");
    await labelled("Rename the field Fear").click();
    await type("Dread");
    await press(Key.Enter);
    await become(own, "Dread: Storms");
    await has("Mara Voss", "  Dread: Storms\n");
    // Its name in other capitals is no other field.
    await $("#details-new-field").click();
    await type("dread");
    await press(Key.Enter);
    await become(focused, "details-field-Dread");
    await become(own, "Dread: Storms");
    // One that is emptied is not in the file, but stays here.
    await $("#details-field-Dread").click();
    await press("a", { ctrl: true });
    await press(Key.Delete);
    await browser.waitUntil(() => !read("Mara Voss").includes("Dread"), { timeout: 10_000 });
    await become(own, "Dread: ");
    await become(focused, "details-field-Dread");
    await labelled("Remove the field Dread").click();
    await become(own, "");
    // What is no text stays as it is.
    await item("Tamar").click();
    await become(own, "Fear: The sea, Pets: -");
    await item("Mara Voss").click();
    await become(own, "");
  });

  it("has outfits as groups", async () => {
    await $('.details [role=group][aria-label="Outfits"]').$("button").click();
    await $("#details-add-Outfits").click();
    await become(focused, "details-group-Outfits-0-Name");
    await type("Dress uniform");
    await $("#details-group-Outfits-0-Head").click();
    await type("Cap");
    await has("Mara Voss", "  Outfits:\n    - Name: Dress uniform\n      Head: Cap\n");
    await become(focused, "details-group-Outfits-0-Head");
    await $("#details-add-Outfits").click();
    await become(focused, "details-group-Outfits-1-Name");
    await type("Rags");
    await has("Mara Voss", "    - Name: Rags\n");
    // One that is emptied keeps its place, and what is typed next goes into it.
    await $("#details-group-Outfits-0-Head").click();
    await press("a", { ctrl: true });
    await press(Key.Delete);
    await browser.waitUntil(() => !read("Mara Voss").includes("Cap"), { timeout: 10_000 });
    await $("#details-group-Outfits-0-Name").click();
    await press("a", { ctrl: true });
    await press(Key.Delete);
    await has("Mara Voss", "  Outfits:\n    - Name: Rags\n");
    await become(focused, "details-group-Outfits-0-Name");
    expect(await $("#details-group-Outfits-0-Name").getValue()).toBe("");
    await type("Dress uniform");
    await has("Mara Voss", "  Outfits:\n    - Name: Dress uniform\n    - Name: Rags\n");
    expect(await $("#details-group-Outfits-1-Name").getValue()).toBe("Rags");
    await labelled("Remove Dress uniform").click();
    await browser.waitUntil(() => !read("Mara Voss").includes("Dress uniform"), { timeout: 10_000 });
    await has("Mara Voss", "  Outfits:\n    - Name: Rags\n");
    // A field that is there without anything in it has room for one too.
    fs.writeFileSync(entry("Tom"), read("Tom").replace("links:", "fields:\n  Outfits:\nlinks:"));
    await item("Tom").click();
    await become(mainNames, "Tom /  / ");
    await $("#details-add-Outfits").waitForExist();
    await $("#details-add-Outfits").click();
    await become(focused, "details-group-Outfits-0-Name");
    await type("Oilskins");
    await has("Tom", "  Outfits:\n    - Name: Oilskins\n");
    await item("Mara Voss").click();
    await become(mainNames, "Mara / Voss / Mara Voss");
  });

  it("has lists to choose from, and fields with lines", async () => {
    await choose($("#details-field-Gender"), "Female");
    await has("Mara Voss", "  Gender: Female\n");
    await choose($("#details-field-Gender"), "\n");
    await become(() => browser.execute(() => document.activeElement?.getAttribute("aria-label")), "Gender, in your own words");
    await type("Selkie");
    await press(Key.Enter);
    await has("Mara Voss", "  Gender: Selkie\n");
    await choose($("#details-field-Gender"), "");
    await browser.waitUntil(() => !read("Mara Voss").includes("Gender"), { timeout: 10_000 });
    await labelled("Story").$("button").click();
    await labelled("Story").$("button=+ Goal").click();
    await become(focused, "details-field-Goals-0");
    await type("To keep the light");
    await press(Key.Enter);
    await become(focused, "details-field-Goals-1");
    await type("To find Tom");
    await has("Mara Voss", "  Goals: |-\n    To keep the light\n    To find Tom\n");
    // An empty one goes when it is left.
    await press(Key.Enter);
    await become(focused, "details-field-Goals-2");
    await $("[data-view] h1").click();
    await become(() => labelled("Story").$$("textarea").length, 2);
    // One that was just emptied goes alone, although it is no longer in the text.
    await $("#details-field-Goals-0").click();
    await press("a", { ctrl: true });
    await press(Key.Backspace);
    await labelled("Remove goal 1").click();
    await has("Mara Voss", "  Goals: To find Tom\n");
    await become(() => labelled("Story").$$("textarea").length, 1);
    // Into another line, the focus stays there while the empty one waits.
    await labelled("Story").$("button=+ Goal").click();
    await type("To win");
    await $("#details-field-Goals-0").click();
    await press("a", { ctrl: true });
    await press(Key.Backspace);
    await $("#details-field-Goals-1").click();
    await press(Key.End);
    await type(" soon");
    await has("Mara Voss", "  Goals: To win soon\n");
    await $("#details-field-Goals-0").click();
    await type("To find Tom");
    await has("Mara Voss", "  Goals: |-\n    To find Tom\n    To win soon\n");
    // Several lines that were pasted are taken once, although a key leaves the field at once.
    await browser.execute(() => {
      const field = document.getElementById("details-field-Goals-1");
      field.focus();
      field.setRangeText(" and\nTo rest", field.value.length, field.value.length, "end");
      field.dispatchEvent(new InputEvent("input", { bubbles: true }));
      field.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }));
    });
    await has("Mara Voss", "    To win soon and\n    To rest\n");
    expect(read("Mara Voss").split("To rest")).toHaveLength(2);
    await labelled("Remove goal 3").click();
    await $("#details-field-Goals-1").click();
    await press("a", { ctrl: true });
    await type("To win soon");
    await has("Mara Voss", "  Goals: |-\n    To find Tom\n    To win soon\n");
    await $("#details-field-Goals-1").click();
    await press(Key.Tab);
    await become(() => browser.execute(() => document.activeElement?.getAttribute("aria-label")), "Remove goal 2");
    await press(Key.Enter);
    await has("Mara Voss", "  Goals: To find Tom\n");
  });

  it("shows on its page, with the text of the file as notes", async () => {
    await become(
      profile,
      "Names: Full name, Mara Voss, Given name, Mara, Family name, Voss, Nickname, Red, House name, Mara of House Voss; " +
        "Basic information: Occupation, Pilot; Appearance: ; Face: Hair color, Red; Outfits: Rags; Story: Goals, To find Tom; " +
        "Relationships: Guards Tom; Notes: Keeps the light.",
    );
    await expect(editor()).not.toBeDisplayed();
    const head = $("[data-view] .bar");
    await head.$("button=Edit the details").click();
    await become(focused, "details-primary-name");
    await head.$("button=Edit the notes").click();
    await expect(editor()).toHaveText("Keeps the light.");
    await press(Key.End, { ctrl: true });
    await type(" Always.");
    await has("Mara Voss", "Keeps the light. Always.\n");
    await $(".notes-head button").click();
    await become(async () => (await profile()).split("; ").at(-1), "Notes: Keeps the light. Always.");
    await item("Mara Voss").click();
  });

  it("gives a new character its names", async () => {
    await item("Mara Voss").click();
    await press("n", { ctrl: true });
    await field().waitForExist();
    await type("Ada Mary Teal");
    await press(Key.Enter);
    await become(mainNames, "Ada / Teal / Ada Mary Teal");
    await has("Ada Mary Teal", "names:\n  - kind: full name\n  - name: Ada\n    kind: given name\n  - name: Mary\n    kind: middle name\n  - name: Teal\n    kind: family name\n---\n");
    // Nothing links to it: its names follow without a question.
    await item("Ada Mary Teal").click();
    await press(Key.F2);
    await field().waitForExist();
    await press("a", { ctrl: true });
    await type("Ida Mary Reed");
    await press(Key.Enter);
    await become(mainNames, "Ida / Reed / Ida Mary Reed");
    await has("Ida Mary Reed", "  - name: Ida\n    kind: given name\n");
    // A name of no kind shows on the page too.
    fs.writeFileSync(entry("Ida Mary Reed"), read("Ida Mary Reed").replace("names:\n", "names:\n  - name: Sparrow\n"));
    await become(async () => (await profile()).includes("Name, Sparrow"), true);
    await detail("Swap given and family name").click();
    await become(mainNames, "Reed / Ida / Ida Mary Reed");
    await item("Mara Voss").click();
    await become(mainNames, "Mara / Voss / Mara Voss");
    // Giving up a new file leads back to the page.
    await press("n", { ctrl: true });
    await field().waitForExist();
    await press(Key.Escape);
    await become(() => browser.execute(() => document.activeElement?.getAttribute("aria-label")), "Profile of Mara Voss");
  });

  it("has relationships with notes that show on both sides", async () => {
    // A kind that Lexi does not know shows as it is written.
    await become(() => rows("Relationships"), "guards / Tom / as it says there");
    await expect(labelled("Kind of the new relationship")).not.toBeExisting();
    await detail("+ Relationship").click();
    await become(focused, "details-relation-kind");
    await choose(labelled("Kind of the new relationship"), "sibling of");
    await labelled("Entry to relate this one to").click();
    await type("tam");
    await $("#details-related").$("[role=option]").waitForDisplayed();
    await press(Key.Enter);
    await has("Mara Voss", 'links:\n  - to: "[[Tamar]]"\n    kind: sibling of\n');
    await expect(labelled("Kind of the new relationship")).not.toBeExisting();
    await labelled("Add a note about Tamar").click();
    await type("Has not spoken to her since");
    await press(Key.Enter);
    await has("Mara Voss", "    note: Has not spoken to her since\n");
    await item("Tamar").click();
    await become(() => rows("Relationships"), "sibling of / Mara Voss / Has not spoken to her since");
    // Changed from the other side, in the file that has it.
    await choose(labelled("Relationship with Mara Voss"), "parent of");
    await become(() => rows("Relationships"), "parent of / Mara Voss / Has not spoken to her since");
    await has("Mara Voss", "    kind: child of\n");
    await labelled("Note about Mara Voss").click();
    await press("a", { ctrl: true });
    await type("Adopted");
    // The click takes the note over too, and both changes are made.
    await labelled("Remove the relationship with Mara Voss").click();
    await become(() => rows("Relationships"), "");
    expect(read("Mara Voss")).not.toContain("links");
    expect(read("Tamar")).not.toContain("links");
  });

  it("takes own kinds of relationships", async () => {
    await detail("+ Relationship").click();
    await choose(labelled("Kind of the new relationship"), "");
    await become(focused, "details-kind-name");
    await type("sworn to");
    await labelled("Its name for the other side").click();
    await type("has the oath of");
    await press(Key.Enter);
    await become(() => browser.execute(() => document.activeElement?.getAttribute("aria-controls")), "details-related");
    expect(fs.readFileSync(path.join(root, "lexi.yaml"), "utf8")).toContain("  - name: sworn to\n    other: has the oath of\n");
    await become(() => labelled("Kind of the new relationship").getValue(), "sworn to");
  });

  it("offers a member the ranks of the organization", async () => {
    const guild = path.join(root, "Compendium", "Organizations", "Harbor Guild.md");
    fs.mkdirSync(path.dirname(guild), { recursive: true });
    fs.writeFileSync(
      guild,
      "---\nfields:\n  Ranks and positions:\n    - Name: Lantern Captain\n      Abbreviation: LCpt\n      Addressed as: Captain\n---\n\nThe guild.\n",
    );
    await item("Organizations").click();
    await item("Harbor Guild").waitForExist();
    await item("Tamar").click();
    // The fields for the next one are still there.
    await choose(labelled("Kind of the new relationship"), "member of");
    await labelled("Entry to relate this one to").click();
    // Only what one can be a member of is found.
    await type("a");
    await become(
      () => browser.execute(() => Array.from(document.querySelectorAll("#details-related [role=option]"), (o) => o.firstChild.textContent).join()),
      "Harbor Guild",
    );
    await press(Key.Enter);
    await has("Tamar", "    kind: member of\n");
    await choose($("#details-add-prefix"), "formal rank");
    await become(focused, "details-new-name");
    await become(
      () => browser.execute(() => document.getElementById("details-names-formal-rank").options[0].value),
      "Lantern Captain (LCpt)",
    );
    await type("Lantern Captain (LCpt)");
    await press(Key.Enter);
    await become(() => rows("Prefixes"), "formal rank / Lantern Captain, rank abbreviation / LCpt, addressed rank / Captain");
    await item("Harbor Guild").click();
    await become(() => rows("Relationships"), "has member / Tamar");
    await become(() => browser.execute(() => document.querySelector('.details [aria-label="Ranks and positions"]') !== null), true);
  });

  it("is another one for a place", async () => {
    const folder = path.join(root, "Compendium", "Settings", "Places");
    fs.mkdirSync(folder, { recursive: true });
    fs.writeFileSync(path.join(folder, "Port Merrow.md"), "A port.\n");
    await item("Settings").click();
    await item("Places").waitForExist();
    await item("Places").click();
    await item("Port Merrow").waitForExist();
    await item("Port Merrow").click();
    await $('[id="details-field-Kind of place"]').waitForExist();
    await expect(nameField("given")).not.toBeExisting();
    // The kinds of names that characters have are not for places.
    const kinds = () => browser.execute(() => Array.from(document.querySelector("#details-add-name").options, (o) => o.value));
    expect(await kinds()).toContain("local name");
    expect(await kinds()).not.toContain("given name");
    expect(await kinds()).not.toContain("house name");
    await choose(labelled("Kind of the name Port Merrow"), "official name");
    await browser.waitUntil(() => fs.readFileSync(path.join(folder, "Port Merrow.md"), "utf8").includes("  - kind: official name\n"), {
      timeout: 10_000,
    });
  });

  it("is only for entries", async () => {
    await item("start").click();
    await expect($("#details-add-name")).not.toBeExisting();
    await expect($("#details-new-field")).not.toBeExisting();
    await expect($(".details ul[aria-label=Relationships]")).not.toBeExisting();
  });

  it("goes with the Compendium when that gets another name", async () => {
    await item("Mara Voss").click();
    await become(mainNames, "Mara / Voss / Mara Voss");
    await press(",", { ctrl: true });
    const dialog = $("dialog[aria-labelledby=settings-title]");
    await dialog.waitForDisplayed();
    await choose($("#settings-compendium"), "Lore");
    const rename = dialog.$("button=Rename");
    await rename.waitForEnabled();
    await rename.click();
    await item("Lore").waitForExist();
    await become(() => browser.execute(() => document.querySelector(".status-bar .last .what")?.textContent), "Renamed Compendium to Lore");
    expect(fs.existsSync(path.join(root, "Lore", "Characters", "Major", "Mara Voss.md"))).toBe(true);
    expect(fs.existsSync(path.join(root, "Compendium"))).toBe(false);
    expect(fs.readFileSync(path.join(root, "lexi.yaml"), "utf8")).toContain("compendium: Lore\n");
    await choose($("#settings-theme"), "dark");
    await become(() => browser.execute(() => document.documentElement.dataset.theme), "dark");
    await choose($("#settings-theme"), "system");
    await dialog.$("button=Close").click();
    await become(mainNames, "Mara / Voss / Mara Voss");
    await expect(labelled("Link to an entry of the Lore")).toBeExisting();
    await $(".status-bar .last").$("button=Undo").click();
    await item("Compendium").waitForExist();
    expect(fs.existsSync(entry("Mara Voss"))).toBe(true);
    await become(mainNames, "Mara / Voss / Mara Voss");
  });
});
