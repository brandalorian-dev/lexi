import { describe, expect, it } from "vitest";
import { isAssigned, kindGroups, linksOf, otherSide, wordsIn, type FileLinks, type FileGroup, type LinkedFrom, type LinkTarget, type Lookup, type Relationship, type RowGroup } from "./details";
import { ALWAYS } from "./moments";

const kind = (name: string, other: string | null, ...between: Relationship["between"]): Relationship => ({
  name,
  other,
  heading: null,
  between,
});
const KINDS = [
  { ...kind("friend of", null, ["character", "character"]), heading: "Social" },
  kind("parent of", "child of", ["character", "character"]),
  kind("lives in", "home of", ["character", "place"]),
  kind("lives in", "time of", ["character", "period"]),
  kind("related to", null),
];
const file = (name: string, group: FileGroup = "characters") => ({ path: `${group}/${name}.md`, name, group, entry: group === "characters" ? ("character" as const) : null });
const to = (name: string, group?: FileGroup): LinkTarget => ({ leads: "to", file: file(name, group) });
const lookup = (targets: LinkTarget[], from: Lookup["from"] = []): Lookup => ({
  name: "Me",
  isText: true,
  form: null,
  compendium: "Compendium",
  targets,
  from,
  relationships: KINDS,
});
const link = (target: string, kind: string | null = null, note: string | null = null) => ({ target, kind, note, after: null, until: null });
const linked = (name: string, kinds: LinkedFrom["kinds"], inText = false, group?: FileGroup): LinkedFrom => ({
  file: file(name, group),
  kinds,
  notes: kinds.map(() => null),
  times: kinds.map(() => ALWAYS),
  inText,
});
const show = (groups: readonly RowGroup[]): string[] =>
  groups.map(({ group, rows }) => {
    const row = (r: (typeof rows)[number]): string => {
      const where = [r.own.length > 0 ? `own ${r.own.join("+")}` : "", r.other ? "other" : ""].filter((w) => w);
      return `${r.file.name} ${isAssigned(r) ? where.join(" and ") : "in the text"}`;
    };
    return `${group}: ${rows.map(row).join(", ")}`;
  });

const relations = (links: FileLinks): string[] =>
  links.relations.map((r) => {
    const where = [r.own.length > 0 ? `own ${r.own.join("+")}` : "", r.other === null ? "" : `other ${r.other}`];
    return `${r.label} ${r.file.name}: ${where.filter((w) => w).join(" and ")}${r.isUnknown ? "?" : ""}`;
  });

