import { describe, expect, it } from "vitest";
import { rowsOf, withKept, withName, replacedBy, type NameEntry, type NameKind } from "./names";
import {
  contextOf,
  corrected,
  holdersOf,
  keptNames,
  keptRank,
  leadText,
  linksText,
  renaming,
  rowsAfterFile,
  shownLines,
  withFile,
  withOwnName,
  wordPairs,
  type LinkedEntry,
  type RankChange,
} from "./renaming";

const kind = (name: string, usage: NameKind["usage"] = "alone", ...patterns: string[]): NameKind => ({ name, heading: null, usage, patterns, found: true });
const KINDS = [
  kind("given name"),
  kind("family name"),
  kind("full name", "built", "{given name} {family name}", "{family name} {given name}"),
  kind("middle name", "within"),
  kind("legal name", "built", "{given name} {middle name} {family name}"),
  kind(
    "primary name",
    "built",
    "{given name} {family name}",
    "{family name} {given name}",
    "{nickname} {family name}",
    "{family name} {nickname}",
    "{nickname}",
    "{given name}",
    "{family name}",
  ),
  kind("generational suffix", "behind"),
  kind("nickname"),
  kind("formal rank", "inFront"),
  kind("rank abbreviation", "inFront"),
  kind("addressed rank", "inFront"),
];

function entry(name: string, names: NameEntry[], words: Record<string, number> = {}, more: Partial<LinkedEntry> = {}): LinkedEntry {
  const into = { words: Object.entries(words), relationships: 0, assignments: 0, files: 1 };
  return { path: `Compendium/Characters/Major/${name}.md`, name, entry: "character", names, readable: true, nameKinds: KINDS, familyFirst: false, into, ...more };
}

const MARA: NameEntry[] = [
  { name: null, kind: "full name" },
  { name: "Mara", kind: "given name" },
  { name: "Voss", kind: "family name" },
  { name: "Red", kind: "nickname" },
];
const WORDS = { Mara: 41, "Mara Voss": 12, Voss: 9, Red: 3, "the keeper": 5, "Captain Mara Voss": 2, "Mara’s": 4 };

/** The file gets another name, and everything is corrected. */
function correct(of: LinkedEntry, name: string) {
  const plan = renaming(of, rowsAfterFile(rowsOf(of.names), contextOf(of), name), name);
  const say = Object.fromEntries(wordPairs(plan.lines, of.into));
  return { plan, say, rows: plan.rows.map((r) => `${r.kind}: ${r.name}`), shown: shownLines(plan.lines).map((l) => [l.label, l.before, l.after, l.count]) };
}

