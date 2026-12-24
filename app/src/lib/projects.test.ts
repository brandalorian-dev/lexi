import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { FileError } from "./files";
import { FakeDisk, FakeView } from "./files.fakes";
import type { ProjectData, ProjectItem } from "./project";
import { folder, sampleItems, text } from "./project.fakes";
import { KEEP_AFTER_MS, NO_PROJECTS, Projects, type ProjectBackend, type ProjectsState } from "./projects";
import type { StoredSession } from "./session";
import { NO_TABS, Tabs, type TabsState } from "./tabs";

/** Projects in memory, with real tabs. */
function setup() {
  const disk = new FakeDisk();
  const projects = new Map<string, ProjectData>();
  const sessions = new Map<string, StoredSession>();
  const opened: string[] = [];
  const add = (root: string, items: ProjectItem[] = sampleItems()): void => {
    projects.set(root, { root, name: root.slice(1), readable: true, items, problems: [] });
    const addFiles = (of: readonly ProjectItem[]): void => {
      for (const item of of) {
        if (item.kind === "text") disk.files.set(`${root}/${item.path}`, `text of ${item.name}`);
        addFiles(item.items);
      }
    };
    addFiles(items);
  };
  add("/Saga");
  add("/Other", [folder("Publications", [folder("Publications/Two", [text("Publications/Two/A.md")])], true)]);
  const get = (root: string): ProjectData => {
    const project = projects.get(root);
    if (!project) throw new FileError("notAProject", "no");
    return project;
  };
  const backend: ProjectBackend = {
    async open(root) {
      const project = get(root);
      opened.unshift(...(opened.includes(root) ? [] : [root]));
      return { project, session: JSON.parse(JSON.stringify(sessions.get(root) ?? null)) };
    },
    read: async (root) => get(root),
    async create(parent, name, manuscript) {
      if (projects.has(`${parent}${name}`)) throw new FileError("exists", "exists");
      add(`${parent}${name}`, sampleItems());
      return { root: `${parent}${name}`, first: manuscript === null ? null : "Publications/One/Start.md" };
    },
    async createFile(root, { folder: place }, name) {
      const path = `${place}/${name}.md`;
      if (disk.files.has(`${root}/${path}`)) throw new FileError("exists", "exists");
      disk.files.set(`${root}/${path}`, "");
      const project = get(root);
      const put = (of: readonly ProjectItem[]): ProjectItem[] =>
        of.map((i) => ({ ...i, items: i.path === place ? [...i.items, text(path)] : put(i.items) }));
      projects.set(root, { ...project, items: put(project.items) });
      return { path, unordered: false };
    },
    recent: async () => opened.map((root) => ({ root, name: root.slice(1) })),
    isThere: async (root) => projects.has(root),
    forget: async (root) => void opened.splice(opened.indexOf(root), 1),
    leave: async (root, session) => void sessions.set(root, session),
    likelyFolder: async () => "/",
    pickFolder: async () => disk.picked,
  };
  let tabsState: TabsState = NO_TABS;
  let state: ProjectsState = NO_PROJECTS;
  const answers: Array<string | null> = [];
  const tabs: Tabs<FakeView> = new Tabs<FakeView>(
    { show: () => {} },
    () => new FakeView(),
    disk,
    async () => answers.shift() as never,
    (s) => {
      tabsState = s;
      p.tabsChanged(s);
    },
  );
  const p: Projects = new Projects(tabs, backend, (s) => (state = s));
  const item = (path: string): ProjectItem => {
    const find = (of: readonly ProjectItem[]): ProjectItem | undefined =>
      of.flatMap((i) => (i.path === path ? [i] : [find(i.items)])).find((i) => i);
    const found = find(state.project?.items ?? []);
    if (!found) throw new Error(`no ${path}`);
    return found;
  };
  const row = (): string =>
    tabsState.tabs
      .map((t) => [(t.temporary ? "~" : "") + t.file.name, t === tabsState.active] as const)
      .map(([name, shown]) => (shown ? `[${name}]` : name))
      .join(" ");
  return { p, tabs, disk, projects, sessions, answers, item, row, state: () => state };
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

const START = "Publications/One/Start.md";
const END = "Publications/One/End.md";

describe("opening a project", () => {
  it("shows its tree and brings back its tabs", async () => {
    const t = setup();
    await t.p.open("/Saga");
    expect(t.state()).toMatchObject({ project: { name: "Saga" }, selected: null, message: null });
    expect([...t.state().open]).toEqual(["Publications", "Publications/One"]);
    await t.p.openItem(t.item(START), true);
    await t.p.openItem(t.item(END), false);
    t.p.toggle("Research");
    await t.p.open("/Other");
    expect(t.state().project?.name).toBe("Other");
    expect(t.row()).toBe("");
    await t.p.open("/Saga");
    expect(t.row()).toBe("Start.md [~End.md]");
    expect(t.state().selected).toBe(END);
    expect(t.state().open.has("Research")).toBe(true);
  });

  it("saves or asks first, and stays if the user cancels", async () => {
    const t = setup();
    await t.tabs.newFile();
    await t.tabs.openText("");
    const view = (t.tabs as unknown as { active: { document: FakeView } }).active.document;
    view.type("draft");
    t.answers.push(null);
    await t.p.open("/Saga");
    expect(t.state().project).toBeNull();
    expect(t.row()).toBe("[Untitled]");
    t.answers.push("discard");
    await t.p.open("/Saga");
    expect(t.state().project?.name).toBe("Saga");
    expect(t.row()).toBe("");
  });

  it("says why it cannot, and leaves the open one alone", async () => {
    const t = setup();
    await t.p.open("/Saga");
    await t.p.openItem(t.item(START), true);
    await t.p.open("/nothing");
    expect(t.state().message).toContain("nothing is not a Lexi project");
    expect(t.state().project?.name).toBe("Saga");
    expect(t.row()).toBe("[Start.md]");
    // Choosing the open one again closes nothing.
    t.disk.picked = "/Saga";
    await t.p.pick();
    expect(t.row()).toBe("[Start.md]");
    expect(t.state().message).toBeNull();
  });

  it("opens a new one with its first file", async () => {
    const t = setup();
    const { root, first } = await t.p.create("/", "New", " Book ");
    expect(first).toBe(START);
    await t.p.open(root, first);
    expect(t.row()).toBe("[Start.md]");
    expect(t.state().selected).toBe(START);
    expect((await t.p.create("/", "Empty", " ")).first).toBeNull();
    await expect(t.p.create("/", "New", "")).rejects.toMatchObject({ kind: "exists" });
  });

  it("opens what was named at start, and lists the projects of before", async () => {
    const t = setup();
    await t.p.open("/Other");
    await t.p.close();
    expect(t.state()).toMatchObject({ project: null, recent: [{ root: "/Other", name: "Other" }] });
    t.projects.delete("/Other");
    await t.p.start({ project: "/Saga", file: `/Saga/${END}` });
    expect(t.row()).toBe("[End.md]");
    expect(t.state().recent.map((r) => r.root)).toEqual(["/Saga", "/Other"]);
    expect([...t.state().gone]).toEqual(["/Other"]);
    await t.p.forget("/Other");
    expect(t.state().recent).toHaveLength(1);
  });
});

describe("what is kept", () => {
  it("is written a moment after a change, and when leaving", async () => {
    const t = setup();
    await t.p.open("/Saga");
    await t.p.openItem(t.item(START), true);
    expect(t.sessions.size).toBe(0);
    await vi.advanceTimersByTimeAsync(KEEP_AFTER_MS);
    expect(t.sessions.get("/Saga")).toMatchObject({ tabs: [{ place: START }], active: 0 });
    await t.p.openItem(t.item(END), true);
    await t.p.close();
    await vi.advanceTimersByTimeAsync(KEEP_AFTER_MS * 2);
    // Closing the tabs did not empty it.
    expect(t.sessions.get("/Saga")?.tabs).toHaveLength(2);
  });
});

describe("the tree", () => {
  it("opens a clicked file in the temporary tab, and a double click keeps it", async () => {
    const t = setup();
    await t.p.open("/Saga");
    await t.p.openItem(t.item(START), false);
    await t.p.openItem(t.item(END), false);
    expect(t.row()).toBe("[~End.md]");
    void t.p.openItem(t.item(START), false);
    void t.p.openItem(t.item(START), false);
    await t.p.openItem(t.item(START), true);
    expect(t.row()).toBe("[Start.md]");
  });

  it("follows the tab that shows", async () => {
    const t = setup();
    await t.p.open("/Saga");
    await t.p.openItem(t.item(START), true);
    await t.p.openItem(t.item("Archive/Old.md"), true);
    t.p.toggle("Publications");
    await t.tabs.previousTab();
    expect(t.state().selected).toBe(START);
    expect(t.state().open.has("Publications")).toBe(true);
  });
});

describe("a new file", () => {
  it("gets its name in the tree and opens", async () => {
    const t = setup();
    await t.p.open("/Saga");
    t.p.select("Research");
    await t.p.newFile();
    expect(t.state().naming).toMatchObject({ place: { folder: "Research", after: null }, error: null });
    expect(t.state().open.has("Research")).toBe(true);
    await t.p.finishNaming(" Notes ");
    expect(t.state().naming).toBeNull();
    expect(t.row()).toBe("[Notes.md]");
    expect(t.state().selected).toBe("Research/Notes.md");
    await t.p.newFile();
    await t.p.finishNaming("Notes");
    expect(t.state().naming?.error).toContain("already");
    await t.p.finishNaming("  ");
    expect(t.state().naming).toBeNull();
    expect(t.row()).toBe("[Notes.md]");
  });

  it("can be asked for again while its name is still missing", async () => {
    const t = setup();
    await t.p.open("/Saga");
    await t.p.newFile();
    await t.p.finishNaming("Start");
    const first = t.state().naming;
    expect(first?.error).toContain("already");
    t.p.select("Research");
    await t.p.newFile();
    // The same field, which takes the focus again.
    expect(t.state().naming).toEqual({ ...first, asked: 2 });
    // Its folder closes, and the field with it.
    t.p.toggle("Research");
    expect(t.state().naming).not.toBeNull();
    t.p.toggle("Publications");
    expect(t.state().naming).toBeNull();
    await t.p.newFile();
    expect(t.state().naming?.place.folder).toBe("Research");
  });

  it("says so if there is no place for it", async () => {
    const t = setup();
    t.projects.set("/Bare", { root: "/Bare", name: "Bare", readable: true, items: [], problems: [] });
    await t.p.open("/Bare");
    await t.p.newFile();
    expect(t.state().naming).toBeNull();
    expect(t.state().message).toContain("no manuscript");
  });

  it("is an untitled text without a project", async () => {
    const t = setup();
    await t.p.newFile();
    expect(t.state().naming).toBeNull();
    expect(t.row()).toBe("[Untitled]");
  });
});
