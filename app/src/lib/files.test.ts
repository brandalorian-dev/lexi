import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  AUTOSAVE_IDLE_MS,
  AUTOSAVE_LATEST_MS,
  COPY_AFTER_MS,
  DocumentFile,
  FileError,
  fileName,
  NO_FILE,
  windowTitle,
  withExtension,
  type FileState,
  type Question,
} from "./files";
import { FakeCopies, FakeDisk, FakeView } from "./files.fakes";

function setup() {
  const view = new FakeView();
  const disk = new FakeDisk();
  const copies = new FakeCopies();
  const asked: Question[] = [];
  const answers: Array<string | null> = [];
  let state: FileState = NO_FILE;
  const file = new DocumentFile(
    view,
    disk,
    async (question) => {
      asked.push(question);
      if (answers.length === 0) throw new Error(`unexpected question: ${question.title}`);
      return answers.shift() as never;
    },
    (s) => (state = s),
    undefined,
    undefined,
    (copy) => (copy ? copies.keep(1, copy) : copies.drop(1)),
  );
  view.onChange = () => file.documentChanged();
  const type = (text: string): void => view.type(text);
  const openFile = async (text = "old"): Promise<void> => {
    disk.files.set("/a.md", text);
    await file.read("/a.md", async () => {});
  };
  return { view, disk, copies, file, asked, answers, type, openFile, state: () => state };
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("names", () => {
  it("come from paths of both systems", () => {
    expect(fileName("C:\\Users\\me\\one.md")).toBe("one.md");
    expect(fileName("/home/me/one.md")).toBe("one.md");
  });

  it("get an ending when typed without one", () => {
    expect(withExtension("/a/Chapter 1. The start")).toBe("/a/Chapter 1. The start.md");
    expect(withExtension("/a/one.MD")).toBe("/a/one.MD");
    expect(withExtension("/a/one.txt")).toBe("/a/one.txt");
  });

  it("are marked in the title while there are unsaved changes", () => {
    expect(windowTitle({ name: "a.md", dirty: false })).toBe("a.md – Lexi");
    expect(windowTitle({ name: "a.md", dirty: true })).toBe("● a.md – Lexi");
    expect(windowTitle(null)).toBe("Lexi");
  });
});

describe("autosave", () => {
  it("writes a named file a few seconds after the last change", async () => {
    const t = setup();
    await t.openFile();
    t.type("1");
    expect(t.state().dirty).toBe(true);
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS - 1);
    t.type("2");
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS - 1);
    expect(t.disk.writes).toBe(0);
    await vi.advanceTimersByTimeAsync(1);
    expect(t.disk.files.get("/a.md")).toBe("old12");
    expect(t.state().dirty).toBe(false);
  });

  it("does not wait for ever while typing goes on", async () => {
    const t = setup();
    await t.openFile();
    for (let ms = 0; ms < AUTOSAVE_LATEST_MS; ms += 1_000) {
      t.type(".");
      await vi.advanceTimersByTimeAsync(1_000);
    }
    expect(t.disk.writes).toBe(1);
  });

  it("keeps what is typed during a write for the next one", async () => {
    const t = setup();
    await t.openFile();
    t.type("1");
    t.disk.during = () => t.type("2");
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect(t.disk.files.get("/a.md")).toBe("old1");
    expect(t.state().dirty).toBe(true);
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect(t.disk.files.get("/a.md")).toBe("old12");
    expect(t.state().dirty).toBe(false);
  });

  it("writes nothing when the text is back to what is on disk", async () => {
    const t = setup();
    await t.openFile();
    t.type("");
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect(t.disk.writes).toBe(0);
    expect(t.state().dirty).toBe(false);
  });

  it("does not touch untitled text", async () => {
    const t = setup();
    t.type("text");
    await vi.advanceTimersByTimeAsync(AUTOSAVE_LATEST_MS);
    expect(t.disk.writes).toBe(0);
    expect(t.state().dirty).toBe(true);
  });

  it("stops without a question when another program changed the file", async () => {
    const t = setup();
    await t.openFile();
    t.disk.files.set("/a.md", "theirs");
    t.type("1");
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect(t.state().conflict).toBe("changed");
    t.type("2");
    await vi.advanceTimersByTimeAsync(AUTOSAVE_LATEST_MS);
    expect(t.disk.files.get("/a.md")).toBe("theirs");
    expect(t.asked).toHaveLength(0);
  });

  it("reports a failure and tries again after the next change", async () => {
    const t = setup();
    await t.openFile();
    t.disk.fail = new FileError("other", "disk full");
    t.type("1");
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect(t.state().message).toContain("disk full");
    expect(t.state().dirty).toBe(true);
    t.disk.fail = null;
    t.type("2");
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect(t.disk.files.get("/a.md")).toBe("old12");
    expect(t.state().message).toBeNull();
  });

  it("tries again after a failure without another change", async () => {
    const t = setup();
    await t.openFile();
    t.disk.fail = new FileError("other", "held by a scanner");
    t.type("1");
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    t.disk.fail = null;
    await vi.advanceTimersByTimeAsync(AUTOSAVE_LATEST_MS);
    expect(t.disk.files.get("/a.md")).toBe("old1");
    expect(t.state()).toMatchObject({ dirty: false, message: null });
  });

  it("goes on while a file dialog is open", async () => {
    const t = setup();
    await t.openFile();
    t.type("1");
    let cancel = (): void => {};
    t.disk.pickSave = () => new Promise((resolve) => (cancel = () => resolve(null)));
    const saving = t.file.saveAs();
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect(t.state()).toMatchObject({ picking: true, dirty: false });
    expect(t.disk.files.get("/a.md")).toBe("old1");
    cancel();
    await saving;
    expect(t.state().picking).toBe(false);
  });

  it("says so when the engine has crashed", async () => {
    const t = setup();
    await t.openFile();
    t.type("1");
    t.view.crashed = true;
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect(t.state().message).toContain("could not be saved");
  });

  it("is off while the timing harness types", async () => {
    const t = setup();
    await t.openFile();
    await t.file.undisturbed(async () => {
      t.type("junk");
      await vi.advanceTimersByTimeAsync(AUTOSAVE_LATEST_MS);
      expect(t.disk.writes).toBe(0);
      t.view.load("old");
    });
    t.file.documentChanged();
    await vi.advanceTimersByTimeAsync(AUTOSAVE_LATEST_MS);
    expect(t.disk.writes).toBe(0);
    expect(t.state().dirty).toBe(false);
  });
});

