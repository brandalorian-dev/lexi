import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  AUTOSAVE_IDLE_MS,
  AUTOSAVE_LATEST_MS,
  DocumentFile,
  FileError,
  fileName,
  NO_FILE,
  windowTitle,
  withExtension,
  type FileState,
  type Question,
} from "./files";
import { FakeDisk, FakeView } from "./files.fakes";

function setup() {
  const view = new FakeView();
  const disk = new FakeDisk();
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
  );
  view.onChange = () => file.documentChanged();
  const type = (text: string): void => view.type(text);
  const openFile = async (text = "old"): Promise<void> => {
    disk.files.set("/a.md", text);
    await file.read("/a.md", async () => {});
  };
  return { view, disk, file, asked, answers, type, openFile, state: () => state };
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
