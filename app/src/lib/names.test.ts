import { describe, expect, it } from "vitest";
import {
  afterRename,
  build,
  example,
  fileNameFor,
  firstVariant,
  nameOf,
  rowOf,
  rowsOf,
  takeApart,
  variants,
  withFileKind,
  withName,
  withParts,
  withRow,
  type NameContext,
  type NameEntry,
  type NameKind,
} from "./names";
import { titleKind } from "./titles";

const kind = (name: string, usage: NameKind["usage"] = "alone", ...patterns: string[]): NameKind => ({
  name,
  heading: null,
  usage,
  patterns,
  found: true,
});
const KINDS = [
  kind("given name"),
  kind("family name"),
  kind("full name", "built", "{given name} {family name}", "{family name} {given name}"),
  kind("middle name", "within"),
  kind("middle initial", "built", "{middle name:initial}."),
  kind("legal name", "built", "{given name} {middle name} {family name}"),
  kind("full nickname", "built", "{nickname} {family name}", "{given name} “{nickname}” {family name}"),
  kind("nickname"),
];
const context = (file: string, more: Partial<NameContext> = {}): NameContext => ({
  file,
  isCharacter: true,
  kinds: KINDS,
  familyFirst: false,
  ...more,
});
/** Names written as "given name: Mara"; the name of the file is a dot. */
const names = (...all: string[]): NameEntry[] =>
  all.map((text) => {
    const [kind = "", name = ""] = text.split(": ");
    return { kind: kind === "-" ? null : kind, name: name === "." ? null : name };
  });
const show = (rows: readonly NameEntry[]): string[] => rows.map(({ kind, name }) => `${kind ?? "-"}: ${name ?? "."}`);

describe("the row of a name", () => {
  it("is that of the file for a name that is only implied", () => {
    expect(rowOf(names("family name: Voss"), "family name", context("Mara"))).toBe(0);
    expect(rowOf(names("family name: Voss"), "given name", context("Mara"))).toBe(-1);
    expect(rowOf(names("nickname: Red", "-: ."), "given name", context("Mara"))).toBe(1);
  });
});

describe("built names", () => {
  it("leave out what is missing, with its space", () => {
    const from = (pattern: string, parts: Record<string, string>): string => build(pattern, (kind) => parts[kind]);
    const legal = "{given name} {middle name} {family name}";
    expect(from(legal, { "given name": "Mara", "family name": "Voss" })).toBe("Mara Voss");
    expect(from("{given name}{honorific suffix}", { "given name": "Mara", "honorific suffix": "-san" })).toBe("Mara-san");
    expect(from("{given name} {honorific suffix}", { "given name": "Mara", "honorific suffix": "-san" })).toBe("Mara-san");
    expect(from("{Given Name} {professional qualifications}", { "given name": "Mara", "professional qualifications": "PhD" })).toBe(
      "Mara, PhD",
    );
    expect(from("{middle name:initial}.", { "middle name": "anne" })).toBe("A.");
    expect(from("{given name} “{nickname}” {family name}", { "given name": "Mara", "family name": "Voss" })).toBe("Mara Voss");
  });

  it("are offered in each way, but not if they only repeat a part", () => {
    const rows = names("given name: Mara", "family name: Voss", "nickname: Red");
    const all = (kind: string): string[] => variants(KINDS.find((k) => k.name === kind), rows, context("Mara Voss"));
    expect(all("full name")).toEqual(["Mara Voss", "Voss Mara"]);
    expect(all("full nickname")).toEqual(["Red Voss", "Mara “Red” Voss"]);
    expect(all("middle initial")).toEqual([]);
    expect(all("nickname")).toEqual([]);
    expect(variants(KINDS[2], names("family name: Voss"), context("The Boss"))).toEqual([]);
    expect(firstVariant(KINDS[2], rows, context("x", { familyFirst: true }))).toBe("Voss Mara");
  });

  it("show what comes out of a pattern", () => {
    expect(example("{given name} of House {family name}", names("given name: Mara"), context("Mara"))).toBe(
      "Mara of House [family name]",
    );
    expect(example("The {name}", [], context("Harbor", { isCharacter: false }))).toBe("The Harbor");
  });
});

