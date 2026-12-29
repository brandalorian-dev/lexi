import { describe, expect, it } from "vitest";
import { isAssigned, linksOf, wordsIn, type FileGroup, type LinkTarget, type Lookup, type RowGroup } from "./details";

const file = (name: string, group: FileGroup = "characters") => ({ path: `${group}/${name}.md`, name, group });
const to = (name: string, group?: FileGroup): LinkTarget => ({ leads: "to", file: file(name, group) });
const lookup = (targets: LinkTarget[], from: Lookup["from"] = []): Lookup => ({ isText: true, isEntry: false, targets, from });
const link = (target: string, kind: string | null = null) => ({ target, kind });
const show = (groups: readonly RowGroup[]): string[] =>
  groups.map(({ group, rows }) => {
    const row = (r: (typeof rows)[number]): string => {
      const where = [r.own.length > 0 ? `own ${r.own.join("+")}` : "", r.other ? "other" : ""].filter((w) => w);
      return `${r.file.name}${r.kind === null ? "" : ` (${r.kind})`} ${isAssigned(r) ? where.join(" and ") : "in the text"}`;
    };
    return `${group}: ${rows.map(row).join(", ")}`;
  });

describe("linksOf", () => {
  it("groups files by their type, each once for each kind", () => {
    const links = [link("Harbour"), link("Mara"), link("mara"), link("Mara", "friend of")];
    const targets = [to("Harbour", "settings"), to("Mara"), to("Mara"), to("Mara"), to("Mara"), to("Tom"), to("Me", "research")];
    const found = linksOf("research/Me.md", links, ["Mara", "Tom", "Me"], lookup(targets));
    expect(show(found.to)).toEqual([
      "characters: Mara own Mara+mara, Mara (friend of) own Mara, Tom in the text",
      "settings: Harbour own Harbour",
    ]);
    expect(found.from).toEqual([]);
  });

  it("shows a link once that both files have", () => {
    const links = [link("Mara"), link("Tom", "friend of")];
    const from = [
      { file: file("Mara"), kinds: [null, null], inText: true },
      { file: file("Tom"), kinds: ["enemy of"], inText: false },
      { file: file("Storm", "publications"), kinds: [], inText: true },
    ];
    const found = linksOf("research/Me.md", links, [], lookup([to("Mara"), to("Tom")], from));
    expect(show(found.to)).toEqual(["characters: Mara own Mara and other, Tom (friend of) own Tom"]);
    expect(show(found.from)).toEqual(["characters: Mara in the text, Tom (enemy of) other", "publications: Storm in the text"]);
    // One that is only in the text here is another one.
    const other = linksOf("research/Me.md", [], ["Mara"], lookup([to("Mara")], from.slice(0, 1)));
    expect(show(other.to)).toEqual(["characters: Mara in the text"]);
    expect(show(other.from)).toEqual(["characters: Mara other"]);
  });

  it("names those that lead nowhere", () => {
    const targets: LinkTarget[] = [{ leads: "nowhere" }, { leads: "unclear" }, { leads: "here" }, { leads: "nowhere" }];
    const found = linksOf("a.md", [link("Gone"), link("Two"), link("#Here")], ["Gone"], lookup(targets));
    expect(found.lost).toEqual([
      { target: "Gone", kind: null, unclear: false, own: true },
      { target: "Two", kind: null, unclear: true, own: true },
    ]);
    expect(found.to).toEqual([]);
  });
});

it("wordsIn separates words", () => {
  expect(wordsIn(" a b, c,\n,d ")).toEqual(["a b", "c", "d"]);
  expect(wordsIn(" , ")).toEqual([]);
});
