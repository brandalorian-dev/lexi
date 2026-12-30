import { describe, expect, it } from "vitest";
import type { FieldData, PastData } from "./engine";
import { ALWAYS, EARLIER, fieldsAt, findScenes, foldersAt, hasPast, historyOf, holdsAt, pastText, timesText, usedText } from "./moments";
import { replacedBy, rowsOf, withKept, type NameContext } from "./names";
import { folder, text } from "./project.fakes";

const MOMENTS = ["Book 1", "Book 2", "Book 3"];
const field = (name: string, value: string): FieldData => ({ name, value, groups: [] });
const past = (until: string, fields: Record<string, string>, note: string | null = null): PastData => ({
  until,
  note,
  fields: Object.entries(fields).map(([name, value]) => field(name, value)),
});
const NOW = [field("Age", "40"), field("Home", "Harbor")];
// Not in the order of the story, as another program can write it.
const HISTORY = [past("book 3", { Age: "35" }), past("Gone", { Home: "?" }), past("Book 1", { Age: "20", Rank: "Cadet" })];

describe("the history of an entry", () => {
  it("shows the fields as they were", () => {
    const at = (moment: string): string =>
      fieldsAt(NOW, HISTORY, moment, MOMENTS)
        .map((f) => `${f.name} ${f.value}`)
        .join(", ");
    expect(at(EARLIER)).toBe("Age 20, Home Harbor, Rank Cadet");
    expect(at("BOOK 1")).toBe("Age 20, Home Harbor, Rank Cadet");
    // After Book 1 comes what held until Book 3.
    expect(at("Book 2")).toBe("Age 35, Home Harbor");
    expect(at("Book 3")).toBe("Age 35, Home Harbor");
    // One that the project does not list does not count.
    expect(at("Gone")).toBe("Age 40, Home Harbor");
  });

  it("keeps only what is different", () => {
    const change = (name: string, value: string, moment: string) => pastText(name, value, NOW, HISTORY, moment, MOMENTS);
    expect(change("Age", "30", "Book 2")).toBe("30");
    // As it shows without it: from the next moment, or from now.
    expect(change("Age", "35", "Book 1")).toBeNull();
    expect(change("Home", "Harbor", "Book 1")).toBeNull();
    // Empty means that there was nothing yet.
    expect(change("Home", "", "Book 1")).toBe("");
    expect(change("Rank", "", "Book 1")).toBeNull();
  });

  it("goes by the story, with what is not listed at the end", () => {
    const names = [{ name: "Red", until: "Book 2" }];
    const relations = [{ times: { after: null, until: "Lost" } }];
    const rows = historyOf([...HISTORY, past("Book 2", {})], names, relations, MOMENTS);
    expect(rows.map((r) => `${r.until} ${r.listed} ${r.fields.length} ${r.names.length} ${r.relations.length}`)).toEqual([
      "Book 1 true 2 0 0",
      "Book 2 true 0 1 0",
      "Book 3 true 1 0 0",
      "Gone false 1 0 0",
      "Lost false 0 0 1",
    ]);
    expect(historyOf([past("Earlier", {}, "born")], [], [], MOMENTS)[0]).toMatchObject({ until: EARLIER, note: "born", listed: true });
  });

  it("knows what it has for a field", () => {
    expect([hasPast(HISTORY, "Book 3", "Age"), hasPast(HISTORY, "Book 2", "Age"), hasPast(HISTORY, "Book 3", "Home")]).toEqual([true, false, false]);
  });
});

describe("a name or relationship", () => {
  it("holds after one moment and until another", () => {
    const holds = (after: string | null, until: string | null): boolean[] =>
      [EARLIER, ...MOMENTS, null].map((at) => holdsAt({ after, until }, at, MOMENTS));
    expect(holds(null, null)).toEqual([true, true, true, true, true]);
    expect(holds("Book 1", null)).toEqual([false, false, true, true, true]);
    expect(holds(null, "book 1")).toEqual([true, true, false, false, false]);
    expect(holds("Earlier", "Book 2")).toEqual([false, true, true, false, false]);
    expect(holds("Gone", "Lost")).toEqual([true, true, true, true, false]);
    expect(timesText({ after: "Book 1", until: "Book 3" })).toBe("after Book 1, until Book 3");
    expect(timesText(ALWAYS)).toBe("");
  });

  it("is kept when another takes its place", () => {
    const context: NameContext = { file: "Mara", isCharacter: true, kinds: [], familyFirst: false };
    const before = rowsOf([
      { name: null, kind: "given name" },
      { name: "Voss", kind: "family name" },
      { name: "Mara Voss", kind: "full name" },
      { name: "Red", kind: "nickname" },
    ]);
    const after = before.map((r) => ({ ...r, name: r.name?.replace("Voss", "Hale") ?? null }));
    const old = replacedBy(before, after, context);
    expect(old.map((r) => r.name)).toEqual(["Voss", "Mara Voss"]);
    const kept = withKept(after, old, "Book 1");
    expect(kept.map((r) => `${r.name} ${timesText(r)}`.trim())).toEqual([
      "null",
      "Hale after Book 1",
      "Mara Hale after Book 1",
      "Red",
      "Voss until Book 1",
      "Mara Voss until Book 1",
    ]);
    // Taking one out or adding one replaces nothing.
    expect(replacedBy(before, before.slice(0, 3), context)).toEqual([]);
    expect(replacedBy(before, [...before, { name: "Mo", kind: "nickname", from: -1 }], context)).toEqual([]);
    expect(replacedBy(kept, kept.slice(0, 4), context)).toEqual([]);
    // The name of the file counts with its text.
    const [file] = replacedBy(before, [{ name: "Nora", kind: "given name", from: -1 }], context);
    expect(file?.name).toBe("Mara");
  });
});

describe("the list of moments", () => {
  const items = [
    folder("Publications", [{ ...folder("Publications/One", [text("Publications/One/Mara.md"), text("Publications/One/To Mara.md")]), tags: ["book 1"] }], true),
    folder("Compendium", [text("Compendium/Mara.md")], true),
    folder("Archive", [text("Archive/Mara.md")], true),
  ];

  it("knows the folders of a moment", () => {
    expect(foldersAt(items, "Book 1").map((f) => f.path)).toEqual(["Publications/One"]);
    expect(foldersAt(items, "Book 2")).toEqual([]);
  });

  it("finds folders and scenes, but no entries and nothing archived", () => {
    const found = (query: string): string[] => findScenes(items, "Compendium", query).map((i) => i.path);
    expect(found("mara")).toEqual(["Publications/One/Mara.md", "Publications/One/To Mara.md"]);
    expect(found("one")).toEqual(["Publications/One"]);
    expect(found("publications")).toEqual([]);
  });

  it("says how much has a moment", () => {
    const file = { path: "a.md", name: "a", group: "other", entry: null } as const;
    expect(usedText(0, { files: [], profiles: [] })).toBe("not used yet");
    expect(usedText(1, { files: [file, file], profiles: [file] })).toBe("1 folder, 2 files, 1 profile");
  });
});