describe("a conflict", () => {
  async function conflict() {
    const t = setup();
    await t.openFile();
    t.disk.files.set("/a.md", "theirs");
    t.type("1");
    return t;
  }

  it("keeps the user's version", async () => {
    const t = await conflict();
    t.answers.push("mine");
    await t.file.save();
    expect(t.disk.files.get("/a.md")).toBe("old1");
    expect(t.state()).toMatchObject({ conflict: null, dirty: false });
  });

  it("takes the version on disk", async () => {
    const t = await conflict();
    t.answers.push("disk");
    await t.file.save();
    expect(t.view.text).toBe("theirs");
    expect(t.disk.files.get("/a.md")).toBe("theirs");
    expect(t.state()).toMatchObject({ conflict: null, dirty: false });
  });

  it("saves the user's version elsewhere", async () => {
    const t = await conflict();
    t.answers.push("other");
    t.disk.picked = "/b.md";
    await t.file.save();
    expect(t.disk.files.get("/a.md")).toBe("theirs");
    expect(t.disk.files.get("/b.md")).toBe("old1");
    expect(t.state()).toMatchObject({ path: "/b.md", conflict: null, dirty: false });
  });

  it("changes nothing when cancelled, and does not let the window close", async () => {
    const t = await conflict();
    t.answers.push(null);
    await t.file.save();
    expect(t.state()).toMatchObject({ conflict: "changed", dirty: true });
    t.answers.push(null);
    expect(await t.file.mayClose()).toBe(false);
    expect(t.disk.files.get("/a.md")).toBe("theirs");
  });

  it("is found by Save when the file is gone, even without changes", async () => {
    const t = setup();
    await t.openFile();
    t.disk.files.delete("/a.md");
    t.answers.push("mine");
    await t.file.save();
    expect(t.disk.files.get("/a.md")).toBe("old");
  });
});