describe("another name for the file", () => {
  it("corrects the parts, and what is built from them", () => {
    const { plan, say, rows, shown } = correct(entry("Mara Voss", MARA, WORDS), "Nora Voss");
    expect(rows.sort()).toEqual(["family name: Voss", "full name: null", "given name: Nora", "nickname: Red"]);
    expect(shown).toEqual([
      ["Full name", "Mara Voss", "Nora Voss", 14],
      ["Given name", "Mara", "Nora", 45],
      ["Family name", "Voss", "Voss", 9],
      ["Nickname", "Red", "Red", 3],
    ]);
    expect(plan.others).toBe(5);
    expect(say).toMatchObject({ Mara: "Nora", "Mara Voss": "Nora Voss", "Captain Mara Voss": "Captain Nora Voss", "Mara’s": "Nora’s" });
    expect(say).not.toHaveProperty("Voss");
    expect(say).not.toHaveProperty("Red");
    expect(say).not.toHaveProperty("the keeper");
  });

  it("knows the parts of a name that nothing is said about", () => {
    const { plan, say, shown } = correct(entry("Mara Voss", [], WORDS), "Nora Hale");
    // Nothing is written into the file for it.
    expect(plan.rows).toEqual([]);
    expect(say).toMatchObject({ Mara: "Nora", Voss: "Hale", "Mara Voss": "Nora Hale" });
    expect(shown.map(([label]) => label)).toEqual(["Full name", "Given name", "Family name"]);
    expect(plan.others).toBe(8);
  });

  it("follows also where another program has repeated it in the header", () => {
    const repeated = entry("Mara Voss", MARA.map((n) => (n.name === null ? { ...n, name: "Mara Voss" } : n)), WORDS);
    expect(withOwnName(repeated).names).toEqual(MARA);
    expect(correct(withOwnName(repeated), "Nora Voss")).toEqual(correct(entry("Mara Voss", MARA, WORDS), "Nora Voss"));
    // What it was called once, a nickname, and what is no character stay as they are.
    for (const names of [[{ name: "Mara Voss", kind: "full name", until: "Book 1" }], [{ name: "Mara Voss", kind: "nickname" }]]) {
      expect(withOwnName(entry("Mara Voss", names)).names).toBe(names);
    }
    const guild = entry("Mara Voss", [{ name: "Mara Voss", kind: "full name" }], {}, { entry: "organization" });
    expect(withOwnName(guild)).toBe(guild);
  });

  it("keeps the order that the name had, whatever most others have", () => {
    const given = entry("Mara Voss", MARA, {}, { familyFirst: true });
    expect(correct(given, "Nora Hale").rows).toEqual(expect.arrayContaining(["given name: Nora", "family name: Hale"]));
    const family = entry("Voss Mara", MARA);
    expect(correct(family, "Hale Nora").rows).toEqual(expect.arrayContaining(["given name: Nora", "family name: Hale"]));
  });

  it("takes one word as the given name", () => {
    const one = correct(entry("Mara", [{ name: "Voss", kind: "family name" }, { name: "Mara Voss", kind: "full name" }], WORDS), "Nora");
    expect(one.say).toMatchObject({ Mara: "Nora", "Mara Voss": "Nora Voss" });
    expect(correct(entry("Mara", [], { "Captain Mara": 1, "Mara Voss": 2 }), "Nora").say).toEqual({ Mara: "Nora", "Captain Mara": "Captain Nora" });
  });

  it("gets a full name from a given one, and the other way round", () => {
    const longer = correct(entry("Mara", [{ name: null, kind: "given name" }], WORDS), "Nora Voss");
    expect(longer.rows.sort()).toEqual(["family name: Voss", "full name: null", "given name: Nora"]);
    expect(longer.say).toMatchObject({ Mara: "Nora" });
    const shorter = correct(entry("Mara Voss", MARA, WORDS), "Nora");
    expect(shorter.rows).toContain("full name: Nora Voss");
    expect(shorter.rows).toContain("given name: null");
    expect(shorter.say).toMatchObject({ Mara: "Nora", "Mara Voss": "Nora Voss" });
  });

  it("does not correct a name when the character is called by another one", () => {
    const after = (file: string, names: NameEntry[], name: string, isAsked = true): string[] => {
      const of = entry(file, names);
      return rowsAfterFile(rowsOf(names), contextOf(of), name, isAsked).map((r) => `${r.kind}: ${r.name}`);
    };
    const all = ["full name: null", "given name: Mara", "family name: Voss", "nickname: Red"];
    const called = ["primary name: null", "full name: Mara Voss", ...all.slice(1)];
    const primary: NameEntry[] = [{ name: null, kind: "primary name" }, { name: "Mara Voss", kind: "full name" }, ...MARA.slice(1)];
    // To its full name.
    for (const file of ["Mara", "Red Voss", "The Stranger"]) expect(after(file, primary, "Mara Voss")).toEqual(all);
    // To one of the others, or one that has no parts.
    for (const name of ["Mara", "Red", "Red Voss", "The Stranger", "Old Tom"]) {
      expect(after("Mara Voss", MARA, name)).toEqual(called);
      expect(after("Mara Voss", MARA, name, false)).toEqual(called);
    }
    // A single word can also be the given name: only if the user sees that.
    expect(after("Mara Voss", MARA, "Nora", false)).toEqual(called);
    expect(after("Mara Voss", MARA, "Nora")).toContain("given name: null");
    expect(after("Mara", [{ name: null, kind: "given name" }], "Nora", false)).toEqual(["given name: null"]);
    expect(after("Mara", [{ name: null, kind: "given name" }], "The Stranger")).toEqual(["primary name: null", "given name: Mara"]);
    expect(after("Mara", [], "The Stranger")).toEqual([]);
  });

  it("does not end a name that the character still has", () => {
    const rows = keptNames(entry("Mara Voss", MARA), "The Stranger", "Book 1");
    expect(rows.filter((r) => r.name === "Mara Voss")).toEqual([expect.objectContaining({ kind: "full name" })]);
    expect(rows.some((r) => r.until)).toBe(false);
  });

  it("changes only that name of an entry that is no character, or where it is a nickname", () => {
    const guard = entry("Harbor Guard", [{ name: "the Guard", kind: "short name" }], { "Harbor Guard": 3, "the Guard": 2 }, { entry: "organization" });
    expect(correct(guard, "Lamp Guard").say).toEqual({ "Harbor Guard": "Lamp Guard" });
    const red = entry("Red", [{ name: null, kind: "nickname" }, { name: "Mara", kind: "given name" }], WORDS);
    expect(correct(red, "Blue").say).toEqual({ Red: "Blue" });
  });

  it("corrects the parts of a primary name, and words that nobody has filled in", () => {
    const tim: NameEntry[] = [
      { name: null, kind: "primary name" },
      { name: "Timothy Hale", kind: "full name" },
      { name: "Timothy", kind: "given name" },
      { name: "James", kind: "middle name" },
      { name: "Hale", kind: "family name" },
      { name: "Tim", kind: "nickname" },
    ];
    const words = { "Tim Hale": 2, "Timothy “Tim” Hale": 1, "Timothy J. Hale": 1, "Timothy James Hale": 1, Tim: 4 };
    const { say, shown } = correct(entry("Tim Hale", tim, words), "Tim Voss");
    expect(say).toMatchObject({
      "Tim Hale": "Tim Voss",
      "Timothy “Tim” Hale": "Timothy “Tim” Voss",
      "Timothy J. Hale": "Timothy J. Voss",
      "Timothy James Hale": "Timothy James Voss",
      "Timothy Hale": "Timothy Voss",
    });
    expect(say).not.toHaveProperty("Tim");
    expect(shown[0]).toEqual(["Primary name", "Tim Hale", "Tim Voss", 2]);
  });

  it("takes over what the user has corrected", () => {
    const of = entry("Mara Voss", MARA, WORDS);
    const { plan } = correct(of, "Nora Voss");
    const lines = plan.lines.map((l) => (l.label === "Given name" ? { ...l, after: "Nory" } : l.isFile ? { ...l, after: "Nora V. Voss" } : l));
    const { rows, file, say } = corrected(plan, lines, of.into);
    expect(file).toBe("Nora V. Voss");
    expect(rows.find((r) => r.kind === "given name")?.name).toBe("Nory");
    expect(Object.fromEntries(say)).toMatchObject({ Mara: "Nory", "Mara Voss": "Nora V. Voss" });
    // An empty field is as if the user had left it alone, for the names and the words.
    const empty = corrected(plan, plan.lines.map((l) => ({ ...l, after: "" })), of.into);
    expect(empty).toEqual(corrected(plan, plan.lines, of.into));
    expect(empty.file).toBe("Nora Voss");
    expect(Object.fromEntries(empty.say)).toMatchObject({ Mara: "Nora" });
  });

  it("keeps the old names until a moment", () => {
    const rows = keptNames(entry("Mara Voss", MARA), "Mara Hale", "Book 1");
    expect(rows).toContainEqual(expect.objectContaining({ name: null, kind: "full name", after: "Book 1" }));
    expect(rows).toContainEqual(expect.objectContaining({ name: "Hale", kind: "family name", after: "Book 1" }));
    expect(rows).toContainEqual(expect.objectContaining({ name: "Voss", kind: "family name", until: "Book 1" }));
    expect(rows).toContainEqual(expect.objectContaining({ name: "Mara Voss", kind: "full name", until: "Book 1" }));
    expect(rows.filter((r) => r.name === "Mara")).toHaveLength(1);
    // Of no kind.
    const guard = entry("Harbor Guard", [], {}, { entry: "organization" });
    expect(keptNames(guard, "Lamp Guard", "Book 1")).toEqual([{ from: -1, name: "Harbor Guard", kind: null, after: undefined, until: "Book 1" }]);
  });
});

