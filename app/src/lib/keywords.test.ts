import { describe, expect, it } from "vitest";
import type { FileLinks, FoundEntry, LinkRow, ProjectFile, RelationRow } from "./details";
import { firstOnes, mentionsFrom } from "./editor/mentions";
import { unlinked } from "./keywords";

const file = (name: string): ProjectFile => ({ path: `Research/${name}.md`, name, group: "research", entry: null });
const entry = (name: string): FoundEntry => ({ file: file(name), by: null, target: name });

describe("mentions", () => {
  it("are read from what the engine gives", () => {
    expect(mentionsFrom(7, [1, 5, 2, 0, 3, 9, 12, 1, 3])).toEqual([
      { block: 7, start: 1, end: 5, entries: [0, 3] },
      { block: 7, start: 9, end: 12, entries: [3] },
    ]);
    expect(mentionsFrom(7, [])).toEqual([]);
  });

  it("count as the first while one of their entries is new", () => {
    const all = mentionsFrom(1, [0, 1, 1, 0, 2, 3, 2, 0, 1, 4, 5, 1, 1, 6, 7, 1, 2]);
    const seen = new Set<number>();
    expect(firstOnes(all, seen).map((m) => m.start)).toEqual([0, 2, 6]);
    expect(firstOnes(all, seen)).toEqual([]);
  });

  it("are listed apart from links", () => {
    const row = (name: string) => ({ file: file(name) }) as LinkRow;
    const relation = (name: string, own: string[], other: string | null) => ({ file: file(name), own, other }) as unknown as RelationRow;
    const links = {
      to: [{ group: "research", rows: [row("Ada")] }],
      from: [{ group: "research", rows: [row("Storm")] }],
      relations: [relation("Tom", ["Tom"], null), relation("Eve", [], "friend of")],
      lost: [],
    } as unknown as FileLinks;
    const all = ["Ada", "Storm", "Tom", "Eve"];
    const { entries, from } = unlinked({ entries: all.map(entry), from: all.map(file) }, links);
    expect(entries.map((e) => e.file.name)).toEqual(["Storm", "Eve"]);
    expect(from.map((f) => f.name)).toEqual(["Ada", "Tom"]);
  });
});