describe("a file that is gone", () => {
  async function gone() {
    const t = setup();
    await t.openFile();
    t.disk.files.delete("/a.md");
    t.answers.push(null);
    await t.file.save();
    expect(t.state().conflict).toBe("missing");
    return t;
  }

  it("is not replaced unseen when it has come back", async () => {
    const t = await gone();
    t.disk.files.set("/a.md", "theirs");
    t.answers.push("mine", null);
    await t.file.resolve();
    expect(t.asked.at(-1)?.title).toContain("was changed");
    expect(t.disk.files.get("/a.md")).toBe("theirs");
    expect(t.state().conflict).toBe("changed");
  });

  it("is asked about before the window closes, even without new changes", async () => {
    const t = await gone();
    t.answers.push(null);
    expect(await t.file.mayClose()).toBe(false);
    t.answers.push("save", "mine");
    expect(await t.file.mayClose()).toBe(true);
    expect(t.disk.files.get("/a.md")).toBe("old");
  });

  it("can be given up", async () => {
    const t = await gone();
    t.answers.push("discard");
    expect(await t.file.mayClose()).toBe(true);
  });
});

describe("saving", () => {
  it("asks for a name the first time only", async () => {
    const t = setup();
    t.type("text");
    t.disk.picked = "/new";
    await t.file.save();
    expect(t.disk.files.get("/new.md")).toBe("text");
    expect(t.state()).toMatchObject({ path: "/new.md", name: "new.md", dirty: false });
    t.disk.picked = null;
    t.type("!");
    await t.file.save();
    expect(t.disk.files.get("/new.md")).toBe("text!");
  });

  it("asks before replacing a file whose ending was left out", async () => {
    const t = setup();
    t.disk.files.set("/new.md", "precious");
    t.type("text");
    t.disk.picked = "/new";
    t.answers.push(null);
    await t.file.saveAs();
    expect(t.disk.files.get("/new.md")).toBe("precious");
    expect(t.state().path).toBeNull();
    t.answers.push("replace");
    await t.file.saveAs();
    expect(t.disk.files.get("/new.md")).toBe("text");
  });

  it("does not write unchanged text", async () => {
    const t = setup();
    await t.openFile();
    await t.file.save();
    expect(t.disk.writes).toBe(0);
  });
});