describe("another name in the form", () => {
  it("renames the file if it is called by it", () => {
    const of = entry("Mara Voss", MARA, WORDS);
    const before = rowsOf(MARA);
    const { rows, file } = withFile(of, before, withName(before, "given name", "Nora", contextOf(of)));
    expect(file).toBe("Nora Voss");
    expect(rows).toContainEqual(expect.objectContaining({ name: null, kind: "full name" }));
    const plan = renaming(of, rows, file);
    expect(shownLines(plan.lines).find((l) => l.isFile)).toMatchObject({ before: "Mara Voss", after: "Nora Voss" });
    expect(withFile(of, before, withName(before, "nickname", "Blue", contextOf(of))).file).toBe("Mara Voss");
  });

  it("corrects a title in front", () => {
    const names = [...MARA, { name: "Lieutenant", kind: "formal rank" }];
    const of = entry("Mara Voss", names, { "Lieutenant Voss": 7, Lieutenant: 1, Mara: 2 });
    const before = rowsOf(names);
    const plan = renaming(of, withName(before, "formal rank", "Major", contextOf(of)), of.name);
    expect(Object.fromEntries(wordPairs(plan.lines, of.into))).toMatchObject({ "Lieutenant Voss": "Major Voss", Lieutenant: "Major" });
    expect(plan.lines.find((l) => l.before === "Lieutenant")?.count).toBe(8);
  });

  it("knows a name that is over", () => {
    const of = entry("Mara Voss", MARA);
    const before = rowsOf(MARA);
    const after = withName(before, "family name", "Hale", contextOf(of));
    const kept = withKept(after, replacedBy(before, after, contextOf(of)), "Book 1", contextOf(of));
    const again = entry("Mara Voss", kept, { Voss: 4 });
    expect(shownLines(renaming(again, rowsOf(kept), again.name).lines)).toEqual([expect.objectContaining({ label: "Family name, until Book 1", count: 4 })]);
  });
});

