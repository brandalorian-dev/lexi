import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { StyleValues } from "./engine";
import { AUTOSAVE_IDLE_MS, AUTOSAVE_LATEST_MS, COPY_AFTER_MS, FileError, type Along, type Question } from "./files";
import { FakeCopies, FakeDisk, FakeView } from "./files.fakes";
import { LOOK_AGAIN_MS, NO_TABS, Tabs, type HalfState, type TabsState } from "./tabs";

function setup(defaultsFor?: (path: string | null) => StyleValues, isEntry?: (path: string) => boolean) {
  const disk = new FakeDisk();
  const copies = new FakeCopies();
  const asked: Array<{ question: Question; shown: string | undefined }> = [];
  const answers: Array<string | null> = [];
  const made: FakeView[] = [];
  const pages: [FakeView | null, FakeView | null] = [null, null];
  /** Whether each document that the left page has shown was to get the focus. */
  const focuses: boolean[] = [];
  /** Whether the view was new, each time that one was to get the focus. */
  const viewFocuses: boolean[] = [];
  let state: TabsState = NO_TABS;
  const tabs = new Tabs<FakeView>(
    [
      {
        show(document, isFocused) {
          pages[0] = document;
          if (document) focuses.push(isFocused);
        },
      },
      {  show: (document) => (pages[1] = document) },
    ],
    () => {
      const view = new FakeView();
      made.push(view);
      return view;
    },
    disk,
    async (question) => {
      asked.push({ question, shown: state.active?.file.name });
      if (answers.length === 0) throw new Error(`unexpected question: ${question.title}`);
      return answers.shift() as never;
    },
    (s) => (state = s),
    copies,
    defaultsFor,
    (_half, isNew) => viewFocuses.push(isNew),
    isEntry,
  );
  const view = (): FakeView => {
    const shown = pages[state.half];
    if (!shown) throw new Error("no document is shown");
    return shown;
  };
  /** The names in the row, the shown one in brackets and a temporary one with a ~. */
  const row = (): string =>
    state.halves.map(rowOf).filter(Boolean).join(" | ");
  const rowOf = ({ tabs, active }: HalfState): string =>
    tabs
      .map((t) => (t.temporary ? "~" : "") + t.file.name)
      .map((name, i) => (tabs[i] === active ? `[${name}]` : name))
      .join(" ");
  const id = (name: string): number => state.tabs.find((t) => t.file.name === name)?.id ?? -1;
  for (const name of ["a", "b", "c"]) disk.files.set(`/${name}.md`, `text of ${name}`);
  const open = async (...names: string[]): Promise<void> => {
    for (const name of names) await tabs.openNamed(`/${name}.md`);
  };
  return { disk, copies, tabs, asked, answers, made, view, row, id, open, state: () => state, page: () => pages[state.half], pages, focuses, viewFocuses };
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("a command given while a file opens", () => {
  it("runs after it, about the tab that was shown", async () => {
    const t = setup();
    await t.open("a");
    await t.tabs.openNamed("/b.md", true);
    // The second click of a double click, and F4 before it is done.
    await Promise.all([t.tabs.openNamed("/b.md"), t.tabs.moveAcross()]);
    expect(t.row()).toBe("[a.md] | [b.md]");
    await Promise.all([t.tabs.openNamed("/c.md"), t.tabs.closeTab()]);
    expect(t.row()).toBe("[a.md] | [c.md]");
    t.view().type("!");
    await Promise.all([t.tabs.openNamed("/b.md"), t.tabs.save()]);
    expect(t.row()).toBe("[a.md] | c.md [b.md]");
    expect(t.disk.files.get("/c.md")).toBe("text of c!");
  });

  it("runs once, however often it was given", async () => {
    const t = setup();
    await t.open("a", "b");
    await t.tabs.show(t.id("a.md"));
    const opening = t.tabs.openNamed("/c.md");
    await Promise.all([opening, t.tabs.nextTab(), t.tabs.nextTab(), t.tabs.nextTab()]);
    expect(t.row()).toBe("a.md c.md [b.md]");
  });

  it("closes the window", async () => {
    const t = setup();
    const opening = t.tabs.openNamed("/a.md");
    expect(await t.tabs.mayClose()).toBe(true);
    await opening;
    expect(t.row()).toBe("[a.md]");
  });

  it("is ignored while Lexi waits for the user", async () => {
    const t = setup();
    await t.open("a");
    let during: Promise<void> | undefined;
    t.disk.during = () => (during = t.tabs.newFile());
    t.disk.picked = "/b.md";
    await t.tabs.open();
    await during;
    expect(during).toBeDefined();
    expect(t.row()).toBe("a.md [b.md]");
  });
});

describe("the profile of an entry", () => {
  const shownAs = (t: ReturnType<typeof setup>): string => `${t.state().active?.view} ${t.state().active?.notes} ${t.page()?.text ?? "-"}`;

  it("shows in place of its text, until the user goes there", async () => {
    const t = setup(undefined, (path) => path === "/b.md");
    await t.open("a", "b");
    expect([t.row(), shownAs(t)]).toEqual(["a.md [b.md]", "profile false -"]);
    expect(t.viewFocuses.at(-1)).toBe(true);
    const id = t.id("b.md");
    await t.tabs.showTextOf(id);
    expect([t.row(), shownAs(t)]).toEqual(["a.md [b.md]", "null true text of b"]);
    // It stays so while the user is elsewhere.
    await t.open("a", "b");
    expect(shownAs(t)).toBe("null true text of b");
    await t.tabs.showProfile(id);
    expect(shownAs(t)).toBe("profile false -");
    await t.tabs.showProfile(id, true);
    expect(shownAs(t)).toBe("null true text of b");
    await t.tabs.showProfile(id);
    // Its details are a tab of their own, which leads back to it.
    await t.tabs.showDetails();
    expect(shownAs(t)).toBe("details false -");
    await t.tabs.showDetails();
    expect([t.row(), shownAs(t)]).toEqual(["a.md [b.md] b.md", "profile false -"]);
    // From the notes they lead back to the notes, and say so.
    await t.tabs.showProfile(id, true);
    await t.tabs.showDetails();
    expect(shownAs(t)).toBe("details true -");
    await t.tabs.showDetails();
    expect(shownAs(t)).toBe("null true text of b");
  });

  it("comes and goes with the place of the file", async () => {
    let entries = new Set<string>();
    const t = setup(undefined, (path) => entries.has(path));
    await t.open("a");
    expect(shownAs(t)).toBe("null false text of a");
    entries = new Set(["/a.md"]);
    t.tabs.restyle();
    expect(shownAs(t)).toBe("profile false -");
    await t.tabs.moveAcross();
    entries.clear();
    t.tabs.restyle();
    expect(shownAs(t)).toBe("null false text of a");
  });
});

describe("the two halves", () => {
  /** What each page shows is what the state says. */
  const texts = (t: ReturnType<typeof setup>): Array<string | undefined> => t.pages.map((page) => page?.text);

  it("open with a file for the other one, and are used one at a time", async () => {
    const t = setup();
    await t.open("a");
    await t.tabs.openNamed("/b.md", false, true);
    expect(t.row()).toBe("[a.md] | [b.md]");
    expect(t.state().half).toBe(1);
    expect(texts(t)).toEqual(["text of a", "text of b"]);
    // What opens now goes to the half that is used.
    await t.open("c");
    expect(t.row()).toBe("[a.md] | b.md [c.md]");
    t.tabs.use(0);
    expect(t.state().active?.file.name).toBe("a.md");
    await t.tabs.newFile();
    expect(t.row()).toBe("a.md [Untitled] | b.md [c.md]");
    // Each has its own row for the keys.
    await t.tabs.nextTab();
    expect(t.row()).toBe("[a.md] Untitled | b.md [c.md]");
  });

  it("show a file next to the text, which keeps the focus", async () => {
    const t = setup();
    await t.open("a");
    await t.tabs.openBeside("/b.md");
    expect(t.row()).toBe("[a.md] | [~b.md]");
    expect(t.state().half).toBe(0);
    expect(texts(t)).toEqual(["text of a", "text of b"]);
    // It takes the place of the temporary one.
    await t.tabs.openBeside("/c.md");
    expect(t.row()).toBe("[a.md] | [~c.md]");
    // One that is open stays where it is, in either half, and as it is.
    await t.open("b");
    expect(t.row()).toBe("a.md [b.md] | [~c.md]");
    await t.tabs.openBeside("/a.md");
    expect(t.row()).toBe("[a.md] b.md | [~c.md]");
    await t.tabs.openBeside("/c.md");
    expect(t.row()).toBe("[a.md] b.md | [~c.md]");
    expect(t.state().half).toBe(0);
    await t.tabs.openBeside("/gone.md");
    expect(t.state().message).toContain("gone.md could not be opened");
    expect(t.state().half).toBe(0);
  });

  it("have a file only once", async () => {
    const t = setup();
    await t.open("a");
    await t.tabs.openNamed("/b.md", false, true);
    t.tabs.use(0);
    await t.open("b");
    expect(t.row()).toBe("[a.md] | [b.md]");
    expect(t.state().half).toBe(1);
    // Asked for in the other half, it goes there. The left one is empty then.
    await t.open("c");
    await t.tabs.openNamed("/c.md", false, true);
    expect(t.row()).toBe("a.md [c.md] | [b.md]");
    expect(texts(t)).toEqual(["text of c", "text of b"]);
  });

  it("move a tab with its text and undo", async () => {
    const t = setup();
    await t.open("a");
    expect(t.tabs.canMoveAcross()).toBe(false);
    await t.tabs.moveAcross();
    expect(t.row()).toBe("[a.md]");
    await t.open("b", "c");
    t.view().type("!");
    const document = t.view();
    await t.tabs.moveAcross();
    expect(t.row()).toBe("a.md [b.md] | [c.md]");
    expect(t.pages[1]).toBe(document);
    expect(t.state().half).toBe(1);
    // One that does not show, to a place in the row.
    await t.tabs.moveAcross(t.id("a.md"), 0);
    expect(t.row()).toBe("[b.md] | [a.md] c.md");
    expect(texts(t)).toEqual(["text of b", "text of a"]);
  });

  it("become one when the last tab of either goes", async () => {
    const t = setup();
    await t.open("a", "b");
    await t.tabs.moveAcross();
    await t.tabs.closeTab(t.id("a.md"));
    expect(t.row()).toBe("[b.md]");
    expect(t.state()).toMatchObject({ half: 0, active: { half: 0 } });
    expect(texts(t)).toEqual(["text of b", undefined]);
    await t.open("a");
    await t.tabs.moveAcross();
    await t.tabs.closeTab();
    expect(t.row()).toBe("[b.md]");
    expect(t.state().half).toBe(0);
    await t.open("a");
    await t.tabs.moveAcross(t.id("b.md"));
    await t.tabs.moveAcross(t.id("a.md"));
    expect(t.row()).toBe("b.md [a.md]");
    expect(texts(t)).toEqual(["text of a", undefined]);
  });

  it("have a temporary tab each, which stays once it is moved", async () => {
    const t = setup();
    await t.open("a");
    await t.tabs.openNamed("/b.md", true);
    await t.tabs.moveAcross();
    expect(t.row()).toBe("[a.md] | [b.md]");
    await t.tabs.openNamed("/c.md", true);
    t.tabs.use(0);
    t.disk.files.set("/d.md", "d");
    t.disk.files.set("/e.md", "e");
    await t.tabs.openNamed("/d.md", true);
    await t.tabs.openNamed("/e.md", true);
    expect(t.row()).toBe("a.md [~e.md] | b.md [~c.md]");
  });

  it("give a value still being typed to the text it is about", async () => {
    const t = setup();
    await t.open("a", "b");
    await t.tabs.moveAcross();
    const b = t.view();
    b.field = "14";
    t.tabs.use(0);
    expect(b.text).toBe("text of b14");
    expect(t.view().text).toBe("text of a");
  });

  it("ask about a text in the half that it is in", async () => {
    const t = setup();
    await t.open("a");
    await t.tabs.newFile();
    t.view().type("new");
    await t.tabs.moveAcross();
    t.tabs.use(0);
    t.answers.push("cancel");
    expect(await t.tabs.mayClose()).toBe(false);
    expect(t.asked[0]?.shown).toBe("Untitled");
    expect(t.state().half).toBe(1);
  });

  it("come back as they were", async () => {
    const t = setup();
    await t.open("a", "b", "c");
    await t.tabs.moveAcross();
    await t.tabs.moveAcross(t.id("b.md"));
    t.tabs.use(0);
    const records = t.tabs.records();
    expect(records).toMatchObject({ active: 0, beside: 2 });
    const again = setup();
    await again.tabs.restore(records);
    expect(again.row()).toBe(t.row());
    expect(again.state().half).toBe(0);
    expect(texts(again)).toEqual(texts(t));
    // What is left goes to the left if nothing else is there.
    const right = setup();
    right.disk.files.delete("/a.md");
    await right.tabs.restore(records);
    expect(right.row()).toBe("c.md [b.md]");
    expect(right.state().half).toBe(0);
  });

  it("come back with the right tab if the half that was used showed a text without a file", async () => {
    const t = setup();
    await t.open("a", "b");
    await t.tabs.newFile();
    await t.tabs.moveAcross();
    expect(t.row()).toBe("a.md [b.md] | [Untitled]");
    const records = t.tabs.records();
    expect(records).toMatchObject({ active: -1, beside: 1 });
    const again = setup();
    await again.tabs.restore(records);
    expect(again.row()).toBe("a.md [b.md]");
  });

  it("come back as one if only the right one had files", async () => {
    const t = setup();
    await t.tabs.newFile();
    t.view().type("new");
    for (const name of ["b", "c"]) await t.tabs.openNamed(`/${name}.md`, false, t.state().half === 0);
    expect(t.row()).toBe("[Untitled] | b.md [c.md]");
    const again = setup();
    await again.tabs.restore(t.tabs.records());
    expect(again.row()).toBe("b.md [c.md]");
    expect(again.state().half).toBe(0);
  });

  it("leave the focus where it is when a file is only looked at", async () => {
    const t = setup();
    await t.open("a");
    const { focused } = t.view();
    await t.tabs.openNamed("/b.md", true);
    expect(t.row()).toBe("a.md [~b.md]");
    expect(t.focuses).toEqual([true, false]);
    await t.tabs.openNamed("/a.md", true);
    expect(t.view().focused).toBe(focused);
    // The second click of a double click.
    await t.tabs.openNamed("/a.md");
    expect(t.view().focused).toBe(focused + 1);
    await t.tabs.show(t.id("b.md"));
    expect(t.focuses).toEqual([true, false, false, true]);
  });

  it("keep the focus where it is while the files are saved", async () => {
    const t = setup();
    await t.open("a", "b");
    await t.tabs.moveAcross();
    const [a, b] = t.pages;
    const before = a?.focused;
    expect(await t.tabs.mayClose()).toBe(true);
    await t.tabs.closeAll(() => {});
    expect(a?.focused).toBe(before);
    expect(b?.focused).toBeGreaterThan(0);
  });

  it("go when an operation removes their files", async () => {
    const t = setup();
    await t.open("a", "b", "c");
    await t.tabs.moveAcross();
    await t.tabs.moveAcross(t.id("b.md"));
    const gone = new Map<string, null>([["/a.md", null], ["/b.md", null]]);
    await t.tabs.relocate(["/a.md", "/b.md"], "/", async () => ({ moves: gone, links: [] }), () => {});
    expect(t.row()).toBe("[c.md]");
    expect(texts(t)).toEqual(["text of c", undefined]);
  });
});

describe("the style that the files follow", () => {
  it("depends on where the file is", async () => {
    let size = "14pt";
    const t = setup((path) => (path === "/a.md" || path === null ? { size } : {}));
    await t.open("a", "b");
    await t.tabs.newFile();
    const defaults = () => t.made.map((d) => d.defaults);
    expect(defaults()).toEqual([{ size: "14pt" }, {}, { size: "14pt" }]);
    size = "15pt";
    t.tabs.restyle();
    expect(defaults()).toEqual([{ size: "15pt" }, {}, { size: "15pt" }]);
    // Saved outside the project.
    t.disk.picked = "/c2.md";
    await t.tabs.saveAs();
    expect(t.view().defaults).toEqual({});
  });
});

describe("opening", () => {
  it("puts each file in a tab behind the shown one", async () => {
    const t = setup();
    await t.open("a", "b");
    await t.tabs.show(t.id("a.md"));
    await t.open("c");
    expect(t.row()).toBe("a.md [c.md] b.md");
    expect(t.view().text).toBe("text of c");
    await t.tabs.newFile();
    await t.tabs.newFile();
    expect(t.row()).toBe("a.md c.md Untitled [Untitled 2] b.md");
  });

  it("shows a file that is open instead of opening it twice", async () => {
    const t = setup();
    await t.open("a", "b");
    t.view().type("!");
    await t.tabs.openNamed("/A.md");
    expect(t.row()).toBe("[a.md] b.md");
    await t.open("b");
    expect(t.view().text).toBe("text of b!");
  });

  it("takes the place of an untitled text that nobody has written in", async () => {
    const t = setup();
    await t.tabs.newFile();
    await t.open("a");
    expect(t.row()).toBe("[a.md]");
    expect(t.made[0]?.destroyed).toBe(true);
    await t.tabs.newFile();
    // Written while the file is read.
    t.disk.during = () => t.view().type("x");
    await t.open("b");
    expect(t.row()).toBe("a.md Untitled [b.md]");
  });

  it("says why a file cannot be opened, and leaves the rest alone", async () => {
    const t = setup();
    await t.open("a", "none");
    expect(t.row()).toBe("[a.md]");
    expect(t.state().message).toContain("none.md could not be opened");
    expect(t.made[1]?.destroyed).toBe(true);
    t.tabs.dismissMessage();
    expect(t.state().message).toBeNull();
  });

  it("goes through the system's dialog", async () => {
    const t = setup();
    let pick = (_: string | null): void => {};
    t.disk.pickOpen = () => new Promise((resolve) => (pick = resolve));
    await t.open("a");
    t.view().type("!");
    const opening = t.tabs.open();
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    // Autosave goes on behind it.
    expect(t.state()).toMatchObject({ picking: true });
    expect(t.disk.files.get("/a.md")).toBe("text of a!");
    pick("/b.md");
    await opening;
    expect(t.state().picking).toBe(false);
    expect(t.row()).toBe("a.md [b.md]");
  });

  it("never puts a debug sample into the open file", async () => {
    const t = setup();
    await t.open("a");
    await t.tabs.openText("sample");
    await t.tabs.openText("another");
    expect(t.row()).toBe("a.md [Untitled]");
    expect(t.view().text).toBe("another");
    t.view().type("!");
    await vi.advanceTimersByTimeAsync(AUTOSAVE_LATEST_MS);
    expect(t.disk.writes).toBe(0);
  });
});

describe("a temporary tab", () => {
  it("is used again for the next file", async () => {
    const t = setup();
    await t.open("a");
    await t.tabs.openNamed("/b.md", true);
    expect(t.row()).toBe("a.md [~b.md]");
    await t.tabs.show(t.id("a.md"));
    await t.tabs.openNamed("/c.md", true);
    expect(t.row()).toBe("a.md [~c.md]");
    expect(t.made[1]?.destroyed).toBe(true);
    // A file with a tab is shown there.
    await t.tabs.openNamed("/a.md", true);
    expect(t.row()).toBe("[a.md] ~c.md");
  });

  it("stays once it is written in, kept, or opened for good", async () => {
    const t = setup();
    await t.tabs.openNamed("/a.md", true);
    t.view().type("!");
    expect(t.row()).toBe("[a.md]");
    await t.tabs.openNamed("/b.md", true);
    t.tabs.keep(t.id("b.md"));
    await t.tabs.openNamed("/c.md", true);
    expect(t.row()).toBe("a.md b.md [~c.md]");
    await t.open("c");
    expect(t.row()).toBe("a.md b.md [c.md]");
  });

  it("is not replaced if it is written in while the next file is read", async () => {
    const t = setup();
    await t.tabs.openNamed("/a.md", true);
    t.disk.during = () => (t.view().preedit = "語");
    await t.tabs.openNamed("/b.md", true);
    expect(t.row()).toBe("a.md [~b.md]");
    expect(t.made[0]?.text).toBe("text of a語");
  });
});

describe("switching", () => {
  it("goes round through the tabs", async () => {
    const t = setup();
    await t.tabs.nextTab();
    await t.open("a", "b", "c");
    await t.tabs.nextTab();
    expect(t.row()).toBe("[a.md] b.md c.md");
    await t.tabs.previousTab();
    await t.tabs.previousTab();
    expect(t.row()).toBe("a.md [b.md] c.md");
  });

  it("keeps the documents, and saves one that is not shown", async () => {
    const t = setup();
    await t.open("a");
    const first = t.view();
    first.type("1");
    await t.open("b");
    expect(t.state().tabs[0]?.file.dirty).toBe(true);
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect(t.disk.files.get("/a.md")).toBe("text of a1");
    expect(t.state().tabs[0]?.file.dirty).toBe(false);
    await t.tabs.show(t.id("a.md"));
    expect(t.view()).toBe(first);
  });

  it("gives what is still being written to the document it was written in", async () => {
    const t = setup();
    await t.open("a", "b");
    const second = t.view();
    second.preedit = "語";
    second.field = "1";
    await t.tabs.show(t.id("a.md"));
    expect(second.text).toBe("text of b語1");
    expect(t.view().text).toBe("text of a");
  });

  it("moves tabs in the row", async () => {
    const t = setup();
    await t.open("a", "b", "c");
    t.tabs.move(t.id("c.md"), 0);
    expect(t.row()).toBe("[c.md] a.md b.md");
    t.tabs.move(t.id("c.md"), 1);
    expect(t.row()).toBe("a.md [c.md] b.md");
  });
});

describe("closing a tab", () => {
  it("saves first, and shows the next one", async () => {
    const t = setup();
    await t.open("a", "b", "c");
    await t.tabs.show(t.id("b.md"));
    const closed = t.view();
    closed.type("!");
    await t.tabs.closeTab();
    expect(t.disk.files.get("/b.md")).toBe("text of b!");
    expect(closed.destroyed).toBe(true);
    expect(t.row()).toBe("a.md [c.md]");
    await t.tabs.closeTab();
    await t.tabs.closeTab();
    expect(t.state()).toMatchObject({ tabs: [], active: null });
    expect(t.page()).toBeNull();
    await t.tabs.closeTab();
    await t.tabs.save();
  });

  it("closes one that is not shown without showing it", async () => {
    const t = setup();
    await t.open("a");
    t.view().type("!");
    await t.open("b");
    await t.tabs.closeTab(t.id("a.md"));
    expect(t.disk.files.get("/a.md")).toBe("text of a!");
    expect(t.row()).toBe("[b.md]");
  });

  it("shows the text that it asks about", async () => {
    const t = setup();
    await t.tabs.newFile();
    t.view().type("draft");
    await t.open("a");
    t.answers.push(null);
    await t.tabs.closeTab(t.id("Untitled"));
    expect(t.asked[0]?.shown).toBe("Untitled");
    expect(t.row()).toBe("[Untitled] a.md");
    t.answers.push("discard");
    await t.tabs.closeTab();
    expect(t.row()).toBe("[a.md]");
  });

  it("leaves the page alone if something fails unexpectedly", async () => {
    const t = setup();
    await t.tabs.newFile();
    t.view().type("draft");
    // The question itself fails.
    await t.tabs.closeTab();
    expect(t.row()).toBe("[Untitled]");
    await t.open("a");
    expect(t.row()).toBe("Untitled [a.md]");
  });

  it("works after the engine crashed in it", async () => {
    const t = setup();
    await t.open("a", "b");
    t.view().type("!");
    t.view().crashed = true;
    await t.tabs.show(t.id("a.md"));
    t.answers.push("discard");
    await t.tabs.closeTab(t.id("b.md"));
    expect(t.row()).toBe("[a.md]");
  });
});

describe("tabs of an earlier time", () => {
  const spot = (block: number) => ({ caret: { block, offset: 1 }, top: null });
  const record = (name: string, block = 0) => ({ path: `/${name}.md`, half: 0 as const, temporary: false, spot: spot(block) });

  it("come back, and read their file when they show", async () => {
    const t = setup();
    await t.tabs.restore({ tabs: [record("a", 1), { ...record("b", 2), temporary: true }, record("c", 3)], active: 1, beside: -1 });
    expect(t.row()).toBe("a.md [~b.md] c.md");
    expect(t.disk.reads).toEqual(["/b.md"]);
    expect(t.view()).toMatchObject({ text: "text of b", spot: spot(2) });
    // One that was never shown is kept as it was.
    expect(t.tabs.records()).toEqual({
      tabs: [record("a", 1), { ...record("b", 2), temporary: true }, record("c", 3)],
      active: 1,
      beside: -1,
    });
    await t.tabs.nextTab();
    expect(t.view()).toMatchObject({ text: "text of c", spot: spot(3) });
    // A file that has a tab is not opened twice, though it was not read yet.
    await t.open("a");
    expect(t.row()).toBe("[a.md] ~b.md c.md");
    expect(t.disk.reads).toEqual(["/b.md", "/c.md", "/a.md"]);
  });

  it("go if their file is gone, and the next one shows", async () => {
    const t = setup();
    await t.tabs.restore({ tabs: [record("a"), record("x"), record("y")], active: 2, beside: -1 });
    expect(t.row()).toBe("[a.md]");
    expect(t.state().message).toContain("x.md could not be opened");
    await t.tabs.restore({ tabs: [record("a"), record("b")], active: 0, beside: -1 });
    expect(t.row()).toBe("[a.md] b.md");
  });

  it("stay if their drive is away, and can be tried again", async () => {
    const t = setup();
    t.disk.fail = new FileError("other", "no drive");
    await t.tabs.restore({ tabs: [record("a"), record("b")], active: 1, beside: -1 });
    expect(t.row()).toBe("a.md b.md");
    expect(t.page()).toBeNull();
    t.disk.fail = null;
    await t.tabs.previousTab();
    expect(t.row()).toBe("a.md [b.md]");
    // Closing it shows the other, which is read now.
    await t.tabs.closeTab();
    expect(t.row()).toBe("[a.md]");
    expect(t.view().text).toBe("text of a");
  });

  it("are passed over if they cannot be read, when the one beside them closes", async () => {
    const t = setup();
    const { read } = t.disk;
    t.disk.read = async (path) => {
      if (path === "/b.md") throw new FileError("notText", "not text");
      return read.call(t.disk, path);
    };
    await t.tabs.restore({ tabs: [record("a"), record("b"), record("c")], active: 0, beside: -1 });
    await t.tabs.closeTab();
    expect(t.row()).toBe("b.md [c.md]");
    await t.tabs.closeTab();
    expect(t.row()).toBe("b.md");
  });

  it("close without being read, all together", async () => {
    const t = setup();
    await t.tabs.restore({ tabs: [record("a"), record("b")], active: 0, beside: -1 });
    t.view().type("!");
    await t.tabs.newFile();
    t.view().type("draft");
    let left: unknown;
    t.answers.push(null);
    expect(await t.tabs.closeAll(() => (left = 1))).toBe(false);
    expect([t.state().tabs.length, left]).toEqual([3, undefined]);
    t.answers.push("discard");
    expect(await t.tabs.closeAll(() => (left = t.tabs.records()))).toBe(true);
    expect(left).toMatchObject({ tabs: [{ path: "/a.md" }, { path: "/b.md" }], active: -1 });
    expect(t.state()).toMatchObject({ tabs: [], active: null });
    expect(t.disk.files.get("/a.md")).toBe("text of a!");
    expect(t.disk.reads).toEqual(["/a.md"]);
  });
});

describe("closing the window", () => {
  it("saves all files and asks about each text it cannot save", async () => {
    const t = setup();
    await t.tabs.newFile();
    t.view().type("one");
    await t.open("a");
    t.view().type("!");
    await t.open("b");
    t.disk.files.set("/b.md", "theirs");
    t.view().type("?");
    await t.open("c");
    t.answers.push("discard", null);
    expect(await t.tabs.mayClose()).toBe(false);
    expect(t.asked.map((a) => a.shown)).toEqual(["Untitled", "b.md"]);
    expect(t.disk.files.get("/a.md")).toBe("text of a!");
    expect(t.state().tabs).toHaveLength(4);
    t.answers.push("discard", "discard");
    expect(await t.tabs.mayClose()).toBe(true);
    expect(t.disk.files.get("/b.md")).toBe("theirs");
  });

  it("does not lose what is typed while another file is saved", async () => {
    const t = setup();
    await t.open("a", "b");
    t.view().type("1");
    await t.tabs.show(t.id("a.md"));
    t.disk.during = () => t.view().type("2");
    expect(await t.tabs.mayClose()).toBe(true);
    expect(t.disk.files.get("/a.md")).toBe("text of a2");
    expect(t.disk.files.get("/b.md")).toBe("text of b1");
  });

  it("does not lose what is still in a field or an input method then", async () => {
    const t = setup();
    await t.open("a", "b");
    t.view().type("1");
    await t.tabs.show(t.id("a.md"));
    // While b.md is written: a.md needs no writing, so it is done by then.
    t.disk.during = () => (t.view().field = "2");
    expect(await t.tabs.mayClose()).toBe(true);
    expect(t.disk.files.get("/a.md")).toBe("text of a2");
    expect(t.disk.files.get("/b.md")).toBe("text of b1");
  });

  it("asks again about a text that was given up and then written in", async () => {
    const t = setup();
    await t.open("b");
    t.view().type("1");
    await t.tabs.newFile();
    t.view().type("draft");
    t.tabs.move(t.id("Untitled"), 0);
    t.disk.during = () => (t.view().preedit = "語");
    t.answers.push("discard", null);
    expect(await t.tabs.mayClose()).toBe(false);
    expect(t.asked).toHaveLength(2);
    expect(t.view().text).toBe("draft語");
  });

  it("saves what is typed during the last thing before it closes", async () => {
    const t = setup();
    await t.tabs.newFile();
    t.view().type("draft");
    await t.open("a");
    t.answers.push("discard");
    let runs = 0;
    const last = async (): Promise<void> => {
      runs++;
      // The document of a.md. The page shows the text that was asked about.
      t.made[1]?.type("!");
    };
    expect(await t.tabs.mayClose(last)).toBe(true);
    expect(t.disk.files.get("/a.md")).toBe("text of a!");
    // The text that was given up is not asked about again.
    expect([runs, t.asked.length]).toEqual([1, 1]);
    t.answers.push(null);
    expect(await t.tabs.mayClose(last)).toBe(false);
    expect(runs).toBe(1);
  });

  it("may close without any tab", async () => {
    expect(await setup().tabs.mayClose()).toBe(true);
  });
});

describe("a file that is saved", () => {
  it("does not go where another tab has its file", async () => {
    const t = setup();
    await t.open("a", "b");
    t.disk.picked = "/A";
    await t.tabs.saveAs();
    expect(t.state().active?.file).toMatchObject({ path: "/b.md", message: expect.stringContaining("another tab") });
    expect(t.disk.files.get("/a.md")).toBe("text of a");
    t.disk.picked = "/new";
    await t.tabs.saveAs();
    expect(t.row()).toBe("a.md [new.md]");
    // It is known by its new name.
    await t.open("new", "b");
    expect(t.row()).toBe("a.md new.md [b.md]");
  });

  it("shows a failure at its own tab", async () => {
    const t = setup();
    await t.open("a", "b");
    t.view().type("!");
    await t.tabs.show(t.id("a.md"));
    t.disk.fail = new FileError("other", "disk full");
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    const [a, b] = t.state().tabs;
    expect(a?.file.message).toBeNull();
    expect(b?.file.message).toContain("disk full");
  });

  it("runs one command at a time", async () => {
    const t = setup();
    await t.open("a", "b");
    const first = t.tabs.show(t.id("a.md"));
    // It is about the tab that was shown when it was given.
    await t.tabs.closeTab();
    await first;
    expect(t.row()).toBe("[a.md]");
  });
});

describe("operations on open files", () => {
  const nothing = (): void => {};

  it("read all files at the same time, before and after", async () => {
    const t = setup();
    await t.open("a", "b", "c");
    const { read } = t.disk;
    let [now, most] = [0, 0];
    const counts: number[] = [];
    t.disk.read = async (path) => {
      most = Math.max(most, ++now);
      try {
        for (let i = 0; i < 20; i++) await Promise.resolve();
        return await read.call(t.disk, path);
      } finally {
        now--;
      }
    };
    const paths = ["/a.md", "/b.md", "/c.md"];
    await t.tabs.relocate(
      paths,
      "/",
      async () => {
        counts.push(most);
        most = 0;
        for (const path of paths) t.disk.files.set(`/x${path}`, t.disk.files.get(path) ?? "");
        return { moves: new Map(paths.map((path) => [path, `/x${path}`])), links: [] };
      },
      nothing,
    );
    expect([...counts, most]).toEqual([3, 3]);
    expect(t.state().tabs.map((tab) => tab.file.path)).toEqual(["/x/a.md", "/x/b.md", "/x/c.md"]);
  });

  it("show what another program changed while the user was asked about the next", async () => {
    const t = setup();
    t.disk.files.set("/a.md", "[[y]]");
    await t.open("a", "b");
    t.view().type("!");
    t.disk.files.set("/b.md", "theirs");
    await t.tabs.show(t.id("a.md"));
    t.answers.push("discard");
    const { shift } = t.answers;
    t.answers.shift = () => {
      t.disk.files.set("/a.md", "[[y]] of another program");
      return shift.call(t.answers);
    };
    await t.tabs.relocate(
      ["/a.md", "/b.md"],
      "/",
      async () => {
        t.disk.files.set("/x/a.md", "[[z]] of another program");
        return { moves: new Map([["/a.md", "/x/a.md"], ["/b.md", null]]), links: [["y", "z"]] };
      },
      nothing,
    );
    expect(t.asked).toHaveLength(1);
    expect(t.view().text).toBe("[[z]] of another program");
    expect(t.state().active?.file).toMatchObject({ path: "/x/a.md", conflict: null, news: "readAgain", dirty: false });
  });

  it("follow a file that was opened by another path, and one that was not read yet", async () => {
    const t = setup();
    t.disk.files.set("/A.md", "text of a");
    await t.tabs.restore({
      tabs: [
        { path: "/b.md", half: 0, temporary: false, spot: null },
        { path: "/A.md", half: 0, temporary: false, spot: null },
      ],
      active: 1,
      beside: -1,
    });
    await t.tabs.relocate(["/a.md", "/b.md"], "/", async () => ({ moves: new Map([["/a.md", "/x/a.md"], ["/b.md", "/x/b.md"]]), links: [] }), nothing);
    expect(t.state().tabs.map((tab) => tab.file.path)).toEqual(["/x/b.md", "/x/a.md"]);
    t.disk.files.set("/x/b.md", "moved");
    await t.tabs.show(t.id("b.md"));
    expect(t.view().text).toBe("moved");
  });

  describe("that change the words of links", () => {
    const MARA = { links: [{ targets: ["Mara"], words: [["Mara", "Nora"]] }], back: false } as const;
    const LINKS = [["Mara", "Nora"]] as const;
    /** Lexi writes this on disk, and says so of the version it `has`. */
    async function rework(t: ReturnType<typeof setup>, now: string, along: Partial<Along> = {}, run = async (): Promise<void> => {}) {
      await t.tabs.relocate(
        ["/a.md"],
        "/",
        async () => {
          await run();
          t.disk.files.set("/a.md", now);
          const { version } = await t.disk.read("/a.md");
          return { moves: new Map(), links: LINKS, along: () => ({ rework: MARA, hasHeader: false, written: version, ...along }) };
        },
        nothing,
      );
    }

    async function open(text: string) {
      const t = setup();
      t.disk.files.set("/a.md", text);
      await t.open("a");
      return t;
    }

    it("take them over without reading the file again", async () => {
      const t = await open("[[Mara]](Mara) ran");
      await rework(t, "[[Nora]](Nora) ran ");
      expect(t.view().text).toBe("[[Nora]](Nora) ran ");
      expect(t.view().reloads).toBe(0);
      expect(t.state().active?.file).toMatchObject({ dirty: false, conflict: null, news: null });
    });

    it("take a header over with them", async () => {
      const t = await open("Mara---[[Mara]](Mara)");
      await rework(t, "Nora---[[Nora]](Nora)", { hasHeader: true });
      expect(t.view().text).toBe("Nora---[[Nora]](Nora)");
      expect(t.view().reloads).toBe(0);
    });

    it("keep what is typed meanwhile", async () => {
      const t = await open("[[Mara]](Mara) ran");
      await rework(t, "[[Nora]](Nora) ran", {}, async () => t.view().type(" off"));
      expect(t.view().text).toBe("[[Nora]](Nora) ran off");
      await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
      expect(t.disk.files.get("/a.md")).toBe("[[Nora]](Nora) ran off");
    });

    it("leave a document as it is whose file stays, also what it says of its own", async () => {
      // Undoing Mara > Nora: the one here said Nora before.
      const back = { links: [{ targets: ["Mara"], words: [["Nora", "Mara"]] }], back: true } as const;
      const run = (t: ReturnType<typeof setup>, along: Along) =>
        t.tabs.relocate([], "/", async () => ({ moves: new Map(), links: [["Nora", "Mara"]], along: () => along }), nothing);
      for (const rework of [null, back]) {
        const t = await open("[[Nora]](Nora) ran");
        t.view().undoneLinks = ["Nora"];
        await run(t, { rework, hasHeader: false, written: null, stays: true });
        expect(t.view().text).toBe("[[Nora]](Nora) ran");
        expect(t.view().undoneLinks).toEqual(["Mara"]);
        expect(t.state().active?.file).toMatchObject({ dirty: false, conflict: null, news: null });
      }
    });

    it("read the file again if another program was there, or the document cannot follow", async () => {
      const t = await open("[[Mara]](Mara) ran");
      await rework(t, "[[Nora]](Nora) walked", { written: "another" });
      expect(t.view().text).toBe("[[Nora]](Nora) walked");
      expect(t.view().reloads).toBe(1);
      const errors = vi.spyOn(console, "error").mockImplementation(() => {});
      const u = await open("broken [[Mara]](Mara)");
      await rework(u, "broken [[Nora]](Nora)");
      expect(u.view().text).toBe("broken [[Nora]](Nora)");
      expect(u.view().reloads).toBe(1);
      expect(errors).toHaveBeenCalled();
      errors.mockRestore();
    });
  });

  it("wait for a save that is running, and hold autosave until they are done", async () => {
    const t = setup();
    await t.open("a");
    t.view().type("1");
    vi.advanceTimersByTime(AUTOSAVE_IDLE_MS);
    let written = 0;
    await t.tabs.relocate(["/a.md"], "/", async () => {
      expect(t.disk.files.get("/a.md")).toBe("text of a1");
      written = t.disk.writes;
      t.view().type("2");
      await vi.advanceTimersByTimeAsync(AUTOSAVE_LATEST_MS);
      expect(t.disk.writes).toBe(written);
      t.disk.files.set("/z.md", "text of a1");
      t.disk.files.delete("/a.md");
      return { moves: new Map([["/a.md", "/z.md"]]), links: [] };
    }, nothing);
    await vi.advanceTimersByTimeAsync(AUTOSAVE_LATEST_MS);
    expect(t.disk.files.get("/z.md")).toBe("text of a12");
    expect(t.disk.files.has("/a.md")).toBe(false);
  });

  it("change the links in other open files, and in what can be undone there", async () => {
    const t = setup();
    t.disk.files.set("/p/a.md", "text");
    t.disk.files.set("/p/b.md", "see [[a]]");
    t.disk.files.set("/p/c.md", "no links");
    t.disk.files.set("/other/d.md", "see [[a]]");
    for (const path of ["/p/a.md", "/p/b.md", "/p/c.md", "/other/d.md"]) await t.tabs.openNamed(path);
    const [, b, c, d] = t.made;
    b!.type("!");
    b!.undoneLinks.push("A");
    let named: string[] = [];
    await t.tabs.relocate(["/p/a.md"], "/p", async (names) => {
      named = names;
      // It was saved before.
      expect(t.disk.files.get("/p/b.md")).toBe("see [[a]]!");
      b!.type("?");
      await vi.advanceTimersByTimeAsync(AUTOSAVE_LATEST_MS);
      expect(t.disk.files.get("/p/b.md")).toBe("see [[a]]!");
      t.disk.files.set("/p/b.md", "see [[z]]!");
      t.disk.files.set("/p/z.md", "text");
      t.disk.files.delete("/p/a.md");
      return { moves: new Map([["/p/a.md", "/p/z.md"]]), links: [["a", "z"], ["A", "z"]] };
    }, nothing);
    expect(named).toEqual(["a", "A"]);
    expect(b!.text).toBe("see [[z]]!?");
    expect(b!.undoneLinks).toEqual(["z"]);
    expect([b!.reloads, c!.reloads, d!.text]).toEqual([0, 0, "see [[a]]"]);
    // What was typed meanwhile is saved as usual.
    expect(t.state().tabs.map((tab) => tab.file.dirty)).toEqual([false, true, false, false]);
    expect(t.state().tabs.every((tab) => !tab.file.conflict)).toBe(true);
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect(t.disk.files.get("/p/b.md")).toBe("see [[z]]!?");
  });

  it("keep text with links that cannot be saved, and save again what is written in another way", async () => {
    const t = setup();
    t.disk.files.set("/p/b.md", "[[a]]");
    t.disk.files.set("/p/c.md", "[[a]]");
    await t.tabs.openNamed("/p/b.md");
    await t.tabs.openNamed("/p/c.md");
    const [b, c] = t.made;
    b!.type("mine");
    t.disk.files.set("/p/b.md", "by another program");
    await t.tabs.relocate([], "/p", async () => {
      t.disk.files.set("/p/c.md", "[[z]]  ");
      return { moves: new Map(), links: [["a", "z"]] };
    }, nothing);
    expect(b!.text).toBe("[[z]]mine");
    expect(t.state().tabs[0]?.file).toMatchObject({ dirty: true, conflict: "changed" });
    expect(t.disk.files.get("/p/b.md")).toBe("by another program");
    expect(c!.reloads).toBe(0);
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect(t.disk.files.get("/p/c.md")).toBe("[[z]]");
  });

  it("take links over one by one when the disk says so", async () => {
    const t = setup();
    t.disk.files.set("/p/b.md", "[[z]] and [[z]]");
    await t.tabs.openNamed("/p/b.md");
    const [b] = t.made;
    const undo = (during?: () => void): Promise<boolean> =>
      t.tabs.relocate([], "/p", async () => {
        t.disk.files.set("/p/b.md", "[[a]] and [[z]]");
        during?.();
        return { moves: new Map(), links: [["z", "a"]] };
      }, nothing);
    await undo();
    expect([b!.text, b!.reloads]).toEqual(["[[a]] and [[z]]", 0]);
    expect(t.state().active?.file).toMatchObject({ dirty: false, conflict: null, news: null });
    // With something typed meanwhile, too.
    t.disk.files.set("/p/b.md", "[[z]] and [[z]]");
    await t.tabs.look([]);
    await undo(() => b!.type("!"));
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect(t.disk.files.get("/p/b.md")).toBe("[[a]] and [[z]]!");
    expect(t.state().active?.file).toMatchObject({ dirty: false, conflict: null });
  });

  it("wait for an input method", async () => {
    const t = setup();
    t.disk.files.set("/p/b.md", "[[a]]");
    await t.tabs.openNamed("/p/b.md");
    const [b] = t.made;
    await t.tabs.relocate([], "/p", async () => {
      b!.preedit = "日本";
      t.disk.files.set("/p/b.md", "[[z]]");
      return { moves: new Map(), links: [["a", "z"]] };
    }, nothing);
    expect([b!.text, b!.composing]).toEqual(["[[z]]日本", false]);
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect(t.disk.files.get("/p/b.md")).toBe("[[z]]日本");
  });

  it("leave a file outside the project alone that a link in it leads to", async () => {
    const t = setup();
    t.disk.files.set("/p/b.md", "[[a]]");
    t.disk.links.set("/p/b.md", "/out/b.md");
    await t.tabs.openNamed("/p/b.md");
    let named: string[] = [];
    const run = async (names: string[]) => {
      named = names;
      return { moves: new Map(), links: [["a", "z"]] as Array<[string, string]> };
    };
    await t.tabs.relocate([], "/p", run, nothing);
    await t.tabs.relocate(["/p/b.md"], "/p", run, nothing);
    expect([t.made[0]!.text, ...named]).toEqual(["[[a]]"]);
    expect(t.state().active?.file.dirty).toBe(false);
  });

  it("do not save text from before a crash that the user has not decided about", async () => {
    const t = setup();
    t.disk.files.set("/p/b.md", "[[a]] on disk");
    const copy = { path: "/p/b.md", name: "b.md", version: "[[a]] on disk", text: "[[a]] restored" };
    await t.tabs.restoreCopy(copy);
    const file = () => t.state().tabs.find((tab) => tab.file.path === "/p/b.md")?.file;
    expect(file()).toMatchObject({ dirty: true, news: "restored" });
    await t.tabs.relocate([], "/p", async () => {
      t.disk.files.set("/p/b.md", "[[z]] on disk");
      return { moves: new Map(), links: [["a", "z"]] };
    }, nothing);
    await vi.advanceTimersByTimeAsync(AUTOSAVE_LATEST_MS * 2);
    expect(t.disk.files.get("/p/b.md")).toBe("[[z]] on disk");
    expect(file()).toMatchObject({ dirty: true, conflict: null, news: "restored" });
    // Once the user goes on writing, it is saved.
    // A change of its links that was not possible, or not needed, does not write it either.
    expect(await t.tabs.changeDocument("/p/b.md", async () => "it is locked")).toBe("it is locked");
    expect(await t.tabs.changeDocument("/p/b.md", async () => null)).toBeNull();
    expect(await t.tabs.changeDocument("/p/none.md", async () => null)).toBe(false);
    await vi.advanceTimersByTimeAsync(0);
    expect(t.disk.files.get("/p/b.md")).not.toContain("restored");
    t.made.find((view) => view.text === "[[z]] restored")!.type("!");
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect(t.disk.files.get("/p/b.md")).toBe("[[z]] restored!");
  });

  it("show what another program changed meanwhile", async () => {
    const t = setup();
    await t.open("a");
    await t.tabs.relocate(["/a.md"], "/", async () => {
      t.disk.files.set("/z.md", "another text");
      return { moves: new Map([["/a.md", "/z.md"]]), links: [] };
    }, nothing);
    expect(t.view().text).toBe("another text");
    expect(t.state().active?.file).toMatchObject({ conflict: null, news: "readAgain", dirty: false });
    t.view().type("!");
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect(t.disk.files.get("/z.md")).toBe("another text!");
  });

  it("leave everything as it was if they fail", async () => {
    const t = setup();
    await t.open("a", "b");
    const failing = t.tabs.relocate(["/a.md"], "/", () => Promise.reject(new FileError("exists", "taken")), nothing);
    await expect(failing).rejects.toMatchObject({ kind: "exists" });
    expect(t.row()).toBe("a.md [b.md]");
    await t.tabs.show(t.id("a.md"));
    t.view().type("!");
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect(t.disk.files.get("/a.md")).toBe("text of a!");
  });

  it("leave a tab alone that was saved as another file in the question before them", async () => {
    for (const to of ["/x/a.md", null]) {
      const t = setup();
      await t.open("a");
      t.view().type("!");
      t.disk.files.set("/a.md", "by another program");
      t.disk.picked = "/mine.md";
      t.answers.push("save", "other");
      await t.tabs.relocate(["/a.md"], "/", async () => ({ moves: new Map([["/a.md", to]]), links: [] }), nothing);
      expect(t.state().active?.file).toMatchObject({ path: "/mine.md", conflict: null });
      // It is saved again as usual.
      t.view().type("?");
      await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
      expect(t.disk.files.get("/mine.md")).toBe("text of a!?");
      expect(t.disk.files.get("/a.md")).toBe("by another program");
    }
  });

  it("follow it to where it was saved, if that is in the same folder", async () => {
    const t = setup();
    t.disk.files.set("/x/a.md", "text");
    await t.tabs.openNamed("/x/a.md");
    t.view().type("!");
    t.disk.files.set("/x/a.md", "by another program");
    t.disk.picked = "/x/mine.md";
    t.answers.push("save", "other");
    await t.tabs.relocate(["/x"], "/", async () => ({ moves: new Map([["/x", "/y"]]), links: [] }), nothing);
    expect(t.state().active?.file.path).toBe("/y/mine.md");
  });

  it("do not take the focus", async () => {
    const t = setup();
    await t.open("a");
    t.view().type("!");
    const { focused } = t.view();
    await t.tabs.relocate(["/a.md"], "/", async () => ({ moves: new Map([["/a.md", "/z.md"]]), links: [] }), nothing);
    expect(t.view().focused).toBe(focused);
    await t.tabs.save();
    expect(t.view().focused).toBeGreaterThan(focused);
  });

  it("on a link leave the file it points to alone", async () => {
    const t = setup();
    t.disk.links.set("/link.md", "/a.md");
    await t.open("a");
    await t.tabs.relocate(["/link.md"], "/", async () => ({ moves: new Map([["/link.md", null]]), links: [] }), nothing);
    expect(t.row()).toBe("[a.md]");
    await t.tabs.relocate(["/link.md"], "/", async () => ({ moves: new Map([["/link.md", "/other.md"]]), links: [] }), nothing);
    expect(t.row()).toBe("[a.md]");
  });

  it("close the tabs of deleted files, and show the nearest one left", async () => {
    const t = setup();
    await t.open("a", "b", "c");
    await t.tabs.show(t.id("b.md"));
    await t.tabs.relocate(["/b.md", "/c.md"], "/", async () => ({ moves: new Map([["/b.md", null], ["/c.md", null]]), links: [] }), nothing);
    expect(t.row()).toBe("[a.md]");
    expect(t.made.filter((v) => v.destroyed)).toHaveLength(2);
    await t.tabs.relocate(["/a.md"], "/", async () => ({ moves: new Map([["/a.md", null]]), links: [] }), nothing);
    expect(t.row()).toBe("");
    expect(t.page()).toBeNull();
  });
});

describe("changes by another program", () => {
  it("reach every tab, also those behind", async () => {
    const t = setup();
    await t.open("a", "b");
    t.disk.files.set("/a.md", "new a");
    t.disk.files.set("/b.md", "new b");
    await t.tabs.look([]);
    expect(t.made.map((v) => v.text)).toEqual(["new a", "new b"]);
    expect(t.row()).toBe("a.md [b.md]");
  });

  it("wait for the running command", async () => {
    const t = setup();
    await t.open("a");
    await t.tabs.undisturbed(async () => {
      t.disk.files.set("/a.md", "new a");
      await t.tabs.look([]);
      expect(t.view().text).toBe("text of a");
    });
    await vi.advanceTimersByTimeAsync(0);
    expect(t.view().text).toBe("new a");
  });

  it("do not make two tabs follow the same file", async () => {
    const t = setup();
    t.disk.files.set("/b.md", "text of a");
    await t.open("a", "b");
    t.disk.files.delete("/a.md");
    t.disk.files.delete("/b.md");
    t.disk.files.set("/new.md", "text of a");
    await t.tabs.look(["/new.md"]);
    expect(t.state().tabs.map((tab) => [tab.file.name, tab.file.conflict])).toEqual([
      ["new.md", null],
      ["b.md", "missing"],
    ]);
  });

  it("leave files alone that have not been read yet", async () => {
    const t = setup();
    const record = (name: string) => ({ path: `/${name}.md`, half: 0 as const, temporary: false, spot: null });
    await t.tabs.restore({ tabs: [record("a"), record("b")], active: 0, beside: -1 });
    t.disk.files.set("/b.md", "new b");
    await t.tabs.look([]);
    expect(t.disk.reads).toEqual(["/a.md"]);
    await t.tabs.nextTab();
    expect(t.view().text).toBe("new b");
  });

  it("are looked at once an input method is done", async () => {
    const t = setup();
    await t.open("a");
    t.view().preedit = "日本";
    t.disk.files.set("/a.md", "new a");
    await t.tabs.look([]);
    await vi.advanceTimersByTimeAsync(LOOK_AGAIN_MS);
    expect(t.view().text).toBe("text of a");
    t.view().preedit = "";
    await vi.advanceTimersByTimeAsync(LOOK_AGAIN_MS);
    expect(t.view().text).toBe("new a");
  });

  it("follow a file however long a command made them wait", async () => {
    const t = setup();
    await t.open("a");
    await t.tabs.undisturbed(async () => {
      t.disk.files.delete("/a.md");
      t.disk.files.set("/new.md", "text of a");
      await t.tabs.look(["/new.md"]);
      // Later it is no longer among the latest.
      await t.tabs.look([]);
    });
    await vi.advanceTimersByTimeAsync(0);
    expect(t.row()).toBe("[new.md]");
  });

  it("stop for a command that begins meanwhile", async () => {
    const t = setup();
    await t.open("a", "b");
    const checked: string[] = [];
    const { check } = t.disk;
    let command: Promise<void> | undefined;
    let done = (): void => {};
    t.disk.check = async (path, version) => {
      checked.push(path);
      command ??= t.tabs.undisturbed(() => new Promise<void>((resolve) => (done = resolve)));
      return check.call(t.disk, path, version);
    };
    await t.tabs.look([]);
    await vi.advanceTimersByTimeAsync(LOOK_AGAIN_MS);
    expect(checked).toEqual(["/a.md"]);
    done();
    await command;
    await vi.advanceTimersByTimeAsync(0);
    expect(checked).toEqual(["/a.md", "/a.md", "/b.md"]);
  });
});

describe("a crash", () => {
  const untitled = { path: null, name: "Untitled", version: null, text: "draft" };
  const ofA = { path: "/a.md", name: "a.md", version: "text of a", text: "more of a" };

  it("leaves copies of all unsaved texts, but not of those given up", async () => {
    const t = setup();
    await t.tabs.newFile();
    t.view().type("one");
    await t.tabs.newFile();
    t.view().type("two");
    await vi.advanceTimersByTimeAsync(COPY_AFTER_MS);
    expect(t.copies.texts).toEqual(["one", "two"]);
    t.answers.push("discard");
    await t.tabs.closeTab();
    await vi.advanceTimersByTimeAsync(0);
    expect(t.copies.texts).toEqual(["one"]);
    // The window stays open: so does the copy.
    t.answers.push(null);
    expect(await t.tabs.mayClose()).toBe(false);
    expect(t.copies.texts).toEqual(["one"]);
    t.answers.push("discard");
    expect(await t.tabs.mayClose()).toBe(true);
    expect(t.copies.texts).toEqual([]);
  });

  it("opens texts again, each in a tab of its own", async () => {
    const t = setup();
    expect(await t.tabs.restoreCopy(untitled)).toBe(true);
    expect(await t.tabs.restoreCopy(untitled)).toBe(true);
    expect(await t.tabs.restoreCopy(ofA)).toBe(true);
    expect(t.row()).toBe("Untitled Untitled 2 [a.md]");
    expect(t.copies.texts).toEqual(["draft", "draft", "more of a"]);
    expect(t.state().tabs.every((tab) => tab.file.dirty)).toBe(true);
  });

  it("puts the text in the tab that its file has already", async () => {
    const t = setup();
    const record = (name: string) => ({ path: `/${name}.md`, half: 0 as const, temporary: false, spot: null });
    await t.tabs.restore({ tabs: [record("a"), record("b")], active: 1, beside: -1 });
    // One that has not been read, and one that has.
    await t.tabs.restoreCopy(ofA);
    expect(t.row()).toBe("[a.md] b.md");
    expect(t.view().text).toBe("more of a");
    await t.tabs.restoreCopy({ path: "/b.md", name: "b.md", version: "text of b", text: "more of b" });
    expect(t.row()).toBe("a.md [b.md]");
    expect(t.view().text).toBe("more of b");
  });

  it("does not replace what was written since", async () => {
    const t = setup();
    await t.open("a");
    t.view().type("!");
    expect(await t.tabs.restoreCopy(ofA)).toBe(true);
    expect(t.row()).toBe("a.md [a.md (restored)]");
    expect(t.view().text).toBe("more of a");
    expect(t.made[0]!.text).toBe("text of a!");
  });
});

describe("the details of a file in a tab", () => {
  /** The rows as `row`, with a + after the name of a view. */
  const rows = (t: ReturnType<typeof setup>): string =>
    t
      .state()
      .halves.filter((h) => h.tabs.length > 0)
      .map(({ tabs, active }) =>
        tabs
          .map((tab) => tab.file.name.replace(".md", "") + (tab.view ? "+" : ""))
          .map((name, i) => (tabs[i] === active ? `[${name}]` : name))
          .join(" "),
      )
      .join(" | ");
  const viewId = (t: ReturnType<typeof setup>): number => t.state().tabs.find((tab) => tab.view)?.id ?? -1;

  it("shows in the place of the page, once for each file", async () => {
    const t = setup();
    await t.open("a", "b");
    await t.tabs.show(t.id("a.md"));
    await t.tabs.showDetails();
    expect(rows(t)).toBe("a [a+] b");
    expect(t.page()).toBeNull();
    expect(t.state().active?.file.path).toBe("/a.md");
    expect(t.tabs.documentOf(viewId(t))).toBe(t.made[0]);
    // From there to the text, and back.
    await t.tabs.showDetails();
    expect(rows(t)).toBe("[a] a+ b");
    expect(t.view().text).toBe("text of a");
    await t.tabs.showDetails();
    expect(rows(t)).toBe("a [a+] b");
  });

  it("opens in the other half, and moves there", async () => {
    const t = setup();
    await t.open("a", "b");
    await t.tabs.showDetails(undefined, true);
    expect(rows(t)).toBe("a [b] | [b+]");
    expect(t.pages[0]?.text).toBe("text of b");
    expect(t.pages[1]).toBeNull();
    await t.tabs.moveAcross();
    expect(rows(t)).toBe("a b [b+]");
    await t.tabs.show(t.id("b.md"));
    await t.tabs.showDetails(undefined, true);
    expect(rows(t)).toBe("a [b] | [b+]");
  });

  it("keeps the document when the tab with its text closes, and saves it", async () => {
    const t = setup();
    await t.open("a", "b");
    await t.tabs.show(t.id("a.md"));
    await t.tabs.showDetails();
    await t.tabs.closeTab(t.id("a.md"));
    expect(rows(t)).toBe("[a+] b");
    const document = t.made[0]!;
    expect(document.destroyed).toBe(false);
    document.type("!");
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect(t.disk.files.get("/a.md")).toBe("text of a!");
    // Ctrl+S is for it too.
    document.type("?");
    await t.tabs.save();
    expect(t.disk.files.get("/a.md")).toBe("text of a!?");
    // Opened again it is the same one.
    await t.tabs.openNamed("/a.md");
    expect(t.view()).toBe(document);
    expect(rows(t)).toBe("a+ [a] b");
    await t.tabs.closeTab();
    await t.tabs.closeTab(viewId(t));
    expect(rows(t)).toBe("[b]");
    expect(document.destroyed).toBe(true);
  });

  it("asks before the last tab of a text without a file closes, and shows what it asks about", async () => {
    const t = setup();
    await t.tabs.newFile();
    t.view().type("x");
    await t.tabs.showDetails();
    const text = t.state().tabs.find((tab) => !tab.view)!.id;
    await t.tabs.closeTab(text);
    expect(t.asked).toHaveLength(0);
    await t.open("b");
    t.answers.push(null);
    await t.tabs.closeTab(viewId(t));
    expect(t.asked).toHaveLength(1);
    expect(t.state().active?.view).toBe("details");
    t.answers.push("discard");
    await t.tabs.closeTab(viewId(t));
    expect(rows(t)).toBe("[b]");
  });

  it("asks when the window closes, though no tab has the text", async () => {
    const t = setup();
    await t.tabs.newFile();
    await t.tabs.showDetails();
    const document = t.made[0]!;
    await t.tabs.closeTab(t.state().tabs.find((tab) => !tab.view)!.id);
    document.type("x");
    t.answers.push(null);
    expect(await t.tabs.mayClose()).toBe(false);
    expect(t.asked).toHaveLength(1);
  });

  it("follows and closes with its file", async () => {
    const t = setup();
    await t.open("a", "b");
    await t.tabs.show(t.id("a.md"));
    await t.tabs.showDetails();
    await t.tabs.closeTab(t.id("a.md"));
    t.disk.files.delete("/a.md");
    await t.tabs.relocate(["/a.md"], "/", async () => ({ moves: new Map([["/a.md", null]]), links: [] }), () => {});
    expect(rows(t)).toBe("[b]");
    expect(t.made[0]!.destroyed).toBe(true);
  });

  it("comes back with the project, also without a tab for the text", async () => {
    const t = setup();
    await t.open("a", "b");
    await t.tabs.showDetails(undefined, true);
    await t.tabs.closeTab(t.id("b.md"));
    const records = t.tabs.records();
    expect(records.tabs.map((r) => [r.path, r.half, r.view])).toEqual([
      ["/a.md", 0, undefined],
      ["/b.md", 1, "details"],
    ]);
    const again = setup();
    await again.tabs.restore(records);
    expect(rows(again)).toBe("[a] | [b+]");
    expect(again.tabs.documentOf(viewId(again))?.text).toBe("text of b");
    await again.tabs.showDetails();
    expect(rows(again)).toBe("[a] | b+ [b]");
  });

  it("opens the text in the half of the view, wherever it was before", async () => {
    const t = setup();
    await t.open("a", "b");
    await t.tabs.moveAcross();
    await t.tabs.showDetails();
    expect(rows(t)).toBe("[a] | b [b+]");
    await t.tabs.closeTab(t.id("b.md"));
    await t.tabs.closeTab(t.id("a.md"));
    expect(rows(t)).toBe("[b+]");
    await t.tabs.showDetails();
    expect(rows(t)).toBe("b+ [b]");
    // The same after the view has gone to the other half.
    await t.open("c");
    await t.tabs.closeTab(t.state().tabs.find((tab) => tab.file.name === "b.md" && !tab.view)!.id);
    await t.tabs.moveAcross(viewId(t));
    await t.tabs.showDetails();
    expect(rows(t)).toBe("[c] | b+ [b]");
  });

  it("keeps the focus when the text next to it is saved or read again", async () => {
    const t = setup();
    await t.open("b");
    await t.tabs.showDetails(undefined, true);
    const document = t.made[0]!;
    const { focused } = document;
    document.type("!");
    await t.tabs.save();
    t.disk.files.set("/b.md", "theirs");
    document.type("?");
    t.answers.push("disk");
    await t.tabs.save();
    expect(document.text).toBe("theirs");
    expect([document.focused, t.state().half]).toEqual([focused, 1]);
    await t.tabs.showDetails();
    await t.tabs.save();
    expect(document.focused).toBeGreaterThan(focused);
  });

  it("gives the focus to the view", async () => {
    const t = setup();
    await t.open("a");
    await t.tabs.showDetails();
    expect(t.viewFocuses).toEqual([true]);
    await t.tabs.save();
    expect(t.viewFocuses).toEqual([true, false]);
  });
});

describe("the cards of a folder", () => {
  const folders = (t: ReturnType<typeof setup>): string =>
    t.state().tabs.map((tab) => `${tab.folder ?? tab.file.path}${tab.folder !== null && tab.file.path !== null ? ` (${tab.file.path})` : ""}`).join(", ");
  const nothing = (): void => {};

  it("have one tab, in which another folder takes their place", async () => {
    const t = setup();
    await t.open("a");
    await t.tabs.showCards("/One");
    expect(folders(t)).toBe("/a.md, /One");
    expect(t.state().active).toMatchObject({ view: "cards", folder: "/One", file: { path: null } });
    expect(t.page()).toBeNull();
    expect(t.viewFocuses).toEqual([true]);
    await t.tabs.showCards("/One/Part", true);
    expect(folders(t)).toBe("/a.md, /One/Part");
    await t.tabs.show(t.id("a.md"));
    // From somewhere else a tab that shows the folder is taken.
    await t.tabs.showCards("/One/Part");
    expect(folders(t)).toBe("/a.md, /One/Part");
    await t.tabs.show(t.id("a.md"));
    await t.tabs.showCards("/Two");
    expect(folders(t)).toBe("/a.md, /Two, /One/Part");
    await t.tabs.closeTab();
    expect(folders(t)).toBe("/a.md, /One/Part");
  });

  it("take the place of an untitled text that nobody has written in", async () => {
    const t = setup();
    await t.tabs.newFile();
    await t.tabs.showCards("/One");
    expect(folders(t)).toBe("/One");
  });

  it("have the document of the selected card behind them, which is saved", async () => {
    const t = setup();
    await t.tabs.showCards("/One");
    const { id } = t.state().active!;
    expect(await t.tabs.attach(id, "/a.md")).toBe(true);
    expect(folders(t)).toBe("/One (/a.md)");
    const a = t.tabs.documentOf(id)!;
    expect(t.page()).toBeNull();
    a.type(" more");
    expect(t.state().active?.file.dirty).toBe(true);
    await t.tabs.attach(id, "/b.md");
    expect(folders(t)).toBe("/One (/b.md)");
    expect(t.disk.files.get("/a.md")).toBe("text of a more");
    expect(a.destroyed).toBe(true);
    const b = t.tabs.documentOf(id)!;
    b.type("!");
    await t.tabs.attach(id, null);
    expect(folders(t)).toBe("/One");
    expect([t.disk.files.get("/b.md"), b.destroyed]).toEqual(["text of b!", true]);
    // One that is not there is none.
    expect(await t.tabs.attach(id, "/gone.md")).toBe(true);
    expect(folders(t)).toBe("/One");
    expect(t.state().message).toBeNull();
  });

  it("leave what is being typed alone when that document opens", async () => {
    const t = setup();
    await t.tabs.showCards("/One");
    const { id } = t.state().active!;
    await t.tabs.attach(id, "/a.md");
    const commit = vi.spyOn(t.tabs.documentOf(id)!, "commitField");
    await t.tabs.attach(id, "/b.md");
    expect(commit).not.toHaveBeenCalled();
  });

  it("share a document that has a tab of its own", async () => {
    const t = setup();
    await t.open("a");
    const a = t.view();
    await t.tabs.showCards("/One");
    const { id } = t.state().active!;
    await t.tabs.attach(id, "/a.md");
    expect(t.tabs.documentOf(id)).toBe(a);
    await t.tabs.attach(id, "/b.md");
    expect(a.destroyed).toBe(false);
    // The text of the card gets a tab, and the cards keep it too.
    await t.tabs.openNamed("/b.md");
    expect(folders(t)).toBe("/a.md, /One (/b.md), /b.md");
    await t.tabs.closeTab();
    expect(folders(t)).toBe("/a.md, /One (/b.md)");
    await t.tabs.showDetails();
    expect(t.state().active).toMatchObject({ view: "details", file: { path: "/b.md" } });
    await t.tabs.showTextOf(id);
    expect(t.state().active).toMatchObject({ view: null, file: { path: "/b.md" } });
  });

  it("leave the message why a file did not open", async () => {
    const t = setup();
    await t.tabs.showCards("/One");
    const { id } = t.state().active!;
    await t.tabs.openNamed("/none.md");
    expect(t.state().message).toContain("none.md could not be opened");
    await t.tabs.attach(id, "/none.md");
    await t.tabs.attach(id, "/a.md");
    expect(t.state().message).toContain("none.md could not be opened");
  });

  it("leave a tab to a text that cannot be saved", async () => {
    const t = setup();
    await t.tabs.showCards("/One");
    const { id } = t.state().active!;
    await t.tabs.attach(id, "/a.md");
    t.tabs.documentOf(id)!.type("!");
    t.disk.files.set("/a.md", "of another program");
    await t.tabs.attach(id, "/b.md");
    expect(folders(t)).toBe("/One (/b.md), /a.md");
    expect(t.state().tabs[1]?.file).toMatchObject({ dirty: true });
    // One in which nothing was written goes with its file.
    t.disk.files.delete("/b.md");
    await t.tabs.look([]);
    await t.tabs.attach(id, null);
    expect(folders(t)).toBe("/One, /a.md");
  });

  it("save and ask before they close", async () => {
    const t = setup();
    await t.tabs.showCards("/One");
    const { id } = t.state().active!;
    await t.tabs.attach(id, "/a.md");
    t.tabs.documentOf(id)!.type("!");
    await t.tabs.closeTab();
    expect(t.row()).toBe("");
    expect(t.disk.files.get("/a.md")).toBe("text of a!");
    await t.tabs.showCards("/One");
    await t.tabs.closeTab();
    expect([t.row(), t.asked]).toEqual(["", []]);
  });

  it("follow their folder, and close when it is gone", async () => {
    const t = setup();
    await t.open("c");
    await t.tabs.showCards("/One/Part");
    const { id } = t.state().active!;
    await t.tabs.attach(id, "/a.md");
    const move = (from: string, to: string | null) => t.tabs.relocate([from], "/", async () => ({ moves: new Map([[from, to]]), links: [] }), nothing);
    await move("/On", "/Off");
    await move("/One", "/Two");
    expect(folders(t)).toBe("/c.md, /Two/Part (/a.md)");
    // Its file alone.
    await move("/a.md", null);
    expect(folders(t)).toBe("/c.md, /Two/Part");
    await t.tabs.attach(id, "/b.md");
    const b = t.tabs.documentOf(id)!;
    await move("/Two", null);
    expect(folders(t)).toBe("/c.md");
    expect(b.destroyed).toBe(true);
    expect(t.row()).toBe("[c.md]");
  });

  it("come back in the next session", async () => {
    const t = setup();
    await t.open("a");
    await t.tabs.showCards("/One");
    await t.tabs.attach(t.state().active!.id, "/b.md");
    const records = t.tabs.records();
    expect(records.tabs.map((r) => [r.path, r.view])).toEqual([
      ["/a.md", undefined],
      ["/One", "cards"],
    ]);
    const next = setup();
    await next.tabs.restore(records);
    expect(folders(next)).toBe("/a.md, /One");
    expect(next.state().active?.folder).toBe("/One");
  });
});
