import { describe, expect, it } from "vitest";
import {
  chosenItems,
  deleteQuestion,
  destinations,
  dropAt,
  findItem,
  foldersAbove,
  foldersOpenAtFirst,
  fullPath,
  keepItems,
  keepRows,
  neighbourOf,
  noticeOf,
  partsOf,
  NOTHING,
  placeAfter,
  placeForNew,
  placeIn,
  possible,
  rowsOf,
  selecting,
  stepTo,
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

describe("the rows in the page", () => {
  const rows = rowsOf(sampleItems(), new Set(["Publications", "Publications/One", "Publications/One/Part"]));
  /** The parts in short: the names of the rows, and how many are left out. */
  const short = (from: number, to: number, keep: number[] = []): string =>
    partsOf(rows, from, to, keep)
      .map((part) => (part.row ? (part.row.item?.name ?? "") : `(${part.rows})`))
      .join(" ");
  const names = rows.map((row) => row.item?.name ?? "");

  it("are all there when they fit", () => {
    expect(short(0, rows.length)).toBe(names.join(" "));
    expect(short(-5, 1000, [2, 400, -1])).toBe(names.join(" "));
    expect(partsOf([], 0, 10, [0])).toEqual([]);
  });

  it("leave room for the others", () => {
    expect(rows.length).toBeGreaterThan(7);
    expect(short(2, 4)).toBe(`(2) ${names[2]} ${names[3]} (${rows.length - 4})`);
    expect(short(0, 2)).toBe(`${names[0]} ${names[1]} (${rows.length - 2})`);
    expect(short(rows.length - 1, rows.length + 9)).toBe(`(${rows.length - 1}) ${names.at(-1)}`);
    expect(short(4, 4)).toBe(`(${rows.length})`);
  });

  it("keep some wherever they are", () => {
    expect(short(2, 4, [0, 6])).toBe(`${names[0]} (1) ${names[2]} ${names[3]} (2) ${names[6]} (${rows.length - 7})`);
    // Next to the others, in them, twice, and not there at all.
    expect(short(2, 4, [4, 1])).toBe(`(1) ${names[1]} ${names[2]} ${names[3]} ${names[4]} (${rows.length - 5})`);
    expect(short(2, 4, [3, 3, 2, rows.length])).toBe(short(2, 4));
    expect(short(2, 4, [rows.length - 1])).toBe(`(2) ${names[2]} ${names[3]} (${rows.length - 5}) ${names.at(-1)}`);
  });

  it("are the same ones as before", () => {
    const first = partsOf(rows, 2, 5, []);
    const then = partsOf(rows, 3, 6, [0]);
    expect(then.find((part) => part.row === rows[3])).toBe(first.find((part) => part.row === rows[3]));
  });

  it("name the room, so that it is found again", () => {
    const keys = partsOf(rows, 2, 4, [6]).flatMap((part) => (part.row ? [] : [part.key]));
    expect(keys).toEqual(["/gap/0", "/gap/1", "/gap/2"]);
  });
});

describe("a tree that is read again", () => {
  const all = new Set(["Publications", "Publications/One", "Publications/One/Part", "Research", "Archive"]);
  /** The tree with an item changed. */
  const changed = (path: string, to: (item: ProjectItem) => ProjectItem): ProjectItem[] => {
    const inside = (list: readonly ProjectItem[]): ProjectItem[] =>
      list.map((i) => (i.path === path ? to(i) : { ...i, items: inside(i.items) }));
    return inside(sampleItems());
  };

  it("stays the same where nothing has changed", () => {
    expect(keepItems(items, sampleItems())).toBe(items);
    const now = changed("Publications/One", (i) => ({ ...i, items: i.items.slice(1) }));
    const kept = keepItems(items, now);
    expect(kept).toEqual(now);
    expect(findItem(kept, "Publications")).not.toBe(findItem(items, "Publications"));
    expect(findItem(kept, "Research")).toBe(findItem(items, "Research"));
    expect(findItem(kept, "Publications/One/Part")).toBe(findItem(items, "Publications/One/Part"));
  });

  it("notices every change", () => {
    const changes: ((item: ProjectItem) => ProjectItem)[] = [
      (i) => ({ ...i, name: "Other" }),
      (i) => ({ ...i, kind: "folderLink" }),
      (i) => ({ ...i, fixed: !i.fixed }),
      (i) => ({ ...i, problems: ["order"] }),
      (i) => ({ ...i, path: "Publications/Two" }),
      (i) => ({ ...i, items: [...i.items].reverse() }),
      (i) => ({ ...i, items: [] }),
    ];
    for (const change of changes) {
      const now = changed("Publications/One", change);
      expect(keepItems(items, now)).toEqual(now);
    }
  });

  it("keeps the rows that look the same", () => {
    const old = rowsOf(items, all);
    expect(keepRows(old, rowsOf(items, all)).every((row, i) => row === old[i])).toBe(true);
    const now = rowsOf(keepItems(items, changed("Publications/One", (i) => ({ ...i, items: i.items.slice(1) }))), all);
    const kept = keepRows(old, now);
    expect(kept).toEqual(now);
    const at = (rows: typeof old, path: string) => rows.find((r) => r.item?.path === path);
    expect(at(kept, "Research")).toBe(at(old, "Research"));
    // It is the first one now.
    expect(at(kept, "Publications/One/Part")).not.toBe(at(old, "Publications/One/Part"));
    const closed = rowsOf(items, new Set());
    expect(keepRows(old, closed)).toEqual(closed);
    // The field for a name is among them.
    const naming = rowsOf(items, all, { folder: "Research", after: null });
    expect(keepRows(old, naming)).toEqual(naming);
    expect(keepRows(naming, old)).toEqual(old);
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
    expect(can("Publications/One")).toBe("rename moveTo archive remove sort");
    expect(can(START)).toBe("openAcross rename moveTo moveDown archive remove");
    expect(can(START, PART)).toBe("moveTo moveDown archive remove");
    expect(can(START, "Research")).toBe("");
    expect(can("Archive/Old.md")).toBe("openAcross rename moveTo restore remove");
    // In the Archive nothing has a place of its own.
    const archived = [folder("Archive", [text("Archive/A.md"), text("Archive/B.md")], true)];
    const both = possible(archived, archived[0]?.items.slice(1) ?? []);
    expect(both).toMatchObject({ moveTo: true, moveUp: false, moveDown: false });
    expect(can("Archive/Old.md", START)).toBe("moveTo remove");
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
  const done = (more: Partial<Done>): Done => ({ moved: [], failed: null, unordered: [], untitled: [], unrecorded: false, unlinked: [], unrenamed: [], moments: null, momentsIn: null, links: [], work: null, written: [], stayed: [], undo: null, ...more });

  it("tells where things are after it", () => {
    const moved = done({ moved: [["", "a/new.md"], ["a/b", "a/c"], ["a/x.md", ""]] });
    const now = (path: string) => placeAfter(moved, path);
    expect([now("a/b"), now("a/b/d.md"), now("a/bc"), now("a/x.md")]).toEqual(["a/c", "a/c/d.md", "a/bc", null]);
  });

  it("says what did not work", () => {
    expect(noticeOf(done({}), items)).toBeNull();
    const files = Array.from({ length: 7 }, (_, i) => `x/${i}.md`);
    expect(noticeOf(done({ unlinked: files }), items)).toContain("0.md, 1.md, 2.md, 3.md, 4.md and 2 more.");
    const text = noticeOf(done({ unordered: ["", "Publications/One"], untitled: ["Publications/One/End.md"] }), items);
    expect(text).toContain("called End? now");
    expect(text).toContain("order in the project could");
    expect(text).toContain("order in One could");
    expect(text).not.toContain("Archive");
    expect(noticeOf(done({ unrecorded: true }), items)).toContain("where archived items came from");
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
        { path: "/Saga/Research/a.md", half: 0 as const, temporary: true, spot },
        { path: "/b.md", half: 1 as const, temporary: false, spot: null },
      ],
      active: 0,
      beside: 1,
      folders: ["Research"],
      whole: true,
      closed: ["Publications/One/Part"],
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
      whole: "yes",
      closed: "b",
    }, "/");
    expect(read).toEqual({
      tabs: [
        { path: "/a", half: 0, temporary: false, spot: { caret: { block: 0, offset: 0 }, top: { block: 0, part: 0, gap: 0 } } },
      ],
      active: -1,
      beside: -1,
      folders: ["a"],
      whole: false,
      closed: [],
    });
  });
});