describe("letting the text go", () => {
  it("asks about untitled text", async () => {
    const t = setup();
    t.type("text");
    t.answers.push(null);
    expect(await t.file.mayClose()).toBe(false);
    expect(t.view.text).toBe("text");
    t.answers.push("save");
    t.disk.picked = "/kept.md";
    expect(await t.file.mayClose()).toBe(true);
    expect(t.disk.files.get("/kept.md")).toBe("text");
  });

  it("keeps untitled text when Save As is cancelled", async () => {
    const t = setup();
    t.type("text");
    t.answers.push("save");
    t.disk.picked = null;
    expect(await t.file.mayClose()).toBe(false);
    expect(t.view.text).toBe("text");
  });

  it("lets an empty or saved document close without a question", async () => {
    const t = setup();
    expect(await t.file.mayClose()).toBe(true);
    await t.openFile();
    t.type("1");
    expect(await t.file.mayClose()).toBe(true);
    expect(t.disk.files.get("/a.md")).toBe("old1");
  });

  it("asks when a named file cannot be saved", async () => {
    const t = setup();
    await t.openFile();
    t.type("1");
    t.disk.fail = new FileError("readOnly", "read-only");
    t.answers.push(null);
    expect(await t.file.mayClose()).toBe(false);
    expect(t.asked[0]?.text).toContain("read-only");
  });

  it("does not save what the user gave up, unless it stays open", async () => {
    const t = setup();
    await t.openFile();
    t.type("1");
    t.disk.fail = new FileError("other", "disk full");
    t.answers.push("discard");
    expect(await t.file.mayClose()).toBe(true);
    t.disk.fail = null;
    await vi.advanceTimersByTimeAsync(AUTOSAVE_LATEST_MS);
    expect(t.disk.writes).toBe(0);
    t.file.resume();
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect(t.disk.files.get("/a.md")).toBe("old1");
  });

  it("counts text an input method has not committed", async () => {
    const t = setup();
    t.view.preedit = "日本";
    t.answers.push(null);
    expect(await t.file.mayClose()).toBe(false);
    expect(t.view.text).toBe("日本");

    const named = setup();
    await named.openFile();
    named.type("1");
    named.disk.during = () => (named.view.preedit = "語");
    expect(await named.file.mayClose()).toBe(true);
    expect(named.disk.files.get("/a.md")).toBe("old1語");
  });

  it("counts a value still being typed in a field", async () => {
    const t = setup();
    await t.openFile();
    t.view.field = "1";
    await t.file.save();
    expect(t.disk.files.get("/a.md")).toBe("old1");
    t.view.field = "2";
    // Also one typed during the write.
    t.disk.during = () => (t.view.field = "3");
    expect(await t.file.mayClose()).toBe(true);
    expect(t.disk.files.get("/a.md")).toBe("old123");
  });

  it("lets the user leave after the engine crashed", async () => {
    const t = setup();
    await t.openFile();
    t.type("1");
    t.view.crashed = true;
    t.answers.push(null);
    expect(await t.file.mayClose()).toBe(false);
    t.answers.push("discard");
    expect(await t.file.mayClose()).toBe(true);
  });

  it("runs one command at a time", async () => {
    const t = setup();
    t.type("text");
    t.answers.push("discard");
    const first = t.file.mayClose();
    expect(await t.file.mayClose()).toBe(false);
    expect(await first).toBe(true);
    expect(t.asked).toHaveLength(1);
  });
});

