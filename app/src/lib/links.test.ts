import { describe, expect, it } from "vitest";
import type { FoundEntry, ProjectFile } from "./details";
import { isWritable, partsOf } from "./editor/linking";
import { folderToMake, foldersForNew, isAddress, nameToMake, offersFor, placeIn, placeNear, queryOf, withPlace } from "./links";
import { folder, sampleItems } from "./project.fakes";

const file = (path: string, entry: ProjectFile["entry"] = null): ProjectFile => ({
  path,
  name: path.replace(/^.*\/|\.md$/g, ""),
  group: entry === null ? "publications" : "characters",
  entry,
});
const found = (path: string, more: Partial<FoundEntry> = {}, entry: ProjectFile["entry"] = "character"): FoundEntry => ({
  file: file(path, entry),
  by: null,
  target: file(path).name,
  ...more,
});

describe("what is typed for a link", () => {
  it("has a name, a place and words", () => {
    expect(partsOf("Mara Voss")).toEqual({ name: "Mara Voss", place: "", words: null });
    expect(partsOf(" Mara #Youth |she | her ")).toEqual({ name: "Mara", place: "#Youth", words: "she | her" });
    expect(partsOf("#Youth")).toEqual({ name: "", place: "#Youth", words: null });
    expect(partsOf("Mara|")).toEqual({ name: "Mara", place: "", words: "" });
  });

  it("can be written in brackets, or not", () => {
    expect(["Mara", "a/b#c"].every(isWritable)).toBe(true);
    expect(["", " Mara", "a[b", "a]b", "a|b", "a\\b", "a\nb"].some(isWritable)).toBe(false);
  });

  it("is taken whole in a field of its own if it is a web address", () => {
    const address = "https://a.example/css?f=Lora|Gelasio#b";
    expect(queryOf(` ${address} `)).toEqual({ name: address, place: "", words: null });
    expect(queryOf("Mara#Youth|her")).toEqual({ name: "Mara", place: "#Youth", words: "her" });
  });

  it("keeps the file if a link cannot say the place", () => {
    expect(withPlace("Mara", "#Youth")).toBe("Mara#Youth");
    expect(withPlace("Mara", "#a\\b")).toBe("Mara");
  });

  it("is a web address with one of three beginnings", () => {
    expect(["https://a.example/b#c", "HTTP://a", "mailto:a@b.example"].every(isAddress)).toBe(true);
    expect(["https://", "https", "ftp://a", "javascript:a", "https://a b"].some(isAddress)).toBe(false);
  });
});

describe("the list", () => {
  const shown = (typed: string, all: readonly FoundEntry[], path: string | null = "Publications/One.md"): string[] =>
    offersFor(partsOf(typed), all, path).map((o) =>
      o.what === "file" ? `${o.to}|${o.words}` : o.what === "new" ? `new ${o.name}` : `web ${o.address}`,
    );

  it("has the files and a new entry last", () => {
    const all = [found("C/Mara Voss.md"), found("C/Tom.md", { by: "Marlin" })];
    expect(shown("Mar", all)).toEqual(["Mara Voss|Mara Voss", "Tom|Marlin", "new Mar"]);
    expect(shown("", all)).toEqual(["Mara Voss|Mara Voss", "Tom|Marlin"]);
  });

  it("offers no second entry with a name, but one with the name of a scene", () => {
    expect(shown("mara", [found("C/Mara.md")])).toEqual(["Mara|Mara"]);
    expect(shown("Storm", [found("P/Storm.md", {}, null)])).toEqual(["Storm|Storm", "new Storm"]);
  });

  it("leaves out the file itself and what no link can name", () => {
    const all = [found("Publications/One.md", {}, null), found("C/A[b].md", { target: null })];
    expect(shown("o", all)).toEqual(["new o"]);
    // Outside a project there is nothing to make an entry in.
    expect(shown("o", [found("C/Tom.md")], null)).toEqual([]);
    expect(shown("https://a.example", [], null)).toEqual(["web https://a.example"]);
  });

  it("offers a web address alone", () => {
    expect(shown("https://a.example/b#c", [])).toEqual(["web https://a.example/b#c"]);
  });
});

describe("a file for a link that leads nowhere", () => {
  it("gets the name in the link, without a place or an ending", () => {
    expect(nameToMake("Ada#Youth")).toBe("Ada");
    expect(nameToMake("Compendium/Characters/Major/Ada.md")).toBe("Ada");
    expect([placeIn("Ada#Youth#Home"), placeIn("Ada")]).toEqual(["#Youth#Home", ""]);
  });

  it("goes into a folder of the Compendium, or another one if that is asked for", () => {
    const characters = folder("Compendium/Characters", [folder("Compendium/Characters/Major")], true);
    const items = [...sampleItems(), folder("Compendium", [characters], true)];
    const entries = foldersForNew(items, "compendium", false);
    expect(entries.length).toBeGreaterThan(0);
    expect(entries.every((f) => f.path.startsWith("Compendium/") && !f.isHere)).toBe(true);
    expect(Math.min(...entries.map((f) => f.level))).toBe(1);
    const all = foldersForNew(items, "Compendium", true);
    expect(all.slice(0, entries.length)).toEqual(entries);
    const paths = all.map((f) => f.path);
    expect(paths).toContain("Publications/One");
    expect(paths.some((p) => p === "Compendium" || p.startsWith("Archive"))).toBe(false);
    expect(folderToMake("publications/one/Ada#a", all)).toBe("Publications/One");
    expect([folderToMake("Ada", all), folderToMake("Gone/Ada", all)]).toEqual([null, null]);
  });
});

describe("what shows next to the text", () => {
  const near = (left: number, top: number): number[] => {
    const at = placeNear({ left, top, right: left + 10, bottom: top + 20 }, { width: 100, height: 50 }, { width: 400, height: 300 });
    return [at.left, at.top];
  };

  it("is under it, or above it, and always in the window", () => {
    expect(near(50, 100)).toEqual([50, 124]);
    expect(near(50, 250)).toEqual([50, 196]);
    expect(near(390, 100)).toEqual([296, 124]);
    expect(near(-30, -100)).toEqual([4, 4]);
  });
});