describe("another rank", () => {
  const rank = { Name: "Lantern Captain", Abbreviation: "LCpt", "Addressed as": "Captain" };
  const change = (name: string, text: string, more: object = {}): RankChange => ({ field: "Ranks and positions", at: 0, name, text, rank: { ...rank, ...more } });
  const has: NameEntry[] = [...MARA, { name: "Lantern Captain", kind: "formal rank" }, { name: "LCpt", kind: "rank abbreviation" }, { name: "Captain", kind: "addressed rank" }];
  const mara = entry("Mara Voss", has, { "Lantern Captain Voss": 3, "Captain Voss": 2 });
  const jon = entry("Jon", [{ name: "Lantern Captain", kind: "formal rank", until: "Book 1" }]);
  const eve = entry("Eve", [{ name: "Commander", kind: "formal rank" }, { name: "Captain", kind: "addressed rank" }]);

  it("finds those that have it, also once", () => {
    const holders = holdersOf([mara, jon, eve], change("Name", "Lamp Captain"));
    expect(holders.map(({ entry, isPast }) => [entry.name, isPast])).toEqual([["Mara Voss", false], ["Jon", true]]);
    const [first] = holders;
    expect(Object.fromEntries(wordPairs(first!.corrected.lines, mara.into))).toMatchObject({ "Lantern Captain Voss": "Lamp Captain Voss" });
    expect(Object.fromEntries(wordPairs(first!.corrected.lines, mara.into))).not.toHaveProperty("Captain Voss");
    // Eve is called the same, but has another rank.
    expect(holdersOf([mara, eve], change("Addressed as", "Skipper")).map((h) => h.entry.name)).toEqual(["Mara Voss"]);
    expect(holdersOf([mara], change("Abbreviation", ""))).toEqual([]);
  });

  it("changes how it is addressed along with it if that is not said", () => {
    const names = [{ name: "Lantern Captain", kind: "addressed rank" }];
    const [holder] = holdersOf([entry("Mara", names)], change("Name", "Lamp Captain", { "Addressed as": "" }));
    expect(holder?.corrected.rows[0]?.name).toBe("Lamp Captain");
  });

  it("keeps the old one until a moment", () => {
    const rows = keptRank(mara, change("Name", "Lamp Captain"), "Book 2");
    expect(rows).toContainEqual(expect.objectContaining({ name: "Lamp Captain", after: "Book 2" }));
    expect(rows).toContainEqual(expect.objectContaining({ name: "Lantern Captain", until: "Book 2" }));
    expect(keptRank(jon, change("Name", "Lamp Captain"), "Book 2")).toBeNull();
  });
});

it("says how much leads there", () => {
  expect(linksText({ words: [["Mara", 2]], relationships: 1, assignments: 0, files: 2 })).toBe("2 places in the text and 1 relationship, in 2 files");
  expect(linksText({ words: [], relationships: 0, assignments: 1, files: 1 })).toBe("1 assignment, in 1 file");
  expect(leadText({ words: [], relationships: 0, assignments: 1, files: 1 }, "there")).toBe("1 assignment, in 1 file, leads there.");
  expect(leadText({ words: [["Mara", 2]], relationships: 0, assignments: 0, files: 1 }, "there")).toBe("2 places in the text, in 1 file, lead there.");
});