describe("another program", () => {
  it("changes the file: it is read again if there is no unsaved text", async () => {
    const t = setup();
    await t.openFile();
    t.disk.files.set("/a.md", "theirs");
    expect(await t.file.look([])).toBe(true);
    expect(t.view).toMatchObject({ text: "theirs", reloads: 1, focused: 0 });
    expect(t.state()).toMatchObject({ dirty: false, conflict: null, message: null });
    expect(t.state().news).toBe("readAgain");
    // The next save knows the new version.
    t.type("!");
    expect(t.state().news).toBeNull();
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect(t.disk.files.get("/a.md")).toBe("theirs!");
    // Lexi's own version is nothing new.
    await t.file.look([]);
    expect(t.view.reloads).toBe(1);
  });

  it("changes the file: unsaved text stays, and it is a conflict", async () => {
    const t = setup();
    await t.openFile();
    t.type("!");
    t.disk.files.set("/a.md", "theirs");
    await t.file.look([]);
    expect(t.view.text).toBe("old!");
    expect(t.state()).toMatchObject({ dirty: true, conflict: "changed", news: null });
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect(t.disk.files.get("/a.md")).toBe("theirs");
    // It changes the file back: autosave goes on.
    t.disk.files.set("/a.md", "old");
    await t.file.look([]);
    expect(t.state().conflict).toBeNull();
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect(t.disk.files.get("/a.md")).toBe("old!");
  });

  it("keeps what is typed while the changed file is read", async () => {
    const t = setup();
    await t.openFile();
    t.disk.files.set("/a.md", "theirs");
    const { read } = t.disk;
    t.disk.read = async (path) => {
      const now = await read.call(t.disk, path);
      t.type("!");
      return now;
    };
    await t.file.look([]);
    expect(t.view.text).toBe("old!");
    expect(t.state().conflict).toBe("changed");
  });

  it("leaves text of an input method alone", async () => {
    const t = setup();
    await t.openFile();
    t.view.preedit = "日本";
    t.disk.files.set("/a.md", "theirs");
    expect(await t.file.look([])).toBe(false);
    expect(t.view).toMatchObject({ text: "old", preedit: "日本" });
    expect(t.state().conflict).toBeNull();
  });

  it("waits for an autosave, and compares again if one came between", async () => {
    const t = setup();
    await t.openFile();
    t.type("!");
    let saving: Promise<unknown> | undefined;
    const { check } = t.disk;
    t.disk.check = async (path, version) => {
      if (!saving) {
        saving = vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
        await saving;
      }
      return check.call(t.disk, path, version);
    };
    await t.file.look([]);
    expect(t.state()).toMatchObject({ dirty: false, conflict: null, news: null });
    expect(t.view.reloads).toBe(0);
    expect(t.disk.files.get("/a.md")).toBe("old!");
  });

  it("moves the file: it is followed, with its unsaved text", async () => {
    const t = setup();
    await t.openFile();
    t.type("!");
    t.disk.files.delete("/a.md");
    t.disk.files.set("/b/new.md", "old");
    await t.file.look(["/b/other.md", "/b/new.md"]);
    expect(t.state()).toMatchObject({ path: "/b/new.md", name: "new.md", conflict: null, dirty: true });
    expect(t.state().news).toBe("followed");
    expect(t.file.has("/b/new.md")).toBe(true);
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect([...t.disk.files]).toEqual([["/b/new.md", "old!"]]);
  });

  it("removes the file: not followed if it is not clear where to", async () => {
    const t = setup();
    await t.openFile();
    t.disk.files.delete("/a.md");
    t.disk.files.set("/b.md", "old");
    t.disk.files.set("/c.md", "old");
    await t.file.look(["/b.md", "/c.md"]);
    expect(t.state()).toMatchObject({ path: "/a.md", conflict: "missing" });
    // One of them goes: now it is.
    t.disk.files.delete("/c.md");
    await t.file.look(["/b.md", "/c.md"]);
    expect(t.state()).toMatchObject({ path: "/b.md", conflict: null });
  });

  it("removes an empty file, which is like any other", async () => {
    const t = setup();
    await t.openFile("");
    t.disk.files.delete("/a.md");
    t.disk.files.set("/b.md", "");
    await t.file.look(["/b.md"]);
    expect(t.state()).toMatchObject({ path: "/a.md", conflict: "missing" });
  });

  it("puts something in its place that is not text", async () => {
    const t = setup();
    await t.openFile();
    t.disk.files.set("/a.md", "picture");
    t.disk.read = () => Promise.reject(new FileError("notText", "no"));
    await t.file.look([]);
    expect(t.view.text).toBe("old");
    expect(t.state().conflict).toBe("changed");
  });

  it("does nothing about a drive that is away", async () => {
    const t = setup();
    await t.openFile();
    t.disk.fail = new FileError("other", "away");
    await t.file.look([]);
    expect(t.state()).toMatchObject({ conflict: null, message: null });
  });

  it("waits while a command runs", async () => {
    const t = setup();
    await t.openFile();
    t.disk.files.set("/a.md", "theirs");
    let looked: boolean | undefined;
    await t.file.undisturbed(async () => void (looked = await t.file.look([])));
    expect(looked).toBe(false);
    expect(t.view.text).toBe("old");
  });

  it("changes the file after the engine crashed: the text stays to be copied", async () => {
    const t = setup();
    vi.spyOn(console, "error").mockImplementation(() => {});
    await t.openFile();
    t.view.crashed = true;
    t.disk.files.set("/a.md", "theirs");
    await t.file.look([]);
    expect(t.view.text).toBe("old");
    expect(t.state().conflict).toBe("changed");
    vi.restoreAllMocks();
  });

  it("changes only upper and lower case in the name, on a drive that ignores it", async () => {
    const t = setup();
    let real = "/Real/Book/a.md";
    t.disk.identity = async () => real;
    t.disk.files.set("/link/book/a.md", "old");
    await t.file.read("/link/book/a.md", async () => {});
    await t.file.look([]);
    expect(t.state()).toMatchObject({ path: "/link/book/a.md", news: null });
    real = "/Real/BOOK/A.md";
    await t.file.look([]);
    expect(t.state()).toMatchObject({ path: "/link/BOOK/A.md", name: "A.md", news: "followed" });
    expect(t.file.has(real)).toBe(true);
  });

  it("does not bring back autosave for text that the user gave up", async () => {
    const t = setup();
    await t.openFile();
    t.type("!");
    t.disk.fail = new FileError("other", "full");
    t.answers.push("discard");
    // It is being compared when the question comes.
    let answer = (): void => {};
    const { check } = t.disk;
    t.disk.check = async (path, version) => {
      await new Promise<void>((resolve) => (answer = resolve));
      return check.call(t.disk, path, version);
    };
    const looking = t.file.look([]);
    await vi.advanceTimersByTimeAsync(0);
    const release = answer;
    t.disk.write = () => Promise.reject(new FileError("other", "full"));
    expect(await t.file.mayClose()).toBe(true);
    t.disk.fail = null;
    release();
    expect(await looking).toBe(false);
    const written = vi.fn(async () => "x");
    t.disk.write = written;
    await vi.advanceTimersByTimeAsync(AUTOSAVE_LATEST_MS);
    expect(written).not.toHaveBeenCalled();
    // The window stays open after all.
    t.file.resume();
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect(written).toHaveBeenCalledOnce();
  });
});