describe("moving", () => {
  const [ONE, PART, START, END] = ["Publications/One", "Publications/One/Part", "Publications/One/Start.md", "Publications/One/End.md"];
  const all = new Set(["Publications", ONE, PART, "Research", "Archive"]);
  const rows = rowsOf(items, all);
  const found = (paths: string[]): ProjectItem[] => paths.flatMap((p) => findItem(items, p) ?? []);

  it("goes one place up or down in the folder", () => {
    const step = (way: "up" | "down", ...paths: string[]) => stepTo(items, found(paths), way);
    expect(step("up", START)).toBeNull();
    expect(step("up", PART)).toEqual({ folder: ONE, place: "first" });
    expect(step("up", END)).toEqual({ folder: ONE, place: { after: START } });
    expect(step("down", START)).toEqual({ folder: ONE, place: { after: PART } });
    expect(step("down", END)).toBeNull();
    expect(step("down", START, PART)).toEqual({ folder: ONE, place: { after: END } });
    // Those that are apart come together.
    expect(step("up", START, END)).toEqual({ folder: ONE, place: "first" });
    expect(step("down", START, END)).toEqual({ folder: ONE, place: { after: PART } });
    expect(step("up", START, "Archive/Old.md")).toBeNull();
    expect(step("up", "Research")).toBeNull();
    expect(step("up")).toBeNull();
  });

  const drop = (moved: string[], path: string, part: number, level = 9) =>
    dropAt(items, rows, moved, { path, part, level });

  it("lands between two items, or in a folder", () => {
    expect(drop([END], START, 0.2)).toEqual({
      to: { folder: ONE, place: "first" },
      line: { edge: "above", level: 3 },
      path: START,
    });
    expect(drop([END], START, 0.8)?.to).toEqual({ folder: ONE, place: { after: START } });
    expect(drop([END], PART, 0.5)).toEqual({ to: { folder: PART, place: null }, line: null, path: PART });
    // Under an open folder it is the first in it.
    expect(drop([END], PART, 0.9)).toMatchObject({ to: { folder: PART, place: "first" }, line: { level: 4 } });
    expect(drop([START], "Research", 0.1)?.to).toEqual({ folder: "Research", place: null });
    expect(drop([START, `${PART}/In.md`], ONE, 0.5)?.to.folder).toBe(ONE);
  });

  it("lands behind a folder with the mouse further left", () => {
    const inside = `${PART}/In.md`;
    expect(drop([START], inside, 0.9, 4)).toMatchObject({ to: { folder: PART, place: { after: inside } }, line: { level: 4 } });
    expect(drop([START], inside, 0.9, 3)).toMatchObject({ to: { folder: ONE, place: { after: PART } }, line: { level: 3 } });
    // Not further than the next row.
    expect(drop([START], inside, 0.9, 1)).toMatchObject({ line: { level: 3 } });
    // Behind the last one of the manuscript, but not behind the project's own folder.
    expect(drop([START], END, 0.9, 1)).toMatchObject({ to: { folder: "Publications", place: { after: ONE } }, line: { level: 2 } });
  });

  it("does nothing where nothing would change, or in itself", () => {
    expect(drop([START], START, 0.2)).toBeNull();
    expect(drop([START], PART, 0.1)).toBeNull();
    expect(drop([START], ONE, 0.5)).toBeNull();
    expect(drop([PART], PART, 0.5)).toBeNull();
    expect(drop([PART], `${PART}/In.md`, 0.2)).toBeNull();
    expect(drop([START], "gone", 0.2)).toBeNull();
  });

  it("goes to the Archive without a place", () => {
    expect(drop([START], "Archive/Old.md", 0.2)).toEqual({ to: { folder: "Archive", place: null }, line: null, path: "Archive" });
    expect(drop(["Archive/Old.md"], "Archive", 0.5)).toBeNull();
  });

  it("offers the folders that are not moved themselves", () => {
    expect(destinations(items, found([START]))).toEqual([
      { path: "Publications", name: "Publications", level: 1, within: "", isHere: false },
      { path: ONE, name: "One", level: 2, within: "Publications", isHere: true },
      { path: PART, name: "Part", level: 3, within: "Publications › One", isHere: false },
      { path: "Research", name: "Research", level: 1, within: "", isHere: false },
    ]);
    expect(destinations(items, found([ONE])).map((d) => d.path)).toEqual(["Publications", "Research"]);
  });

  it("finds an item that went out of a folder that moved too", () => {
    const moved = [["a", "b/a"], ["a/x.md", "c/x.md"]] as const;
    const done: Done = { moved, failed: null, unordered: [], untitled: [], unrecorded: false, unlinked: [], unrenamed: [], moments: null, momentsIn: null, links: [], work: null, written: [], stayed: [], undo: null };
    expect(placeAfter(done, "a/x.md")).toBe("c/x.md");
    expect(placeAfter(done, "a/y.md")).toBe("b/a/y.md");
  });
});