describe("linksOf", () => {
  it("groups files by their type, each once for each kind", () => {
    const links = [link("Harbour"), link("Mara"), link("mara"), link("Mara", "friend of")];
    const targets = [to("Harbour", "settings"), to("Mara"), to("Mara"), to("Mara"), to("Mara"), to("Tom"), to("Me", "research")];
    const found = linksOf("research/Me.md", links, ["Mara", "Tom", "Me"], lookup(targets));
    expect(show(found.to)).toEqual([
      "characters: Mara own Mara+mara, Tom in the text",
      "settings: Harbour own Harbour",
    ]);
    expect(relations(found)).toEqual(["friend of Mara: own Mara"]);
    expect(found.from).toEqual([]);
  });

  it("shows a link once that both files have", () => {
    const links = [link("Mara"), link("Tom", "friend of")];
    const from = [
      linked("Mara", [null, null], true),
      linked("Tom", ["enemy of"]),
      linked("Storm", [], true, "publications"),
    ];
    const found = linksOf("research/Me.md", links, [], lookup([to("Mara"), to("Tom")], from));
    expect(show(found.to)).toEqual(["characters: Mara own Mara and other"]);
    expect(show(found.from)).toEqual(["publications: Storm in the text"]);
    expect(relations(found)).toEqual(["friend of Tom: own Tom", "enemy of Tom: other enemy of?"]);
    // One that is only in the text here is another one.
    const other = linksOf("research/Me.md", [], ["Mara"], lookup([to("Mara")], from.slice(0, 1)));
    expect(show(other.to)).toEqual(["characters: Mara in the text"]);
    expect(show(other.from)).toEqual(["characters: Mara other"]);
  });

  it("shows a relationship from this side", () => {
    const from = [
      linked("Mara", ["parent of"]),
      linked("Tom", ["Child of", "friend of"], true),
    ];
    const links = [link("Mara", "child of"), link("Ada", "guards")];
    const found = linksOf("characters/Me.md", links, [], lookup([to("Mara"), to("Ada")], from));
    expect(relations(found)).toEqual([
      "child of Mara: own Mara and other parent of",
      "guards Ada: own Ada?",
      "parent of Tom: other Child of",
      "friend of Tom: other friend of",
    ]);
    expect([found.to, found.from]).toEqual([[], []]);
  });

  it("shows a note from whichever side has it", () => {
    const from = [{ ...linked("Tom", ["parent of"]), notes: ["left early"] }, linked("Mara", ["friend of"])];
    const found = linksOf("characters/Me.md", [link("Mara", "friend of", "at the harbor")], [], lookup([to("Mara")], from));
    expect(found.relations.map((r) => r.note)).toEqual(["at the harbor", "left early"]);
  });

  it("keeps a relationship apart from the one it was before", () => {
    const then = { after: null, until: "Book 1" };
    const links = [link("Mara", "friend of"), { ...link("Mara", "friend of"), ...then }];
    const from = [{ ...linked("Mara", ["friend of"]), times: [then] }];
    const found = linksOf("characters/Me.md", links, [], lookup([to("Mara"), to("Mara")], from));
    expect(found.relations.map((r) => [r.times.until, r.other])).toEqual([[null, null], ["Book 1", "friend of"]]);
  });

  it("knows when links without a kind hold", () => {
    const then = { after: null, until: "Book 1" };
    const from = [{ ...linked("Mara", [null]), times: [then] }, { ...linked("Ada", [null]), times: [then] }];
    const found = linksOf("research/Me.md", [{ ...link("Mara"), ...then }, link("Mara")], [], lookup([to("Mara"), to("Mara")], from));
    expect(found.to[0]?.rows[0]).toMatchObject({ times: [then, ALWAYS], otherTimes: [then] });
    expect(found.from[0]?.rows[0]).toMatchObject({ times: [], otherTimes: [then] });
  });

  it("names those that lead nowhere", () => {
    const targets: LinkTarget[] = [{ leads: "nowhere" }, { leads: "unclear" }, { leads: "here" }, { leads: "nowhere" }];
    const found = linksOf("a.md", [link("Gone"), link("Two"), link("#Here")], ["Gone"], lookup(targets));
    expect(found.lost).toEqual([
      { target: "Gone", kind: null, times: ALWAYS, unclear: false, own: true },
      { target: "Two", kind: null, times: ALWAYS, unclear: true, own: true },
    ]);
    expect(found.to).toEqual([]);
  });
});

describe("kinds of relationships", () => {
  it("have another name on the other side, which depends on both entries", () => {
    const other = (name: string, ...types: Parameters<typeof otherSide> extends [string, unknown, ...infer T] ? T : never) =>
      otherSide(name, KINDS, ...types);
    expect(other("child of", "character", "character")).toBe("parent of");
    expect(other("lives in", "character", "place")).toBe("home of");
    expect(other("lives in", "character", "period")).toBe("time of");
    expect(other("time of", "period", "character")).toBe("lives in");
    // Also between files of types that it is not meant for.
    expect(other("lives in", null, "theme")).toBe("home of");
    expect(other("guards", "character", "character")).toBeNull();
  });

  it("are offered if they fit", () => {
    const shown = (...types: Parameters<typeof kindGroups> extends [unknown, ...infer T] ? T : never): string[] =>
      kindGroups(KINDS, ...types).map(({ heading, kinds }) => `${heading}: ${kinds.map((k) => k.name).join(", ")}`);
    expect(shown("character")).toEqual([
      "Social: friend of",
      "Characters: parent of, child of",
      "Places: lives in",
      "Any: related to",
    ]);
    expect(shown("character", "period")).toEqual(["Periods: lives in", "Any: related to"]);
    expect(shown("place")).toEqual(["Characters: home of", "Any: related to"]);
    expect(shown("theme", "place")).toEqual(["Any: related to"]);
    const lives = kindGroups(KINDS, "character").flatMap((g) => g.kinds).find((k) => k.name === "lives in");
    expect(lives?.with).toEqual(["place", "period"]);
  });
});

it("wordsIn separates words", () => {
  expect(wordsIn(" a b, c,\n,d ")).toEqual(["a b", "c", "d"]);
  expect(wordsIn(" , ")).toEqual([]);
});
