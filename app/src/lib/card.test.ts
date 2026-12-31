import { describe, expect, it } from "vitest";
import { cardFor, cardForWord, cardOf, lineOf, type CardData, type LinkLook } from "./card";
import type { ProjectFile } from "./details";
import type { FieldData, TextLink } from "./engine";

const MOMENTS = ["Book 1", "Book 2"];
const fields = (all: Record<string, string>): FieldData[] => Object.entries(all).map(([name, value]) => ({ name, value, groups: [] }));
const file: ProjectFile = { path: "Compendium/Characters/Major/Mara.md", name: "Mara", group: "characters", entry: "character" };
const MARA: CardData = {
  file,
  form: "major",
  summary: " Keeps the light. ",
  tags: [],
  names: [
    { name: "Mara Voss", kind: "full name", after: null, until: "Book 1" },
    { name: "Mara Teal", kind: "full name", after: "Book 1", until: null },
  ],
  fields: fields({ Age: "40", Occupation: "Harbor master", Role: "The protagonist", Personality: "Dry", Gender: " " }),
  history: [{ until: "Book 1", note: null, fields: fields({ Age: "24", Occupation: "Keeps the lighthouse" }) }],
};
const link = (to: string | null, web: TextLink["web"] = null): TextLink => ({ block: 1, start: 0, end: 1, link: to, web });

describe("the card of a character", () => {
  it("has the first fields as they are now", () => {
    expect(cardOf(MARA, null, MOMENTS)).toEqual({
      title: "Mara",
      name: "Mara Teal",
      type: "Major character",
      notes: [],
      summary: "Keeps the light.",
      fields: [
        ["Role", "The protagonist"],
        ["Age", "40"],
        ["Occupation", "Harbor master"],
      ],
    });
  });

  it("is as of the moment of the scene", () => {
    const card = cardOf(MARA, "Book 1", MOMENTS);
    expect(card.name).toBe("Mara Voss");
    expect(card.notes).toEqual(["As of Book 1"]);
    expect(card.fields).toContainEqual(["Age", "24"]);
    expect(lineOf(MARA, "Book 1", MOMENTS)).toBe("24, Keeps the lighthouse");
    expect(lineOf(MARA, null, MOMENTS)).toBe("40, Harbor master");
  });

  it("has the role in one line where there is nothing shorter", () => {
    expect(lineOf({ ...MARA, fields: fields({ Role: "A guard\nat the gate" }), history: [] }, null, [])).toBe("A guard at the gate");
    expect(lineOf({ ...MARA, fields: [], history: [] }, null, [])).toBe("");
  });
});

describe("the card of a word", () => {
  it("is that of its entry, or lists them", () => {
    expect(cardForWord("Mara", [], null, [])).toBeNull();
    expect(cardForWord("Mara", [MARA], null, MOMENTS)).toEqual(cardOf(MARA, null, MOMENTS));
    const two = cardForWord("Voss", [MARA, { ...MARA, file: { ...file, path: "Compendium/Characters/Minor/Mara.md" }, form: "minor" }], null, []);
    expect(two?.title).toBe("Voss");
    expect(two?.notes.slice(1)).toEqual(["Compendium/Characters/Major/Mara", "Compendium/Characters/Minor/Mara"]);
  });
});

describe("the card of a link", () => {
  const notes = (to: TextLink, look: LinkLook | null): readonly string[] => cardFor(to, look, null, MOMENTS).notes;
  const none = { fits: [], card: null };

  it("says what is wrong with it", () => {
    expect(notes(link("Ada"), { target: { leads: "nowhere" }, ...none })[0]).toContain("no such file");
    const two = [file, { ...file, path: "Research/Mara.md" }];
    expect(notes(link("Mara"), { target: { leads: "unclear" }, fits: two, card: null })).toEqual([
      "Several files fit. Follow the link to choose one.",
      ...two.map((f) => f.path),
    ]);
    expect(notes(link("Ada"), null)[0]).toContain("no project");
  });

  it("says that a file is in the Archive or cannot show", () => {
    const at = (changed: Partial<ProjectFile>): readonly string[] =>
      cardOf({ ...MARA, form: null, file: { ...file, entry: null, ...changed } }, "Book 1", MOMENTS).notes;
    expect(at({ group: "archive" })).toEqual(["This file is in the Archive."]);
    expect(at({ path: "Research/Map.png" })).toEqual(["Lexi cannot show this file yet."]);
  });

  it("shows a web address behind its title", () => {
    const web = (title: string) => cardFor(link(null, { address: "https://a.example", title }), null, null, MOMENTS);
    expect(web("")).toMatchObject({ title: "https://a.example", name: "" });
    expect(web("Tides")).toMatchObject({ title: "Tides", name: "https://a.example" });
  });
});
