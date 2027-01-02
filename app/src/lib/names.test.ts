import { describe, expect, it } from "vitest";
import {
  afterRename,
  build,
  example,
  fileNameFor,
  firstVariant,
  isUnderlined,
  namesForNew,
  nameOf,
  primaryChoices,
  replacedBy,
  rowsOf,
  takeApart,
  variants,
  withFileKind,
  withKept,
  withName,
  withParts,
  withPrimary,
  withPrimaryCorrected,
  withRow,
  withSwapped,
  withUnderline,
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

describe("the underline of a name", () => {
  const isFound = (kind: string | null): boolean => kind !== "form of address";
  const is = (rows: readonly NameEntry[], text: string): boolean => isUnderlined(rows, text, "Red", isFound);
  const turn = (rows: readonly NameEntry[], text: string, on: boolean) => withUnderline(rowsOf(rows), text, "Red", isFound, on);
  const said = (rows: readonly NameEntry[]): string[] => rows.map((r) => `${r.name ?? "."} ${r.underline ?? "-"}`);

  it("is switched for the name of the file, which can have no row", () => {
    expect(is([], "Red")).toBe(true);
    const off = turn([], "Red", false);
    expect(said(off)).toEqual([". no"]);
    expect(is(off, "Red")).toBe(false);
    expect(said(turn([], "Red", true))).toEqual([]);
  });

  it("is switched in every row with the same text", () => {
    const rows = names("full name: .", "given name: Red", "family name: Voss");
    const off = turn([...rows, { name: "Red", kind: "nickname", until: "Book 1" }], "Red", false);
    expect(said(off)).toEqual([". no", "Red no", "Voss -", "Red no"]);
    expect(is(off, "Red")).toBe(false);
    expect(is(off, "Voss")).toBe(true);
    expect(said(turn(off, "Red", true))).toEqual([". -", "Red -", "Voss -", "Red -"]);
    // Another name for the file, that is over, does not stand for it.
    expect(said(turn([{ name: "Red", kind: "nickname", until: "Book 1" }], "Red", false))).toEqual([". no", "Red no"]);
  });

  it("says so only where the kind does not", () => {
    const rows = names("form of address: Sire");
    expect(is(rows, "Sire")).toBe(false);
    const on = turn(rows, "Sire", true);
    expect(said(on)).toEqual(["Sire yes"]);
    expect(said(turn(on, "Sire", false))).toEqual(["Sire -"]);
  });

  it("stays with a name that is over, and with one that becomes that of the file", () => {
    const rows = rowsOf([{ name: "Red", kind: "nickname", underline: "no" as const }]);
    const next = withRow(rows, 0, { name: "Rust", kind: "nickname" }, context("Mara"));
    const kept = withKept(next, replacedBy(rows, next, context("Mara")), "Book 1", context("Mara"));
    expect(kept.find((r) => r.name === "Red")).toMatchObject({ until: "Book 1", underline: "no" });
    const full = rowsOf([{ name: "Mara Voss", kind: "full name", underline: "no" as const }]);
    expect(withRow(full, 1, { name: "Voss", kind: "family name" }, context("Mara Voss"))[0]).toMatchObject({
      name: null,
      kind: "full name",
      underline: "no",
    });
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

describe("the primary name", () => {
  const tim = rowsOf(names("full name: .", "given name: Timothy", "family name: Hale", "nickname: Tim"));
  const file = context("Timothy Hale");

  it("is chosen from what the character can be called by", () => {
    expect(primaryChoices(tim, file)).toEqual(["Timothy Hale", "Tim Hale", "Tim", "Timothy", "Hale"]);
    expect(primaryChoices([], context("The Stranger"))).toEqual(["The Stranger"]);
    // The order is that of the full name.
    const yuki = rowsOf(names("full name: .", "given name: Yuki", "family name: Tanaka", "nickname: Yu"));
    expect(primaryChoices(yuki, context("Tanaka Yuki")).slice(0, 2)).toEqual(["Tanaka Yuki", "Tanaka Yu"]);
  });

  it("names the file, and the full name stays", () => {
    const rows = withPrimary(tim, "Tim Hale", file);
    expect(show(rows)).toEqual(["primary name: .", "full name: Timothy Hale", "given name: Timothy", "family name: Hale", "nickname: Tim"]);
    // Nobody asks for the full name again.
    const now = context("Tim Hale");
    expect(fileNameFor(rows, now)).toBeNull();
    expect(show(withPrimary(rows, "Timothy Hale", now))).toEqual(show(tim));
    expect(show(withPrimary(rows, "Tim", now))[0]).toBe("primary name: .");
    expect(show(withPrimary(rows, "Tim", now))).toHaveLength(5);
  });

  it("can be the given name, although there is a full one", () => {
    const mara = context("Mara");
    const rows = withName(rowsOf([]), "family name", "Voss", mara);
    expect(fileNameFor(rows, mara)).toBe("Mara Voss");
    const kept = withPrimary(rows, "Mara", mara);
    expect(show(kept)).toEqual(["primary name: .", "given name: Mara", "family name: Voss", "full name: Mara Voss"]);
    expect(fileNameFor(kept, mara)).toBeNull();
  });

  it("follows its parts once the user wants that, and ends without them", () => {
    const now = context("Tim Hale");
    const rows = withPrimary(tim, "Tim Hale", file);
    const married = withName(rows, "family name", "Voss", now);
    expect(show(married)).toContain("primary name: Tim Voss");
    expect(show(married)).toContain("full name: Timothy Voss");
    expect(fileNameFor(married, now)).toBe("Tim Voss");
    expect(show(afterRename(married, "Tim Hale", "Tim Voss"))).toEqual([
      "primary name: .",
      "full name: Timothy Voss",
      "given name: Timothy",
      "family name: Voss",
      "nickname: Tim",
    ]);
    const without = withName(rows, "nickname", "", now);
    expect(show(without).filter((n) => n.startsWith("primary"))).toEqual([]);
    expect(fileNameFor(without, now)).toBe("Timothy Hale");
  });

  it("corrects its parts when the file gets another name", () => {
    const now = context("Tim Hale");
    const rows = withPrimary(tim, "Tim Hale", file);
    const corrected = (name: string): string[] => show(withPrimaryCorrected(rows, now, name));
    expect(corrected("Timmy Hale")).toEqual(["primary name: .", "full name: Timothy Hale", "given name: Timothy", "family name: Hale", "nickname: Timmy"]);
    expect(corrected("Tim Voss")).toEqual(["primary name: .", "full name: Timothy Voss", "given name: Timothy", "family name: Voss", "nickname: Tim"]);
    expect(corrected("The Stranger")).toEqual(show(rows));
    const short = withPrimary(tim, "Tim", file);
    expect(show(withPrimaryCorrected(short, context("Tim"), "Timmy"))).toContain("nickname: Timmy");
    // Several words, or "The", are no nickname. A family name can have small words in front.
    for (const name of ["Timothy James Hale", "The Hale", "Tim of Mars Hale"]) expect(corrected(name)).toEqual(show(rows));
    expect(corrected("Tim van Dyke")).toContain("family name: van Dyke");
    expect(show(withPrimaryCorrected(short, context("Tim"), "Tim the Tall"))).toEqual(show(short));
  });

  it("keeps what only the name of the file said", () => {
    const nickname = rowsOf(names("nickname: Sparrow"));
    expect(show(withPrimary(nickname, "Sparrow", context("Mara")))).toEqual(["primary name: .", "nickname: Sparrow", "given name: Mara"]);
    expect(show(withPrimary(nickname, "Sparrow", context("The Keeper")))).toEqual(["primary name: .", "nickname: Sparrow", "-: The Keeper"]);
    // One that the full name has replaced goes.
    const replaced = rowsOf(names("full name: Mara Vane", "given name: Mara", "family name: Vane"));
    expect(show(withPrimary(replaced, "Mara Vane", context("Mara Voss")))).toEqual(["full name: .", "given name: Mara", "family name: Vane"]);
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

describe("the names of a new character", () => {
  const made = (file: string): string => namesForNew(file, titleKind).map((r) => `${r.kind}: ${r.name}`).join(", ");

  it("are those of its file, the given name first", () => {
    expect(made("Mara Voss")).toBe("full name: null, given name: Mara, family name: Voss");
    expect(made("Mara Anne Voss")).toBe("full name: null, given name: Mara, middle name: Anne, family name: Voss");
    expect(made("Captain Mara Voss")).toBe("formal rank: Captain, given name: Mara, family name: Voss, full name: Mara Voss");
    // One word counts as the given name without being written down.
    expect(made("Mara")).toBe("");
    // "The" would be underlined in every text.
    expect(["The Stranger", "the Queen Mother", "Old Tom"].map(made)).toEqual(["", "", ""]);
    expect(made("Theo Voss")).toContain("given name: Theo");
  });

  it("can be swapped, and the full name stays", () => {
    const context: NameContext = { file: "Tanaka Yuki", isCharacter: true, kinds: KINDS, familyFirst: false };
    const before = rowsOf([...namesForNew("Tanaka Yuki", titleKind), { name: "Tanaka Yuki", kind: "legal name" }]);
    const after = withSwapped(before, context);
    const named = (kind: string): string => nameOf(after, kind, context);
    expect([named("given name"), named("family name"), named("full name")]).toEqual(["Yuki", "Tanaka", "Tanaka Yuki"]);
    // What else is built from them follows.
    expect(named("legal name")).toBe("Yuki Tanaka");
    expect(withSwapped(after, context).map((r) => r.name)).toEqual(before.map((r) => r.name));
    expect(withSwapped(rowsOf([]), context)).toEqual([]);
  });

  it("can be swapped if one of them is that of the file", () => {
    const context: NameContext = { file: "Voss", isCharacter: true, kinds: KINDS, familyFirst: false };
    for (const names of [[{ name: "Mara", kind: "family name" }], [{ name: null, kind: "given name" }, { name: "Mara", kind: "family name" }]]) {
      const after = withSwapped(rowsOf(names), context);
      expect([nameOf(after, "given name", context), nameOf(after, "family name", context)]).toEqual(["Mara", "Voss"]);
    }
  });

  it("can be swapped with what is built from the name of the file", () => {
    const context: NameContext = { file: "Mara", isCharacter: true, kinds: KINDS, familyFirst: false };
    const names = [{ name: "Voss", kind: "family name" }, { name: "Red", kind: "nickname" }, { name: "Red Voss", kind: "full nickname" }];
    const after = withSwapped(rowsOf(names), context);
    expect(nameOf(after, "full nickname", context)).toBe("Red Mara");
  });
});