describe("the names of a character", () => {
  it("make the full name once there are two, which the file can have", () => {
    const file = context("Mara");
    expect(nameOf([], "given name", file)).toBe("Mara");
    const rows = withName([], "family name", "Voss", file);
    expect(show(rows)).toEqual(["given name: .", "family name: Voss", "full name: Mara Voss"]);
    expect(fileNameFor(rows, file)).toBe("Mara Voss");
    const after = afterRename(rowsOf(rows), "Mara", "Mara Voss");
    expect(show(after)).toEqual(["full name: .", "given name: Mara", "family name: Voss"]);
    expect(fileNameFor(after, context("Mara Voss"))).toBeNull();
  });

  it("follow their parts, but not if the user has typed another", () => {
    const file = context("Mara Voss");
    const rows = rowsOf(names("full name: .", "given name: Mara", "family name: Voss", "legal name: Mara Anne Voss", "middle name: Anne"));
    const hale = withName(rows, "family name", " Hale ", file);
    expect(show(hale)).toEqual([
      "-: .",
      "full name: Mara Hale",
      "given name: Mara",
      "family name: Hale",
      "legal name: Mara Anne Hale",
      "middle name: Anne",
    ]);
    expect(fileNameFor(hale, file)).toBe("Mara Hale");
    const typed = rowsOf(names("full name: .", "given name: Mara", "family name: Voss", "legal name: Mara the Great"));
    expect(show(withName(typed, "given name", "Nora", file))).toContain("legal name: Mara the Great");
    // The way it is built stays.
    const turned = rowsOf(names("given name: Mara", "family name: Voss", "full name: Voss Mara"));
    expect(show(withName(turned, "given name", "Nora", context("Red")))).toContain("full name: Voss Nora");
  });

  it("can be changed, added and taken away one by one", () => {
    const file = context("Mara");
    const rows = rowsOf(names("nickname: Red"));
    expect(show(withRow(rows, 1, { name: "Anne", kind: "middle name" }, file))).toEqual(["nickname: Red", "middle name: Anne"]);
    expect(withRow(rows, 0, { name: "Rusty", kind: "nickname" }, file)).toEqual([{ from: 0, name: "Rusty", kind: "nickname" }]);
    expect(withRow(rows, 0, null, file)).toEqual([]);
    expect(show(withFileKind(rows, "alias"))).toEqual(["alias: .", "nickname: Red"]);
    expect(show(withName(rowsOf(names("given name: Tom")), "given name", "", context("The Boss")))).toEqual([]);
    // Another given name than that of the file.
    expect(show(withName([], "given name", "Tamar", file))).toEqual(["given name: Tamar"]);
  });

  it("do not matter for entries that are no characters", () => {
    const file = context("Harbor", { isCharacter: false });
    expect(nameOf([], "given name", file)).toBe("");
    expect(fileNameFor(names("given name: Port"), file)).toBeNull();
  });
});

describe("taking a name apart", () => {
  const apart = (name: string, familyFirst = false): string[] => show(takeApart(name, titleKind, familyFirst));

  it("finds the parts", () => {
    expect(apart("Mara")).toEqual([]);
    expect(apart("Mara Anne Voss")).toEqual(["given name: Mara", "middle name: Anne", "family name: Voss"]);
    expect(apart("Jan van der Berg")).toEqual(["given name: Jan", "family name: van der Berg"]);
    expect(apart("Voss Mara", true)).toEqual(["given name: Mara", "family name: Voss"]);
    expect(apart("Robert “Rob” Hale Jr.")).toEqual([
      "given name: Robert",
      "family name: Hale",
      "nickname: Rob",
      "generational suffix: Jr.",
    ]);
  });

  it("knows titles and what stands behind a name", () => {
    expect(apart("Captain Voss")).toEqual(["formal rank: Captain", "family name: Voss"]);
    expect(apart("Vice President Mara Voss, PhD")).toEqual([
      "government title: Vice President",
      "given name: Mara",
      "family name: Voss",
      "professional qualifications: PhD",
    ]);
    expect(apart("Dr. Mara-san")).toEqual(["honorific prefix: Dr.", "family name: Mara", "honorific suffix: -san"]);
    const file = context("Captain Mara Voss");
    const rows = withParts([], takeApart(file.file, titleKind), file);
    expect(show(rows)).toEqual(["formal rank: Captain", "given name: Mara", "family name: Voss", "full name: Mara Voss"]);
    expect(fileNameFor(rows, file)).toBe("Mara Voss");
    // One that is right already stays.
    const plain = context("Mara Voss");
    expect(show(withParts([], takeApart("Mara Voss", titleKind), plain))).toEqual(["full name: .", "given name: Mara", "family name: Voss"]);
  });
});
