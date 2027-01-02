import { expect, it } from "vitest";
import type { BlockData, FieldData } from "./engine";
import { hasNotes, profileOf } from "./profile";

const field = (name: string, value: string | null, groups: FieldData[][] = []): FieldData => ({ name, value, groups });

it("lays out what is filled in by the sections of the form", () => {
  const parts = profileOf("major", [
    field("Fear", "Storms"),
    field("Eye color", "Blue"),
    field("Personality", "Dry"),
    field("Traits", "Open"),
    field("Fears", "Storms"),
    field("Goals", "To stay\n\nTo win"),
    field("Age", " "),
    field("Pets", null),
    field("Outfits", null, [[field("Head", "Cap"), field("Name", "Uniform")], [field("Feet", "Boots")]]),
  ]);
  const shown = parts.map((p) => `${p.inner ? "- " : ""}${p.name}: ${[...p.fields, ...p.groups.map((g) => ({ name: g.title }))].map((f) => f.name).join(", ")}`);
  expect(shown).toEqual(["Personality: Personality, Traits", "- Cognition: Fears", "Appearance: ", "- Face: Eye color", "- Outfits: Uniform, Outfit 2", "Story: Goals", "Other: Fear, Pets"]);
  const [personality, , , , outfits, story] = parts;
  expect(personality?.fields.map((f) => [f.isPlain, f.long])).toEqual([[true, false], [false, false]]);
  expect(personality?.fields[1]?.lines).toEqual(["Open"]);
  expect(outfits?.groups[0]?.fields.map((f) => `${f.name}: ${f.text}`)).toEqual(["Head: Cap"]);
  expect(story?.fields[0]?.lines).toEqual(["To stay", "To win"]);
});

it("puts what a minor character has besides where a major one has it", () => {
  expect(profileOf("minor", [field("Role", "Ally"), field("Age", "61")]).map((p) => p.name)).toEqual(["Role", "Basic information"]);
  // Another program has put a text where groups are to be.
  expect(profileOf("major", [field("Outfits", "Rags")]).at(-1)?.fields[0]?.text).toBe("Rags");
  expect(profileOf("place", [])).toEqual([]);
});

it("takes headings alone for no notes", () => {
  const block = (kind: BlockData["kind"], text: string): BlockData => ({ id: 1, kind, level: 1, align: "left", text, runs: [] });
  expect(hasNotes([block("heading", "Background"), block("paragraph", " ")])).toBe(false);
  expect(hasNotes([block("heading", "Background"), block("paragraph", "Born at sea")])).toBe(true);
  expect(hasNotes([])).toBe(false);
});