describe("copies for after a crash", () => {
  it("are kept of text without a file, soon after each change, and go when it is saved", async () => {
    const t = setup();
    t.type("a");
    await vi.advanceTimersByTimeAsync(COPY_AFTER_MS);
    expect(t.copies.kept.get(1)).toEqual({ path: null, name: "Untitled", version: null, text: "a" });
    t.type("b");
    await vi.advanceTimersByTimeAsync(COPY_AFTER_MS);
    expect(t.copies.texts).toEqual(["ab"]);
    t.disk.picked = "/new.md";
    await t.file.saveAs();
    await vi.advanceTimersByTimeAsync(0);
    expect(t.copies.texts).toEqual([]);
  });

  it("are kept while typing does not stop, before autosave comes", async () => {
    const t = setup();
    await t.openFile();
    for (let i = 0; i < 10; i++) {
      t.type("x");
      await vi.advanceTimersByTimeAsync(1_000);
    }
    expect(t.disk.writes).toBe(0);
    expect(t.copies.kept.get(1)).toMatchObject({ path: "/a.md", version: "old" });
    // At most the last 5 seconds are missing.
    expect(t.copies.texts[0]!.length).toBeGreaterThanOrEqual("old".length + 5);
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect(t.disk.files.get("/a.md")).toBe("oldxxxxxxxxxx");
    expect(t.copies.texts).toEqual([]);
  });

  it("are not needed if autosave is sooner, or if nothing has changed after all", async () => {
    const t = setup();
    const keep = vi.spyOn(t.copies, "keep");
    await t.openFile();
    t.type("!");
    await vi.advanceTimersByTimeAsync(COPY_AFTER_MS);
    expect(t.disk.files.get("/a.md")).toBe("old!");
    expect(keep).not.toHaveBeenCalled();
  });

  it("are kept in a conflict, also if nothing was written", async () => {
    const t = setup();
    await t.openFile();
    t.disk.files.delete("/a.md");
    await t.file.look([]);
    await vi.advanceTimersByTimeAsync(COPY_AFTER_MS);
    expect(t.copies.texts).toEqual(["old"]);
    t.disk.files.set("/a.md", "old");
    await t.file.look([]);
    await vi.advanceTimersByTimeAsync(0);
    expect(t.copies.texts).toEqual([]);
  });

  it("follow the file to another path", async () => {
    const t = setup();
    await t.openFile();
    t.disk.fail = new FileError("other", "full");
    t.type("!");
    await vi.advanceTimersByTimeAsync(COPY_AFTER_MS);
    t.disk.fail = null;
    t.disk.files.delete("/a.md");
    t.disk.files.set("/b.md", "old");
    await t.file.look(["/b.md"]);
    t.disk.fail = new FileError("other", "full");
    await vi.advanceTimersByTimeAsync(COPY_AFTER_MS);
    expect(t.copies.kept.get(1)).toMatchObject({ path: "/b.md", text: "old!" });
  });

  it("leave out what the timing harness types, and keep the last one if the engine crashes", async () => {
    const t = setup();
    vi.spyOn(console, "error").mockImplementation(() => {});
    await t.file.undisturbed(async () => {
      t.type("x");
      await vi.advanceTimersByTimeAsync(COPY_AFTER_MS * 2);
      expect(t.copies.texts).toEqual([]);
    });
    await vi.advanceTimersByTimeAsync(COPY_AFTER_MS);
    expect(t.copies.texts).toEqual(["x"]);
    t.type("y");
    t.view.crashed = true;
    await vi.advanceTimersByTimeAsync(COPY_AFTER_MS);
    expect(t.copies.texts).toEqual(["x"]);
    vi.restoreAllMocks();
  });
});

