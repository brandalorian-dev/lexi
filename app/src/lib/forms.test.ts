import { expect, it } from "vitest";
import { groupPlaces, groupsCalled, linesOf, moreFields, names, otherField, sectionsOf, type FormKey } from "./forms";
import { loadFolded, saveFolded } from "./settings";

const KEYS: FormKey[] = ["major", "minor", "referenced", "place", "period", "organization", "system", "theme"];

it("each form has every field once, with an example", () => {
  for (const key of KEYS) {
    const sections = sectionsOf(key);
    const all = names(sections);
    expect(new Set(all).size).toBe(all.length);
    expect(new Set(sections.map((s) => s.name)).size).toBe(sections.length);
    for (const { fields, groups } of sections) {
      expect([...fields, ...(groups?.fields ?? [])].every((f) => f.hint !== "")).toBe(true);
      if (groups) expect(groups.fields[0]?.name).toBe("Name");
    }
  }
});

it("a minor character can take what a major one has", () => {
  const major = names(sectionsOf("major"));
  expect(names(sectionsOf("minor")).every((name) => major.includes(name))).toBe(true);
  const more = moreFields("minor");
  expect(more).toContain("Outfits");
  expect(more).toContain("Age");
  expect(more).not.toContain("Role");
  expect(moreFields("place")).toEqual([]);
  expect([otherField("minor", "Occupation").hint, otherField("place", "Occupation").hint]).toEqual(["Farmer", ""]);
  expect([otherField("minor", "Gender").choices?.length, otherField("minor", "Goals").one]).toEqual([5, "Goal"]);
  expect([moreFields("referenced"), otherField("referenced", "Goals").one]).toEqual([more, "Goal"]);
  expect(groupsCalled("Outfits")?.one).toBe("Outfit");
  expect(groupsCalled("Role")).toBeNull();
});

it("reads lines without empty ones", () => {
  expect(linesOf(" One\n\n Two \n")).toEqual(["One", "Two"]);
  expect(linesOf("")).toEqual([]);
});

it("empty groups stay where they are", () => {
  expect(groupPlaces(2, [])).toEqual([0, 1]);
  expect(groupPlaces(1, [0])).toEqual([null, 0]);
  expect(groupPlaces(2, [1, 3])).toEqual([0, null, 1, null]);
  expect(groupPlaces(0, [0])).toEqual([null]);
  // Another program has taken some away.
  expect(groupPlaces(1, [2, 4])).toEqual([0, null, null]);
});

it("remembers what is folded", () => {
  const kept = new Map<string, string>();
  const storage = { getItem: (key: string) => kept.get(key) ?? null, setItem: (key: string, value: string) => void kept.set(key, value) };
  expect(loadFolded("major", storage)).toEqual({});
  saveFolded("major", { Face: true }, storage);
  expect([loadFolded("major", storage), loadFolded("minor", storage)]).toEqual([{ Face: true }, {}]);
  kept.set("lexi.folds.major", '{"Face":3,"Body":false}');
  expect(loadFolded("major", storage)).toEqual({ Body: false });
  kept.set("lexi.folds.major", "{");
  expect(loadFolded("major", storage)).toEqual({});
});
