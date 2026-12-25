import { describe, expect, it } from "vitest";
import {
  chosenItems,
  deleteQuestion,
  findItem,
  foldersAbove,
  foldersOpenAtFirst,
  fullPath,
  neighbourOf,
  noticeOf,
  NOTHING,
  placeAfter,
  placeForNew,
  placeIn,
  possible,
  rowsOf,
  selecting,
  treeStep,
  type Done,
  type ProjectItem,
  type Selecting,
} from "./project";
import { folder, sampleItems, text } from "./project.fakes";
import { readSession, storedSession } from "./session";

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
    expect(placeForNew([folder("Publications", [text("Publications/a.md")], true)], null)?.folder).toBe("Publications");
  });

  it("knows the project's folders in any case, and when they are not there", () => {
    const items = [
      folder("publications", [folder("publications/One")], true),
      folder("archive", [text("archive/Old.md")], true),
    ];
    expect(foldersOpenAtFirst(items)).toEqual(["publications", "publications/One"]);
    for (const selected of [null, "archive", "archive/Old.md"]) {
      expect(placeForNew(items, selected)).toEqual({ folder: "publications/One", after: null });
    }
    // A link in place of the folder, and a file that has its name.
    const link: ProjectItem = { ...folder("Publications", [], true), kind: "folderLink" };
    expect(placeForNew([link], null)).toBeNull();
    expect(placeForNew([{ ...text("Publications"), kind: "other" }], null)).toBeNull();
    expect(foldersOpenAtFirst([link])).toEqual([]);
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

describe("selecting", () => {
  const rows = rowsOf(items, new Set(["Publications", "Publications/One", "Archive"]));
  const [START, PART, END] = ["Start.md", "Part", "End.md"].map((n) => `Publications/One/${n}`) as [string, string, string];
  const after = (...steps: Array<[Selecting, string]>) =>
    steps.reduce((s, [how, path]) => selecting(s, how, path, rows), NOTHING);

  it("takes one, several or a range", () => {
    expect(after(["alone", START], ["alone", END])).toEqual({ items: new Set([END]), current: END, anchor: END });
    const two = after(["alone", START], ["toggle", END]);
    expect([...two.items]).toEqual([START, END]);
    expect([...selecting(two, "toggle", START, rows).items]).toEqual([END]);
    // A range goes both ways from where it began.
    expect([...after(["alone", PART], ["range", END]).items]).toEqual([PART, END]);
    const back = after(["alone", PART], ["range", END], ["range", START]);
    expect(back).toMatchObject({ items: new Set([START, PART]), current: START, anchor: PART });
    expect([...after(["range", END]).items]).toEqual([END]);
    // Only going there selects nothing.
    expect(after(["alone", START], ["go", END])).toEqual({ items: new Set([START]), current: END, anchor: START });
  });

  it("gives the items from top to bottom, each once", () => {
    const chosen = after(["alone", END], ["toggle", "Publications/One"], ["toggle", "Archive/Old.md"]);
    expect(chosenItems(rows, chosen).map((i) => i.name)).toEqual(["One", "Old"]);
  });

  it("tells what can be done", () => {
    const can = (...paths: string[]): string =>
      Object.entries(possible(items, paths.flatMap((p) => findItem(items, p) ?? [])))
        .filter(([, is]) => is)
        .map(([name]) => name)
        .join(" ");
    expect(can()).toBe("");
    expect(can("Research")).toBe("");
    expect(can(START)).toBe("rename archive remove");
    expect(can(START, PART)).toBe("archive remove");
    expect(can(START, "Research")).toBe("");
    expect(can("Archive/Old.md")).toBe("rename restore remove");
    expect(can("Archive/Old.md", START)).toBe("remove");
  });

  it("goes on with a neighbour of what is gone", () => {
    expect(neighbourOf(rows, [START])).toBe(PART);
    expect(neighbourOf(rows, [START, PART])).toBe(END);
    expect(neighbourOf(rows, [END])).toBe(PART);
    expect(neighbourOf(rows, [START, PART, END])).toBe("Publications/One");
    expect(neighbourOf(rows, ["Publications/One"])).toBe("Publications");
    expect(neighbourOf(rows, ["gone"])).toBeNull();
  });
});

describe("an operation", () => {
  const done = (more: Partial<Done>): Done => ({ moved: [], failed: null, unordered: [], untitled: [], ...more });

  it("tells where things are after it", () => {
    const moved = done({ moved: [["", "a/new.md"], ["a/b", "a/c"], ["a/x.md", ""]] });
    const now = (path: string) => placeAfter(moved, path);
    expect([now("a/b"), now("a/b/d.md"), now("a/bc"), now("a/x.md")]).toEqual(["a/c", "a/c/d.md", "a/bc", null]);
  });

  it("says what did not work", () => {
    expect(noticeOf(done({}), items)).toBeNull();
    const text = noticeOf(done({ unordered: ["", "Publications/One"], untitled: ["Publications/One/End.md"] }), items);
    expect(text).toContain("called End? now");
    expect(text).toContain("order in the project could");
    expect(text).toContain("order in One could");
  });

  it("names what is deleted", () => {
    const at = (path: string): ProjectItem => findItem(items, path) as ProjectItem;
    expect(deleteQuestion([at("Publications/One/Start.md")])).toEqual({
      title: "Delete Start?",
      text: "It goes to the recycle bin.",
    });
    expect(deleteQuestion([at("Publications/One")]).text).toContain("the 3 files in it");
    const several = [at("Publications/One/Part"), ...[1, 2, 3, 4, 5].map((n) => text(`${n}.md`))];
    expect(deleteQuestion(several)).toEqual({
      title: "Delete 6 items?",
      text: "These go to the recycle bin: Part (with 1 file), 1, 2, 3, 4 and 1 more.",
    });
  });
});

describe("a kept session", () => {
  it("is read back as it was", () => {
    const spot = { caret: { block: 3, offset: 4 }, top: { block: 1, part: 0.5, gap: -8 } };
    const session = {
      tabs: [
        { path: "/Saga/Research/a.md", temporary: true, spot },
        { path: "/b.md", temporary: false, spot: null },
      ],
      active: 0, folders: ["Research"],
    };
    const kept = JSON.stringify(storedSession(session, "/Saga"));
    expect(readSession(JSON.parse(kept), "/Saga")).toEqual(session);
    // The project was opened by another path.
    const moved = readSession(JSON.parse(kept), "\\\\server\\Saga");
    expect(moved?.tabs.map((t) => t.path)).toEqual(["\\\\server\\Saga\\Research\\a.md", "/b.md"]);
  });

  it("is no danger if it is damaged", () => {
    for (const value of [null, undefined, 1, "x", [], {}, { tabs: [] }]) expect(readSession(value, "/")).toBeNull();
    const read = readSession({
      tabs: [null, { path: 1 }, { path: "/a", spot: { caret: { block: -1, offset: "x" }, top: 5 } }],
      active: "0",
      folders: [1, "a"],
    }, "/");
    expect(read).toEqual({
      tabs: [
        { path: "/a", temporary: false, spot: { caret: { block: 0, offset: 0 }, top: { block: 0, part: 0, gap: 0 } } },
      ],
      active: -1,
      folders: ["a"],
    });
  });
});