describe("text from before a crash", () => {
  const copy = { path: "/a.md", name: "a.md", version: "old", text: "old and new" };
  const show = async (): Promise<void> => {};

  it("is unsaved, and the disk stays as it is until something is written", async () => {
    const t = setup();
    t.disk.files.set("/a.md", "old");
    expect(await t.file.restore(copy, show)).toBe(true);
    expect(t.view.text).toBe("old and new");
    expect(t.state()).toMatchObject({ path: "/a.md", dirty: true, conflict: null, news: "restored" });
    expect(t.copies.texts).toEqual(["old and new"]);
    t.file.resume();
    await t.file.look([]);
    await vi.advanceTimersByTimeAsync(AUTOSAVE_LATEST_MS);
    expect(t.disk.files.get("/a.md")).toBe("old");
    t.type("er");
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect(t.disk.files.get("/a.md")).toBe("old and newer");
    expect(t.copies.texts).toEqual([]);
  });

  it("can be saved as it is", async () => {
    const t = setup();
    t.disk.files.set("/a.md", "old");
    await t.file.restore(copy, show);
    await t.file.save();
    expect(t.disk.files.get("/a.md")).toBe("old and new");
    expect(t.state()).toMatchObject({ dirty: false, news: null });
  });

  it("is a conflict if the file has changed since or is gone", async () => {
    const t = setup();
    t.disk.files.set("/a.md", "theirs");
    await t.file.restore(copy, show);
    expect(t.state().conflict).toBe("changed");
    t.answers.push("disk");
    await t.file.resolve();
    expect(t.view.text).toBe("theirs");
    t.disk.files.delete("/a.md");
    await t.file.restore(copy, show);
    expect(t.state()).toMatchObject({ conflict: "missing", dirty: true });
    t.answers.push("mine");
    await t.file.resolve();
    expect(t.disk.files.get("/a.md")).toBe("old and new");
  });

  it("is nothing new if it is on disk already", async () => {
    const t = setup();
    t.disk.files.set("/a.md", "old and new");
    expect(await t.file.restore({ ...copy, version: "old and new" }, show)).toBe(true);
    expect(t.state()).toMatchObject({ dirty: false, conflict: null, news: null });
    expect(t.copies.texts).toEqual([]);
  });

  it("says if it could not be kept", async () => {
    const t = setup();
    vi.spyOn(console, "error").mockImplementation(() => {});
    t.copies.fail = true;
    expect(await t.file.restore({ ...copy, path: null, version: null }, show)).toBe(false);
    expect(t.view.text).toBe("old and new");
    vi.restoreAllMocks();
  });
});
