import { describe, expect, it } from "vitest";
import {
  findItem,
  foldersAbove,
  foldersOpenAtFirst,
  fullPath,
  placeForNew,
  placeIn,
  rowsOf,
  treeStep,
} from "./project";
import { folder, sampleItems, text } from "./project.fakes";
import { readSession } from "./session";

const items = sampleItems();
const names = (open: string[], naming: Parameters<typeof rowsOf>[2] = null): string[] =>
  rowsOf(items, new Set(open), naming).map((r) => "  ".repeat(r.level - 1) + (r.item?.name ?? "…"));

describe("places", () => {
  it("become paths and back, on both systems", () => {
    for (const [root, path] of [
      ["/home/me/Saga", "/home/me/Saga/Research/a.md"],
      ["/", "/Research/a.md"],
      ["C:\\Books\\Saga", "C:\\Books\\Saga\\Research\\a.md"],
      ["C:\\", "C:\\Research\\a.md"],
      ["\\\\server\\books\\", "\\\\server\\books\\Research\\a.md"],
    ] as const) {
      expect(fullPath(root, "Research/a.md")).toBe(path);
      expect(placeIn(root, path)).toBe("Research/a.md");
    }
    expect(placeIn("C:\\Books\\Saga", "c:/books/saga/A.md")).toBe("A.md");
    expect(placeIn("/home/me/Saga", "/home/me/saga/A.md")).toBeNull();
    expect(placeIn("/home/me/Saga", "/home/me/Saga 2/A.md")).toBeNull();
    expect(placeIn("/a", "/a/with\\it.md")).toBe("with\\it.md");
    expect(foldersAbove("a/b/c.md")).toEqual(["a", "a/b"]);
  });
});

describe("the tree", () => {
  it("shows what is in the open folders", () => {
    expect(names([])).toEqual(["Publications", "Research", "Archive"]);
    expect(names(["Publications", "Publications/One/Part"])).toEqual(["Publications", "  One", "Research", "Archive"]);
    expect(names(foldersOpenAtFirst(items))).toEqual([
      "Publications",
      "  One",
      "    Start",
      "    Part",
      "    End?",
      "Research",
      "Archive",
    ]);
    expect(findItem(items, "Publications/One/Part/In.md")?.name).toBe("In");
    expect(findItem(items, "Publications/On")).toBeNull();
  });

  it("puts the field for a new name where the file will be", () => {
    const open = ["Publications", "Publications/One", "Publications/One/Part"];
    const at = (selected: string | null): string[] => names(open, placeForNew(items, selected));
    expect(at("Publications/One/Start.md").slice(2, 4)).toEqual(["    Start", "    …"]);
    expect(at("Publications/One/Part").slice(3, 6)).toEqual(["    Part", "      In", "      …"]);
    // Without a place of its own it goes into the manuscript.
    for (const selected of [null, "Archive", "Archive/Old.md", "Publications/gone.md"]) {
      expect(at(selected).slice(5, 8)).toEqual(["    End?", "    …", "Research"]);
    }
    expect(names(["Research"], placeForNew(items, "Research"))).toEqual(["Publications", "Research", "  …", "Archive"]);
    // Behind a folder with everything in it.
    expect(names(open, { folder: "Publications/One", after: "Publications/One/Part" }).slice(3, 6)).toEqual([
      "    Part",
      "      In",
      "    …",
    ]);
    expect(placeForNew([folder("Publications", [text("Publications/a.md")])], null).folder).toBe("Publications");
  });

  it("is walked through with the arrow keys", () => {
    const rows = rowsOf(items, new Set(["Publications", "Publications/One"]));
    const step = (at: string | null, key: string) => treeStep(rows, at, key);
    expect(step("Publications", "ArrowDown")).toEqual({ go: "Publications/One" });
    expect(step("Publications", "ArrowUp")).toBeNull();
    expect(step("Publications", "ArrowRight")).toEqual({ go: "Publications/One" });
    expect(step("Publications", "ArrowLeft")).toEqual({ toggle: "Publications" });
    expect(step("Publications/One/Part", "ArrowRight")).toEqual({ toggle: "Publications/One/Part" });
    expect(step("Publications/One/Part", "ArrowLeft")).toEqual({ go: "Publications/One" });
    expect(step("Publications/One/Start.md", "ArrowRight")).toBeNull();
    expect(step("Research", "Home")).toEqual({ go: "Publications" });
    expect(step("Research", "End")).toEqual({ go: "Archive" });
    expect(step("Archive", "ArrowDown")).toBeNull();
    expect(step("Research", "ArrowLeft")).toBeNull();
    expect(step("Research", "x")).toBeNull();
  });
});

describe("a kept session", () => {
  it("is read back as it was", () => {
    const spot = { caret: { block: 3, offset: 4 }, top: { block: 1, part: 0.5, gap: -8 } };
    const session = { tabs: [{ path: "/a.md", temporary: true, spot }], active: 0, folders: ["Research"] };
    expect(readSession(JSON.parse(JSON.stringify(session)))).toEqual(session);
  });

  it("is no danger if it is damaged", () => {
    for (const value of [null, undefined, 1, "x", [], {}, { tabs: [] }]) expect(readSession(value)).toBeNull();
    const read = readSession({
      tabs: [null, { path: 1 }, { path: "/a", spot: { caret: { block: -1, offset: "x" }, top: 5 } }],
      active: "0",
      folders: [1, "a"],
    });
    expect(read).toEqual({
      tabs: [
        { path: "/a", temporary: false, spot: { caret: { block: 0, offset: 0 }, top: { block: 0, part: 0, gap: 0 } } },
      ],
      active: -1,
      folders: ["a"],
    });
  });
});
