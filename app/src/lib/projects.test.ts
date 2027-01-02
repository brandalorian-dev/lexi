import { bondOf } from "./details";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { LinkTarget } from "./details";
import { AUTOSAVE_IDLE_MS, FileError, type Question } from "./files";
import { FakeDisk, FakeView } from "./files.fakes";
import { filesIn, findItem, isIn, parentOf, type Done, type ProjectData, type ProjectItem } from "./project";
import { folder, NO_STYLE, sampleItems, text } from "./project.fakes";
import { KEEP_AFTER_MS, NEW_FOR_MS, NO_PROJECTS, Projects, type ProjectBackend, type ProjectsState } from "./projects";
import type { EntryAction, EntryChange, LinkedEntry, NameAnswer, NameQuestion } from "./renaming";
import type { StoredSession } from "./session";
import { NO_TABS, Tabs, type TabsState } from "./tabs";

/** Projects in memory, with real tabs. */
function setup() {
  const disk = new FakeDisk();
  const projects = new Map<string, ProjectData>();
  const sessions = new Map<string, StoredSession>();
  const opened: string[] = [];
  const watched: Array<string | null> = [];
  const released: string[] = [];
  const add = (root: string, items: ProjectItem[] = sampleItems()): void => {
    projects.set(root, { root, name: root.slice(1), readable: true, compendium: "Compendium", moments: [], style: NO_STYLE, items, problems: [] });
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
  const did = (moved: Done["moved"], failed: Done["failed"] = null): Done => ({ moved, failed, unordered: [], untitled: [], unrecorded: false, unlinked: [], unrenamed: [], moments: null, momentsIn: null, links: [], work: null, written: [], stayed: [], undo: null });
  const put = (root: string, place: string, item: ProjectItem): void => {
    const into = (of: readonly ProjectItem[]): ProjectItem[] =>
      of.map((i) => ({ ...i, items: i.path === place ? [...i.items, item] : into(i.items) }));
    projects.set(root, { ...get(root), items: into(get(root).items) });
  };
  /** Moves an item, or takes it away, in the tree and on the disk. */
  const move = (root: string, from: string, to: string, name?: string): string => {
    const item = findItem(get(root).items, from);
    if (!item) throw new FileError("missing", "missing");
    const at = (path: string): string => to + path.slice(from.length);
    const moved = (i: ProjectItem): ProjectItem => ({ ...i, path: at(i.path), items: i.items.map(moved) });
    const result = { ...moved(item), name: name ?? item.name };
    const same = to !== "" && parentOf(from) === parentOf(to);
    const without = (of: readonly ProjectItem[]): ProjectItem[] =>
      of.flatMap((i) => (i.path === from ? (same ? [result] : []) : [{ ...i, items: without(i.items) }]));
    projects.set(root, { ...get(root), items: without(get(root).items) });
    if (to !== "" && !same) put(root, parentOf(to), result);
    for (const [path, content] of [...disk.files]) {
      const place = path.slice(root.length + 1);
      if (!path.startsWith(`${root}/`) || !isIn(place, from)) continue;
      disk.files.delete(path);
      if (to !== "") disk.files.set(`${root}/${at(place)}`, content);
    }
    return to;
  };
  /** What open documents name, each time that links caught up. */
  const caughtUp: string[][] = [];
  /** The files whose links could not follow after a crash. */
  const unlinked: string[] = [];
  /** Where the items of the last operation were. */
  let lastMoved: string[] = [];
  /** The entries that something links to, and what was changed of them. */
  const entries = new Map<string, LinkedEntry>();
  const changedEntries: Array<[EntryAction, readonly EntryChange[]]> = [];
  const namesAsked: NameQuestion[] = [];
  const namesAnswers: Array<Partial<NameAnswer> | null> = [];
  /** What undoing another name for a moment says. */
  let lastMoment: Partial<Pick<Done, "moments" | "momentsIn">> = {};
  /** The item that an operation on several fails at. */
  const fail: { at: string | null; kind: string } = { at: null, kind: "other" };
  const each = async (paths: readonly string[], one: (path: string) => string): Promise<Done> => {
    const moved: Array<[string, string]> = [];
    lastMoved = [...paths];
    for (const path of paths) {
      if (path === fail.at) return did(moved, { path, error: { kind: fail.kind, message: "it is in use" } });
      moved.push([path, one(path)]);
    }
    return did(moved);
  };
  /** Runs an operation that can be undone, by putting everything back. */
  const undoable = async (root: string, run: () => Promise<Done>): Promise<Done> => {
    const before = { project: get(root), files: new Map(disk.files) };
    return { ...(await run()), undo: before };
  };
  const backend: ProjectBackend = {
    async open(root) {
      const project = get(root);
      opened.unshift(...(opened.includes(root) ? [] : [root]));
      return { project, session: JSON.parse(JSON.stringify(sessions.get(root) ?? null)), unlinked };
    },
    release: async (root) => void released.push(root),
    read: async (root) => get(root),
    watch: async (root) => void watched.push(root),
    async create(parent, name, manuscript) {
      if (projects.has(`${parent}${name}`)) throw new FileError("exists", "exists");
      add(`${parent}${name}`, sampleItems());
      return { root: `${parent}${name}`, first: manuscript === null ? null : "Publications/One/Start.md" };
    },
    async createFile(root, { folder: place }, name) {
      const path = `${place}/${name}.md`;
      if (disk.files.has(`${root}/${path}`)) throw new FileError("exists", "exists");
      disk.files.set(`${root}/${path}`, "");
      put(root, place, text(path));
      return did([["", path]]);
    },
    async createFolder(root, { folder: place }, name) {
      put(root, place, folder(`${place}/${name}`));
      return did([["", `${place}/${name}`]]);
    },
    async rename(root, path, name) {
      const before = { project: get(root), files: new Map(disk.files) };
      lastMoved = [path];
      const item = findItem(get(root).items, path);
      const to = `${parentOf(path)}/${name.replace("?", "")}${item?.kind === "text" ? ".md" : ""}`;
      if (to !== path && findItem(get(root).items, to)) throw new FileError("exists", "exists");
      move(root, path, to, name);
      // A name that cannot be on disk goes into the file.
      const file = `${root}/${to}`;
      if (name.includes("?")) disk.files.set(file, `# ${name}\n${disk.files.get(file)}`);
      return { ...did([[path, to]]), undo: before };
    },
    move: (root, paths, { folder, place }) =>
      undoable(root, async () => {
        const done = await each(paths, (path) => move(root, path, `${folder}/${path.split("/").pop()}`));
        if (place === null) return done;
        const now = done.moved.map(([, to]) => to);
        const order = (of: readonly ProjectItem[]): ProjectItem[] => {
          const rest = of.filter((i) => !now.includes(i.path));
          const at = place === "first" ? 0 : rest.findIndex((i) => i.path === place.after) + 1;
          return [...rest.slice(0, at), ...now.map((n) => of.find((i) => i.path === n)!), ...rest.slice(at)];
        };
        const into = (of: readonly ProjectItem[]): ProjectItem[] =>
          of.map((i) => ({ ...i, items: i.path === folder ? order(i.items) : into(i.items) }));
        projects.set(root, { ...get(root), items: into(get(root).items) });
        return done;
      }),
    sort: (root, place) =>
      undoable(root, async () => {
        const into = (of: readonly ProjectItem[]): ProjectItem[] =>
          of.map((i) => ({
            ...i,
            items: i.path === place ? [...i.items].sort((a, b) => a.name.localeCompare(b.name)) : into(i.items),
          }));
        projects.set(root, { ...get(root), items: into(get(root).items) });
        return did([]);
      }),
    async setStyle(root, changes) {
      if (changes.size === "bad") throw new FileError("other", "Lexi cannot use this value");
      const old = get(root).style;
      const settings = Object.fromEntries(Object.entries({ ...old.settings, ...changes }).filter(([, value]) => value !== null));
      const style = { ...old, settings };
      projects.set(root, { ...get(root), style });
      return style;
    },
    async undo(root, undo) {
      const before = undo as { project: ProjectData; files: Map<string, string> };
      // All or nothing.
      if (fail.at !== null) return did([], { path: fail.at, error: { kind: fail.kind, message: "it is in use" } });
      projects.set(root, before.project);
      const back = state.last?.paths.map((now, i) => [now, lastMoved[i] ?? now] as const) ?? [];
      disk.files = new Map(before.files);
      const moment = lastMoment;
      lastMoment = {};
      return moment.moments ? { ...did((moment.momentsIn ?? []).map((p) => [p, p])), ...moment } : did(back);
    },
    archive: (root, paths) =>
      undoable(root, () => each(paths, (path) => move(root, path, `Archive/${path.split("/").pop()}`))),
    restore: (root, paths) =>
      each(paths, (path) => move(root, path, path.replace("Archive", "Publications/One"))),
    async catchUp(root, names) {
      caughtUp.push([...names]);
      for (const [path, content] of disk.files) {
        if (path.startsWith(`${root}/`)) disk.files.set(path, content.replaceAll("[[Old name]]", "[[New]]"));
      }
      return { ...did([]), links: [["Old name", "New"]] };
    },
    async lookUp(root, _path, targets) {
      const named = (target: string): string | undefined =>
        filesIn(get(root).items).find((path) => path.endsWith(`/${target}.md`));
      const leads = targets.map((target): LinkTarget => {
        const path = named(target);
        return path === undefined ? { leads: "nowhere" } : { leads: "to", file: { path, name: target, group: "other", entry: null } };
      });
      return { name: "", isText: true, form: null, compendium: "Compendium", targets: leads, from: [], relationships: [] };
    },
    findEntries: async () => [],
    findFiles: async () => [],
    whereLinksLead: async (root, targets) => (await backend.lookUp(root, "", targets))?.targets.slice() ?? null,
    lookAtLink: async () => null,
    readCards: async () => [],
    readKeywords: async () => null,
    lookAtMentions: async () => null,
    linkTargetFor: async (root, path) => (disk.files.has(`${root}/${path}`) ? path.replace(/^.*\/|\.md$/g, "") : null),
    addRelationship: async (_root, name) => {
      if (name === "friend of") throw new FileError("exists", "exists");
    },
    addNameKind: async (_root, _path, { name }) => {
      if (name === "nickname") throw new FileError("exists", "exists");
    },
    lookAtCompendiumName: async (_root, name) => ({ possible: name !== "", links: 2 }),
    renameCompendium: (root, name) =>
      undoable(root, async () => {
        const { compendium } = get(root);
        if (name === "Research") throw new FileError("exists", "exists");
        if (name === "a/b") throw new FileError("badName", "bad");
        lastMoved = [compendium];
        move(root, compendium, name);
        projects.set(root, { ...get(root), compendium: name });
        return did([[compendium, name]]);
      }),
    changeLinks: (root, path, to) =>
      undoable(root, async () => {
        lastMoved = [path];
        const text = disk.files.get(`${root}/${path}`);
        if (text === undefined) throw new FileError("missing", "it is gone");
        disk.files.set(`${root}/${path}`, text.replaceAll(`[[${to.replace(/^.*\/|\.md$/g, "")}]]`, ""));
        return did([[path, path]]);
      }),
    lookAtMoments: async () => [],
    changeMoments: (root, change) =>
      undoable(root, async () => {
        const { moments } = get(root);
        if ("add" in change) {
          if (moments.includes(change.add)) throw new FileError("exists", "exists");
          projects.set(root, { ...get(root), moments: [...moments, change.add] });
          return did([]);
        }
        if ("move" in change || ("remove" in change && change.remove[1] === null)) throw new FileError("inUse", "in use");
        const [from, to = ""] = "rename" in change ? change.rename : [change.remove[0], change.remove[1] ?? ""];
        const isMerged = moments.includes(to);
        const list = moments.flatMap((m) => (m !== from ? [m] : isMerged ? [] : [to]));
        projects.set(root, { ...get(root), moments: list });
        const has = [...disk.files].filter(([, content]) => content.includes(`@${from};`));
        for (const [path, content] of has) disk.files.set(path, content.replaceAll(`@${from};`, `@${to};`));
        lastMoved = has.map(([path]) => path.slice(root.length + 1));
        lastMoment = { moments: [to, from], momentsIn: isMerged ? lastMoved : null };
        return { ...did(lastMoved.map((path) => [path, path])), moments: [from, to] };
      }),
    setMoment: (root, path, moment) =>
      undoable(root, async () => {
        const file = `${root}/${path}`;
        const content = disk.files.get(file);
        if (content !== undefined) disk.files.set(file, `${content}@${moment};`);
        return did(content === undefined ? [] : [[path, path]]);
      }),
    changeAbout: (root, path, change) =>
      undoable(root, async () => {
        const file = `${root}/${path}`;
        const content = disk.files.get(file);
        const summary = "summary" in change ? change.summary : "";
        if (content !== undefined) {
          disk.files.set(file, `${content}~${summary}~`);
          return did([[path, path]]);
        }
        const into = (of: readonly ProjectItem[]): ProjectItem[] =>
          of.map((i) => (i.path === path ? { ...i, summary } : { ...i, items: into(i.items) }));
        projects.set(root, { ...get(root), items: into(get(root).items) });
        return did([]);
      }),
    lookAtEntry: async (_root, path) => entries.get(path) ?? null,
    lookAtMembers: async () => [...entries.values()],
    lookAtLinksInto: async (_root, paths) => {
      const [into] = [...entries].filter(([path]) => paths.some((p) => isIn(path, p))).map(([, entry]) => entry.into);
      return into ?? { words: [], relationships: 0, assignments: 0, files: 0 };
    },
    countMentions: async (_root, names) => names.length,
    changeEntries: (root, action, changes) =>
      undoable(root, async () => {
        changedEntries.push([action, changes]);
        const headers = changes.map((c) => c.path);
        const work = { links: [], within: [], back: false, headers };
        if (action === "stay") {
          lastMoved = headers;
          return { ...did([]), work };
        }
        if ("rename" in action) {
          const [path, name] = action.rename;
          return { ...(await backend.rename(root, path, name, [])), work };
        }
        const isDeleted = "delete" in action;
        const paths = isDeleted ? action.delete : action.archive;
        return { ...(await each(paths, (path) => move(root, path, isDeleted ? "" : `Archive/${path.split("/").pop()}`))), work };
      }),
    remove: (root, paths) => each(paths, (path) => move(root, path, "")),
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
    [{ show: () => {} }, { show: () => {} }],
    () => new FakeView(),
    disk,
    async () => answers.shift() as never,
    (s) => {
      tabsState = s;
      p.tabsChanged(s);
    },
  );
  const asked: Question[] = [];
  const p: Projects = new Projects(
    tabs,
    backend,
    async (question) => {
      asked.push(question);
      return (answers.shift() ?? null) as never;
    },
    (s) => (state = s),
    async (question) => {
      namesAsked.push(question);
      const given = namesAnswers.shift();
      return given ? { choice: "correct", lines: question.lines, until: null, without: new Set(), ...given } : null;
    },
  );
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
  const view = (): FakeView => (tabs as unknown as { active: { document: FakeView } }).active.document;
  const selected = (): string[] => [...state.selection.items];
  return { p, tabs, disk, projects, sessions, answers, asked, caughtUp, unlinked, fail, backend, entries, changedEntries, namesAsked, namesAnswers, move, put, watched, released, item, row, view, selected, state: () => state };
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

const START = "Publications/One/Start.md";
const END = "Publications/One/End.md";

describe("links in the header of another file", () => {
  it("go on disk if it is not open, which can be undone", async () => {
    const t = setup();
    t.disk.files.set(`/Saga/${END}`, "[[Start]] [[In]]");
    await t.p.open("/Saga");
    t.disk.files.set(`/Saga/${END}`, "[[Start]] [[In]]");
    await t.p.changeLinks(END, START, bondOf(null), { into: null });
    expect(t.disk.files.get(`/Saga/${END}`)).toBe(" [[In]]");
    expect(t.state().last?.text).toBe("Removed the link to Start from End?");
    await t.p.undo();
    expect(t.disk.files.get(`/Saga/${END}`)).toBe("[[Start]] [[In]]");
    expect(t.state()).toMatchObject({ last: null, message: null });
  });

  it("go through the document if it is open", async () => {
    const t = setup();
    await t.p.open("/Saga");
    t.disk.files.set(`/Saga/${END}`, "[[In]] [[Start]] [[Start]]");
    await t.tabs.openNamed(`/Saga/${END}`);
    const end = t.view();
    await t.tabs.openNamed(`/Saga/${START}`);
    await t.p.changeLinks(END, START, bondOf("near"), { into: null });
    expect(end.text).toBe("[[In]] [[Start]] [[Start]]");
    await t.p.changeLinks(END, START, bondOf(null), { into: null });
    expect(end.text).toBe("[[In]]  ");
    expect(t.state().last).toBeNull();
    // At once, so that the other file no longer shows it.
    await vi.advanceTimersByTimeAsync(0);
    expect(t.disk.files.get(`/Saga/${END}`)).toBe("[[In]]  ");
  });

  it("are found by what they say, also if the text changes meanwhile", async () => {
    const t = setup();
    await t.p.open("/Saga");
    t.disk.files.set(`/Saga/${END}`, "[[Old]] [[Start]] [[In]]");
    await t.tabs.openNamed(`/Saga/${END}`);
    const end = t.view();
    const { lookUp } = t.backend;
    t.backend.lookUp = async (...args) => {
      const found = await lookUp(...args);
      end.changeLinks(["Old"], bondOf(null), { into: null });
      return found;
    };
    await t.p.changeLinks(END, START, bondOf(null), { into: null });
    expect(end.text).toBe("  [[In]]");
  });

  it("wait for each other", async () => {
    const t = setup();
    t.disk.files.set(`/Saga/${END}`, "[[Start]] [[In]]");
    await t.p.open("/Saga");
    t.disk.files.set(`/Saga/${END}`, "[[Start]] [[In]]");
    const asked: unknown[] = [];
    const { changeLinks } = t.backend;
    t.backend.changeLinks = (...args) => {
      asked.push(args.at(-1));
      return changeLinks(...args);
    };
    const changes = [{ note: "a" }, { note: "b" }, { into: null }];
    await Promise.all(changes.map((change) => t.p.changeLinks(END, START, bondOf("near"), change)));
    expect(asked).toEqual(changes);
    // Not in another project than the one they were made in.
    let change: Promise<void> | undefined;
    const { closeAll } = t.tabs;
    t.tabs.closeAll = (before) => {
      change = t.p.changeLinks(END, START, bondOf(null), { into: null });
      return closeAll.call(t.tabs, before);
    };
    await t.p.close();
    expect(change).toBeDefined();
    await change;
    expect(asked.length).toBe(3);
  });

  it("say so if there is nothing to change", async () => {
    const t = setup();
    await t.p.open("/Saga");
    await t.tabs.openNamed(`/Saga/${END}`);
    await t.p.changeLinks(END, START, bondOf("near"), { note: "a" });
    expect(t.state().message).toBe("The link in End? could not be changed: it is no longer there.");
  });

  it("say why the moments cannot be changed", async () => {
    const t = setup();
    await t.p.open("/Saga");
    expect(await t.p.changeMoments({ add: "Book 1" })).toBeNull();
    expect(t.state().project?.moments).toEqual(["Book 1"]);
    expect(t.state().last?.text).toBe("Added the moment Book 1");
    expect(await t.p.changeMoments({ add: "Book 1" })).toBe("There is a moment with this name already.");
    expect(await t.p.changeMoments({ remove: ["Book 1", null] })).toBe("It is in use since. Choose what takes its place.");
  });

  it("set and follow a moment, in documents and on disk", async () => {
    const t = setup();
    await t.p.open("/Saga");
    await t.p.changeMoments({ add: "Book 1" });
    await t.tabs.openNamed(`/Saga/${END}`);
    const end = t.view();
    expect(await t.p.setMoment(END, "Book 1")).toBeNull();
    expect(end.text).toContain("@Book 1;");
    await t.tabs.openNamed(`/Saga/${START}`);
    const { reloads } = end;
    expect(await t.p.changeMoments({ rename: ["Book 1", "Part 1"] })).toBeNull();
    expect(t.state().project?.moments).toEqual(["Part 1"]);
    expect(end.text).toContain("@Part 1;");
    expect(end.reloads).toBe(reloads);
    expect(t.disk.files.get(`/Saga/${END}`)).toContain("@Part 1;");
  });

  it("change a file in no tab on disk", async () => {
    const t = setup();
    await t.p.open("/Saga");
    await t.p.changeMoments({ add: "Book 1" });
    await t.tabs.openNamed(`/Saga/${START}`);
    expect(await t.p.setMoment(END, "Book 1")).toBeNull();
    expect(t.disk.files.get(`/Saga/${END}`)).toContain("@Book 1;");
  });

  it("make a file for a link without opening it, and show one next to the text", async () => {
    const t = setup();
    await t.p.open("/Saga");
    await t.tabs.openNamed(`/Saga/${START}`);
    const folder = parentOf(START);
    expect(await t.p.makeFile(folder, "Ada")).toEqual({ path: `${folder}/Ada.md`, target: "Ada" });
    expect(t.row()).toBe("[Start.md]");
    expect(await t.p.makeFile(folder, "Ada")).toBe("There is something with this name in that folder already.");
    await t.p.openBeside(`${folder}/Ada.md`);
    // The user stays in the text, and the tree shows that.
    expect(t.row()).toBe("[Start.md] ~Ada.md");
    expect(t.selected()).toEqual([START]);
    await t.p.openBeside("Publications/One/Gone.md");
    expect(t.row()).toBe("[Start.md] ~Ada.md");
  });

  it("leave a document alone that had the other moment, when one that took a place is undone", async () => {
    const t = setup();
    t.disk.files.set(`/Saga/${START}`, "@Book 1;");
    t.disk.files.set(`/Saga/${END}`, "@Book 2;");
    await t.p.open("/Saga");
    t.disk.files.set(`/Saga/${START}`, "@Book 1;");
    t.disk.files.set(`/Saga/${END}`, "@Book 2;");
    for (const add of ["Book 1", "Book 2"]) await t.p.changeMoments({ add });
    await t.tabs.openNamed(`/Saga/${END}`);
    const end = t.view();
    await t.tabs.openNamed(`/Saga/${START}`);
    const start = t.view();
    expect(await t.p.changeMoments({ remove: ["Book 1", "Book 2"] })).toBeNull();
    expect([start.text, end.text]).toEqual(["@Book 2;", "@Book 2;"]);
    await t.p.undo();
    expect([start.text, end.text]).toEqual(["@Book 1;", "@Book 2;"]);
    expect(t.state().project?.moments).toEqual(["Book 1", "Book 2"]);
  });

  it("leave a document alone whose file could not be changed", async () => {
    const t = setup();
    await t.p.open("/Saga");
    await t.p.changeMoments({ add: "Book 1" });
    t.disk.files.set(`/Saga/${END}`, "@Book 1;");
    await t.tabs.openNamed(`/Saga/${END}`);
    t.backend.changeMoments = async () => ({
      ...{ moved: [], failed: null, unordered: [], untitled: [], unrecorded: false, unlinked: [], links: [], work: null, written: [], stayed: [], undo: null },
      ...{ unrenamed: [END], moments: ["Book 1", "One"], momentsIn: null },
    });
    expect(await t.p.changeMoments({ rename: ["Book 1", "One"] })).toBeNull();
    expect(t.view().text).toBe("@Book 1;");
    expect(t.state().message).toContain("End?");
  });

  it("select nothing, and say if the user cancels", async () => {
    const t = setup();
    await t.p.open("/Saga");
    await t.p.changeMoments({ add: "Book 1" });
    expect(t.selected()).toEqual([]);
    await t.p.changeMoments({ rename: ["Book 1", "One"] });
    expect(t.selected()).toEqual([]);
    t.tabs.relocate = async () => false;
    expect(await t.p.changeMoments({ rename: ["One", "Two"] })).toBe(false);
    expect(await t.p.setMoment("Publications/One", "One")).toBe(false);
  });

  it("say why a kind of relationship cannot be added", async () => {
    const t = setup();
    await t.p.open("/Saga");
    expect(await t.p.addRelationship("guards", "guarded by")).toBeNull();
    expect(await t.p.addRelationship("friend of", null)).toBe("There is a relationship with this name already.");
  });

  it("say why a kind of name cannot be added", async () => {
    const t = setup();
    await t.p.open("/Saga");
    const kind = { name: "house name", usage: null, pattern: null };
    expect(await t.p.addNameKind(START, kind)).toBeNull();
    expect(await t.p.addNameKind(START, { ...kind, name: "nickname" })).toBe("There is a kind of name with this name already.");
  });

  it("stay if the file cannot be changed", async () => {
    const t = setup();
    await t.p.open("/Saga");
    t.disk.files.delete(`/Saga/${END}`);
    await t.p.changeLinks(END, START, bondOf(null), { into: null });
    expect(t.state().message).toBe("The link in End? could not be removed: it does not exist.");
    t.disk.files.set(`/Saga/${END}`, "locked [[Start]]");
    await t.tabs.openNamed(`/Saga/${END}`);
    await t.p.changeLinks(END, START, bondOf(null), { into: null });
    expect(t.state().message).toBe("The link in End? could not be removed: it is locked.");
  });

  it("opens a file from outside the tree in a tab that stays", async () => {
    const t = setup();
    await t.p.open("/Saga");
    await t.p.openAt(START);
    await t.p.openAt("Research/none.md");
    expect(t.row()).toBe("[Start.md]");
    expect(t.selected()).toEqual([START]);
  });
});

describe("an entry that something links to", () => {
  const MARA = "Compendium/Mara.md";
  const GUARD = "Compendium/Guard.md";
  const linked = (path: string, names: LinkedEntry["names"], words: LinkedEntry["into"]["words"]): LinkedEntry => ({
    path,
    name: path.replace(/^.*\/|\.md$/g, ""),
    entry: "character",
    names,
    nameKinds: [
      { name: "given name", heading: null, usage: "alone", patterns: [], found: true },
      { name: "formal rank", heading: null, usage: "inFront", patterns: [], found: true },
    ],
    readable: true,
    familyFirst: false,
    into: { words, relationships: 1, assignments: 0, files: 2 },
  });

  async function open() {
    const t = setup();
    const saga = t.projects.get("/Saga")!;
    t.projects.set("/Saga", { ...saga, items: [...saga.items, folder("Compendium", [text(MARA), text(GUARD)], true)] });
    t.disk.files.set(`/Saga/${MARA}`, "Mara");
    t.disk.files.set(`/Saga/${GUARD}`, "Guard");
    t.entries.set(MARA, linked(MARA, [{ name: null, kind: "given name" }], [["Mara", 4]]));
    await t.p.open("/Saga");
    const rename = async (name: string): Promise<void> => {
      t.p.toggle("Compendium");
      t.p.select(MARA);
      t.p.rename();
      await t.p.finishNaming(name);
    };
    return { ...t, rename };
  }

  it("asks when it is renamed, and corrects the words", async () => {
    const t = await open();
    t.namesAnswers.push({ choice: "correct" });
    await t.rename("Nora");
    const [asked] = t.namesAsked;
    expect(asked).toMatchObject({ title: "Rename Mara to Nora?", text: "4 places in the text and 1 relationship, in 2 files, lead to Mara." });
    expect(asked?.choices.map((c) => c.id)).toEqual(["correct", "keep", "remove", "new"]);
    expect(await asked?.mentions()).toBe(1);
    expect(t.changedEntries).toEqual([
      [{ rename: [MARA, "Nora"] }, [{ path: MARA, names: [{ from: 0, name: null, kind: "given name" }], links: { say: [["Mara", "Nora"]] } }]],
    ]);
    expect(t.state()).toMatchObject({ naming: null, last: { text: "Renamed Mara to Nora", paths: ["Compendium/Nora.md"] } });
    await t.p.undo();
    expect(t.disk.files.has(`/Saga/${MARA}`)).toBe(true);
  });

  it("gets its names corrected without a question if nothing links to it", async () => {
    const t = await open();
    const names = [{ name: null, kind: "full name" }, { name: "Mara", kind: "given name" }, { name: "Vos", kind: "family name" }];
    const alone = { words: [], relationships: 0, assignments: 0, files: 0 };
    t.entries.set(MARA, { ...linked(MARA, names, []), name: "Mara Vos", into: alone });
    await t.rename("Nora Voss");
    expect(t.namesAsked).toEqual([]);
    const now = [{ name: null, kind: "full name" }, { from: 1, name: "Nora", kind: "given name" }, { from: 2, name: "Voss", kind: "family name" }];
    expect(t.changedEntries).toMatchObject([[{ rename: [MARA, "Nora Voss"] }, [{ path: MARA, names: now, links: "keep" }]]]);
    expect(t.state()).toMatchObject({ naming: null, last: { text: "Renamed Mara to Nora Voss" } });
    // One whose names do not follow is only renamed.
    const u = await open();
    u.entries.set(MARA, { ...linked(MARA, [{ name: "Red", kind: "nickname" }], []), into: alone });
    await u.rename("Nora");
    expect([u.changedEntries, u.disk.files.has("/Saga/Compendium/Nora.md")]).toEqual([[], true]);
  });

  it("is renamed although its header cannot be read, which stays as it is", async () => {
    const t = await open();
    const damaged = { ...linked(MARA, [], []), readable: false };
    t.entries.set(MARA, { ...damaged, into: { words: [], relationships: 0, assignments: 0, files: 0 } });
    await t.rename("Mara Voss");
    expect([t.changedEntries, t.disk.files.has("/Saga/Compendium/Mara Voss.md")]).toEqual([[], true]);
    for (const choice of ["correct", "keep", "remove"] as const) {
      const u = await open();
      u.entries.set(MARA, damaged);
      u.namesAnswers.push({ choice, until: "Book 1" });
      await u.rename("Mara Voss");
      expect(u.changedEntries).toHaveLength(1);
      expect(u.changedEntries[0]?.[1][0]).not.toHaveProperty("names");
    }
  });

  it("stays as it was if the user cancels, with the name to go on with", async () => {
    const t = await open();
    await t.rename("Nora");
    expect(t.changedEntries).toEqual([]);
    expect(t.state().naming).not.toBeNull();
    expect(t.disk.files.has(`/Saga/${MARA}`)).toBe(true);
  });

  it("keeps the old name, loses its links, or stays beside a new one", async () => {
    const t = await open();
    t.namesAnswers.push({ choice: "keep", until: "Book 1" });
    await t.rename("Nora");
    expect(t.changedEntries[0]?.[1]).toMatchObject([
      { links: "keep", names: [{ name: null, after: "Book 1" }, { name: "Mara", kind: "given name", until: "Book 1" }] },
    ]);
    const u = await open();
    u.namesAnswers.push({ choice: "remove" });
    await u.rename("Nora");
    expect(u.changedEntries[0]?.[1]).toMatchObject([{ path: MARA, links: "remove" }]);
    const v = await open();
    v.namesAnswers.push({ choice: "new" });
    await v.rename("Nora");
    expect(v.changedEntries).toEqual([]);
    expect(v.disk.files.get(`/Saga/${MARA}`)).toBe("Mara");
    expect(v.disk.files.has("/Saga/Compendium/Nora.md")).toBe(true);
    expect(v.row()).toBe("[Nora.md]");
  });

  it("adds a moment while the question is open", async () => {
    const t = await open();
    const asked = t.rename("Nora");
    await vi.advanceTimersByTimeAsync(0);
    await asked;
    const [question] = t.namesAsked;
    expect(await question?.onmoment("Book 1")).toBeNull();
    expect(t.state().project?.moments).toEqual(["Book 1"]);
    expect(await question?.onmoment("Book 1")).toBe("There is a moment with this name already.");
  });

  it("asks when a name changes in its form", async () => {
    const t = await open();
    const before = [{ from: 0, name: null, kind: "given name" }];
    const next = [{ from: 0, name: null, kind: null }, { from: -1, name: "Nora", kind: "given name" }];
    expect(await t.p.changeNames(GUARD, before, next)).toBe("unasked");
    expect(await t.p.changeNames(MARA, before, next)).toBe("cancelled");
    t.namesAnswers.push({ choice: "keep", until: "Book 1" });
    expect(await t.p.changeNames(MARA, before, next)).toEqual({ until: "Book 1" });
    expect(t.changedEntries).toEqual([]);
    t.namesAnswers.push({ choice: "remove" });
    expect(await t.p.changeNames(MARA, before, next)).toBe("done");
    expect(t.changedEntries.at(-1)).toEqual(["stay", [{ path: MARA, names: next, links: "remove" }]]);
    expect(t.state().last?.paths).toEqual([MARA]);
    // The file is called by the name, so it takes part.
    t.namesAnswers.push({ choice: "correct" });
    expect(await t.p.changeNames(MARA, before, next)).toBe("done");
    expect(t.changedEntries.at(-1)?.[0]).toEqual({ rename: [MARA, "Nora"] });
    expect(t.disk.files.has("/Saga/Compendium/Nora.md")).toBe(true);
  });

  it("says why a name could not be changed", async () => {
    const t = await open();
    t.put("/Saga", "Compendium", text("Compendium/Nora.md"));
    const before = [{ from: 0, name: null, kind: "given name" }];
    const next = [{ from: -1, name: "Nora", kind: "given name" }];
    t.namesAnswers.push({ choice: "correct" });
    expect(await t.p.changeNames(MARA, before, next)).toEqual({ error: "There is a file with this name already." });
  });

  it("asks when a rank changes that characters have", async () => {
    const t = await open();
    t.entries.set(MARA, linked(MARA, [{ name: "Lieutenant", kind: "formal rank" }], [["Lieutenant Mara", 2]]));
    const change = { field: "Ranks and positions", at: 1, name: "Name", text: "Warden", rank: { Name: "Lieutenant" } };
    expect(await t.p.changeRank(GUARD, { ...change, rank: { Name: "Sergeant" } })).toBe("unasked");
    t.namesAnswers.push({ choice: "leave" }, { choice: "correct", without: new Set([MARA]) }, { choice: "correct" }, { choice: "keep", until: "Book 1" });
    expect(await t.p.changeRank(GUARD, change)).toBe("unasked");
    expect(await t.p.changeRank(GUARD, change)).toBe("unasked");
    expect(t.changedEntries).toEqual([]);
    expect(await t.p.changeRank(GUARD, change)).toBe("done");
    expect(t.namesAsked[0]?.holders).toEqual([{ path: MARA, name: "Mara", about: "2 places in the text", isPast: false }]);
    const [action, [own, mara]] = t.changedEntries[0]!;
    expect(action).toBe("stay");
    expect(own).toEqual({ path: GUARD, group: { field: "Ranks and positions", at: 1, name: "Name", text: "Warden" }, links: "keep" });
    expect(mara).toMatchObject({ path: MARA, names: [{ from: 0, name: "Warden" }] });
    expect((mara?.links as { say: unknown }).say).toContainEqual(["Lieutenant Mara", "Warden Mara"]);
    expect(t.state().last).toMatchObject({ text: "Changed the rank Lieutenant to Warden", paths: [GUARD, MARA] });
    expect(await t.p.changeRank(GUARD, change)).toBe("done");
    expect(t.changedEntries[1]?.[1][1]).toMatchObject({ links: "keep", names: [{ name: "Warden", after: "Book 1" }, { name: "Lieutenant", until: "Book 1" }] });
  });

  it("goes by what was just written in open files", async () => {
    const t = await open();
    const onDisk: Array<string | undefined> = [];
    const { lookAtEntry, lookAtMembers, lookAtLinksInto } = t.backend;
    const look = <A extends unknown[], R>(ask: (...args: A) => R) => (...args: A): R => {
      onDisk.push(t.disk.files.get(`/Saga/${START}`));
      return ask(...args);
    };
    Object.assign(t.backend, { lookAtEntry: look(lookAtEntry), lookAtMembers: look(lookAtMembers), lookAtLinksInto: look(lookAtLinksInto) });
    await t.p.openAt(START);
    t.view().type(" [[Mara]]");
    await t.rename("Nora");
    t.view().type("!");
    await t.p.changeRank(GUARD, { field: "Ranks and positions", at: 1, name: "Name", text: "Warden", rank: { Name: "Lieutenant" } });
    t.view().type("?");
    t.p.select(MARA);
    await t.p.archive();
    expect(onDisk).toEqual(["text of Start [[Mara]]", "text of Start [[Mara]]!", "text of Start [[Mara]]!?"]);
  });

  it("keeps the names that its open document has when a rank changes", async () => {
    const t = await open();
    const rank = { name: "Lieutenant", kind: "formal rank" };
    t.entries.set(MARA, linked(MARA, [rank], []));
    await t.p.openAt(MARA);
    t.view().names = [{ name: "Red", kind: "nickname" }, rank];
    t.namesAnswers.push({ choice: "correct" });
    await t.p.changeRank(GUARD, { field: "Ranks and positions", at: 1, name: "Name", text: "Warden", rank: { Name: "Lieutenant" } });
    expect(t.changedEntries[0]?.[1][1]?.names).toMatchObject([{ from: 0, name: "Red" }, { from: 1, name: "Warden" }]);
  });

  it("gives an open file back the links that were removed when that is undone", async () => {
    const t = await open();
    const start = `/Saga/${START}`;
    t.disk.files.set(start, "[[Mara]](Mara) ran");
    const { changeEntries, undo } = t.backend;
    const write = (now: string): Pick<Done, "written"> => {
      t.disk.files.set(start, now);
      return { written: [[START, now]] };
    };
    t.backend.changeEntries = async (...args) => {
      const done = await changeEntries(...args);
      return { ...done, work: { ...done.work!, links: [{ targets: ["Mara"], words: null }] }, ...write("Mara ran") };
    };
    t.backend.undo = async (...args) => {
      const text = t.disk.files.get(start);
      const done = await undo(...args);
      const work = { links: [{ targets: ["Mara"], words: [] }], within: [], back: true, headers: [] };
      return { ...done, work, ...write(`[[Mara]](Mara)${text?.slice(4)}`) };
    };
    await t.p.openAt(START);
    t.p.toggle("Compendium");
    t.p.select(MARA);
    t.answers.push("remove");
    await t.p.archive();
    expect(t.view().text).toBe("Mara ran");
    t.view().type(" off");
    await t.p.undo();
    expect(t.view().text).toBe("[[Mara]](Mara) ran off");
    expect(t.disk.files.get(start)).toBe("[[Mara]](Mara) ran off");
  });

  it("asks about the links when it is archived or deleted", async () => {
    const t = await open();
    t.p.toggle("Compendium");
    t.p.select(MARA);
    await t.p.archive();
    expect(t.asked.at(-1)).toMatchObject({ title: "Archive Mara?" });
    expect(t.disk.files.has(`/Saga/${MARA}`)).toBe(true);
    t.answers.push("remove");
    await t.p.archive();
    expect(t.changedEntries).toEqual([[{ archive: [MARA] }, []]]);
    expect(t.state().last?.text).toBe("Moved Mara to the Archive");
    await t.p.undo();
    t.p.select(MARA);
    t.answers.push("keep");
    await t.p.remove();
    expect(t.asked.at(-1)?.choices.map((c) => c.label)).toEqual(["Delete and Keep the Links", "Delete and Remove the Links"]);
    expect(t.changedEntries).toHaveLength(1);
    expect(t.disk.files.has(`/Saga/${MARA}`)).toBe(false);
    // Nothing leads there.
    const count = t.asked.length;
    t.p.select(GUARD);
    await t.p.archive();
    expect(t.asked).toHaveLength(count);
  });
});

describe("names from a form and the settings", () => {
  it("rename the file of an entry", async () => {
    const t = setup();
    await t.p.open("/Saga");
    expect(await t.p.renameEntry(START, "Start", [])).toBeNull();
    expect(await t.p.renameEntry(START, "End", [])).toBe("There is something with the name End already.");
    expect(await t.p.renameEntry(START, "First", [])).toBeNull();
    expect(t.state().last?.text).toBe("Renamed Start to First");
    expect(t.disk.files.has("/Saga/Publications/One/First.md")).toBe(true);
    expect(await t.p.renameEntry(START, "Again", [])).toBe(false);
  });

  it("rename the Compendium with its folder, for this project only", async () => {
    const t = setup();
    const entries = folder("Compendium", [text("Compendium/Mara.md")], true);
    const saga = t.projects.get("/Saga")!;
    t.projects.set("/Saga", { ...saga, items: [...saga.items, entries] });
    t.disk.files.set("/Saga/Compendium/Mara.md", "Mara");
    await t.p.open("/Saga");
    await t.tabs.openNamed("/Saga/Compendium/Mara.md");
    expect(await t.p.lookAtCompendiumName("Lore")).toEqual({ possible: true, links: 2 });
    expect(await t.p.renameCompendium("Research")).toBe("The project has something with the name Research already.");
    expect(await t.p.renameCompendium("a/b")).toBe("A folder cannot have this name.");
    expect(await t.p.renameCompendium("Lore")).toBeNull();
    expect(t.state().project?.compendium).toBe("Lore");
    expect(t.state().last?.text).toBe("Renamed Compendium to Lore");
    expect(t.disk.files.get("/Saga/Lore/Mara.md")).toBe("Mara");
    await t.p.undo();
    expect(t.state().project?.compendium).toBe("Compendium");
    expect(t.projects.get("/Other")?.compendium).toBe("Compendium");
  });
});

describe("the style of a project", () => {
  it("changes one setting after the other", async () => {
    const t = setup();
    await t.p.open("/Saga");
    const all = [t.p.setStyle({ size: "14pt" }), t.p.setStyle({ font: "Arial" }), t.p.setStyle({ size: null })];
    expect(await Promise.all(all)).toEqual([null, null, null]);
    expect(t.state().project?.style.settings).toEqual({ font: "Arial" });
  });

  it("says why it could not be changed", async () => {
    const t = setup();
    await t.p.open("/Saga");
    expect(await t.p.setStyle({ size: "bad" })).toBe(
      "The style of the project could not be changed: Lexi cannot use this value.",
    );
    expect(t.state()).toMatchObject({ message: null, project: { style: NO_STYLE } });
    // The next one is not held up.
    expect(await t.p.setStyle({ size: "14pt" })).toBeNull();
  });

  it("is written before the project is left, and does not come into the next one", async () => {
    const t = setup();
    await t.p.open("/Saga");
    const change = t.p.setStyle({ size: "14pt" });
    await t.p.open("/Other");
    await change;
    expect(t.state().project).toMatchObject({ root: "/Other", style: NO_STYLE });
    expect(t.projects.get("/Saga")?.style.settings).toEqual({ size: "14pt" });
  });

  it("follows what another program writes", async () => {
    const t = setup();
    await t.p.open("/Saga");
    t.projects.set("/Saga", { ...t.projects.get("/Saga")!, style: { ...NO_STYLE, settings: { indent: "1cm" } } });
    await t.p.diskChanged();
    expect(t.state().project?.style.settings).toEqual({ indent: "1cm" });
  });
});

describe("opening a project", () => {
  it("shows its tree and brings back its tabs", async () => {
    const t = setup();
    await t.p.open("/Saga");
    expect(t.state()).toMatchObject({ project: { name: "Saga" }, selection: { current: null }, message: null });
    expect([...t.state().open]).toEqual(["Publications", "Publications/One"]);
    await t.p.openItem(t.item(START), true);
    await t.p.openItem(t.item(END), false);
    t.p.toggle("Research");
    await t.p.open("/Other");
    expect(t.state().project?.name).toBe("Other");
    expect(t.row()).toBe("");
    await t.p.open("/Saga");
    expect(t.row()).toBe("Start.md [~End.md]");
    expect(t.state().selection.current).toBe(END);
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
    expect(t.state().selection.current).toBe(START);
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
    expect(t.state().selection.current).toBe(START);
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
    expect(t.state().selection.current).toBe("Research/Notes.md");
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
    t.projects.set("/Bare", { root: "/Bare", name: "Bare", readable: true, compendium: "Compendium", moments: [], style: NO_STYLE, items: [], problems: [] });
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

describe("work in the Explorer", () => {
  const PART = "Publications/One/Part";
  const setupOpen = async (...files: string[]) => {
    const t = setup();
    await t.p.open("/Saga");
    for (const file of files) await t.p.openItem(t.item(file), true);
    return t;
  };

  it("makes a folder and goes to it", async () => {
    const t = await setupOpen();
    t.p.select(START);
    t.p.newFolder();
    expect(t.state().naming).toMatchObject({ what: "folder", place: { folder: "Publications/One", after: START } });
    await t.p.finishNaming("New");
    expect(t.state().naming).toBeNull();
    expect(t.selected()).toEqual(["Publications/One/New"]);
    expect(t.state().focus).toBe(1);
    expect(t.row()).toBe("");
  });

  it("changes from a new folder to a new file", async () => {
    const t = await setupOpen();
    t.p.newFolder();
    await t.p.newFile();
    expect(t.state().naming).toMatchObject({ what: "file", asked: 2 });
  });

  it("renames an open file, with what is not saved yet and its undo history", async () => {
    const t = await setupOpen(START);
    const view = t.view();
    view.type(", more");
    t.p.rename();
    expect(t.state().naming).toMatchObject({ what: { path: START }, error: null });
    await t.p.finishNaming("End");
    expect(t.state().naming?.error).toContain("already");
    await t.p.finishNaming("Who?");
    expect(t.state()).toMatchObject({ naming: null, message: null, focus: 1 });
    const now = "Publications/One/Who.md";
    expect(t.selected()).toEqual([now]);
    expect(t.row()).toBe("[Who.md]");
    expect(t.view()).toBe(view);
    expect(t.disk.files.has(`/Saga/${START}`)).toBe(false);
    // The document has the new title, and goes on saving without a question.
    expect(view.text).toBe("# Who?\ntext of Start, more");
    view.type("!");
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS);
    expect(t.disk.files.get(`/Saga/${now}`)).toBe("# Who?\ntext of Start, more!");
    expect(t.asked).toEqual([]);
  });

  it("does nothing for the same name or none, and when the user gives it up", async () => {
    const t = await setupOpen();
    t.p.select(START);
    const { items } = t.state().project ?? {};
    for (const name of ["", " Start "]) {
      t.p.rename();
      await t.p.finishNaming(name);
      expect(t.state().naming).toBeNull();
    }
    t.p.rename();
    t.p.cancelNaming();
    expect(t.state().project?.items).toBe(items);
    expect(t.state().focus).toBe(3);
    // A click elsewhere keeps the focus there.
    t.p.rename();
    t.p.cancelNaming(true);
    expect(t.state().focus).toBe(3);
  });

  it("renames a folder with open files and folders in it", async () => {
    const t = await setupOpen(`${PART}/In.md`, START);
    t.p.select("Publications/One");
    t.p.rename();
    await t.p.finishNaming("Two");
    expect(t.row()).toBe("In.md [Start.md]");
    expect(t.state().open).toEqual(new Set(["Publications", "Publications/Two", "Publications/Two/Part"]));
    // The tab that shows does not take the selection.
    expect(t.selected()).toEqual(["Publications/Two"]);
    t.view().type("!");
    await t.tabs.save();
    expect(t.disk.files.get("/Saga/Publications/Two/Start.md")).toBe("text of Start!");
    await vi.advanceTimersByTimeAsync(KEEP_AFTER_MS);
    expect(t.sessions.get("/Saga")?.tabs).toMatchObject([
      { place: "Publications/Two/Part/In.md" },
      { place: "Publications/Two/Start.md" },
    ]);
  });

  it("archives several items and restores them", async () => {
    const t = await setupOpen(START);
    t.p.select(START);
    t.p.select(PART, "range");
    expect(t.p.possible).toMatchObject({ rename: false, archive: true, restore: false, remove: true });
    await t.p.archive();
    // It goes on with what was next to them.
    expect(t.selected()).toEqual([END]);
    expect(t.row()).toBe("[Start.md]");
    expect(t.disk.files.has("/Saga/Archive/Part/In.md")).toBe(true);
    t.p.toggle("Archive");
    t.p.select("Archive/Start.md");
    expect(t.p.possible).toMatchObject({ archive: false, restore: true });
    await t.p.restore();
    expect(t.selected()).toEqual([START]);
    expect(t.disk.files.get(`/Saga/${START}`)).toBe("text of Start");
    expect(t.state().message).toBeNull();
  });

  it("deletes after a question, and closes the tabs of what is gone", async () => {
    const t = await setupOpen(`${PART}/In.md`, START, END);
    const { selection } = t.state();
    t.p.select("Publications/One/Part");
    t.p.select(END, "toggle");
    t.answers.push(null);
    await t.p.remove();
    expect(t.asked[0]).toMatchObject({ title: "Delete 2 items?" });
    expect(t.row()).toBe("In.md Start.md [End.md]");
    t.view().type("!");
    t.answers.push("delete");
    await t.p.remove();
    expect(t.row()).toBe("[Start.md]");
    expect(t.selected()).toEqual([START]);
    expect(selection).not.toBe(t.state().selection);
    // Nothing is written again.
    await vi.advanceTimersByTimeAsync(AUTOSAVE_IDLE_MS * 20);
    expect([...t.disk.files.keys()].filter((f) => f.startsWith("/Saga"))).toEqual([
      `/Saga/${START}`,
      "/Saga/Archive/Old.md",
    ]);
  });

  it("says which item failed, and keeps the rest selected", async () => {
    const t = await setupOpen();
    t.p.select(START);
    t.p.select(END, "range");
    t.fail.at = PART;
    await t.p.archive();
    expect(t.state().message).toBe("Part could not be archived: it is in use. 1 of 3 items were archived.");
    expect(t.selected()).toEqual([PART, END]);
  });

  it("offers the Archive where there is no recycle bin", async () => {
    const t = await setupOpen();
    t.p.select(START);
    t.fail.at = START;
    t.fail.kind = "noRecycleBin";
    t.answers.push("delete", null);
    await t.p.remove();
    expect(t.asked.at(-1)?.title).toBe("Archive Start instead?");
    expect(t.state().message).toContain("could not be deleted");
    expect(t.disk.files.has(`/Saga/${START}`)).toBe(true);
    t.answers.push("delete", "archive");
    const { archive } = t.backend;
    t.backend.archive = (root, paths) => {
      t.fail.at = null;
      return archive(root, paths, []);
    };
    await t.p.remove();
    expect(t.state().message).toBeNull();
    expect(t.disk.files.has("/Saga/Archive/Start.md")).toBe(true);
  });

  it("stops if the user does not want to lose what cannot be saved", async () => {
    const t = await setupOpen(START);
    t.view().type("!");
    t.disk.files.set(`/Saga/${START}`, "by another program");
    t.p.rename();
    t.answers.push(null);
    await t.p.finishNaming("New");
    expect(t.row()).toBe("[Start.md]");
    expect(t.state().naming).toMatchObject({ asked: 2 });
    // It stays a conflict under the new name if the user goes on without saving.
    t.answers.push("discard");
    await t.p.finishNaming("New");
    expect(t.row()).toBe("[New.md]");
    expect(t.disk.files.get("/Saga/Publications/One/New.md")).toBe("by another program");
    expect(t.view().text).toBe("text of Start!");
  });

  it("opens what is clicked meanwhile once the operation is done", async () => {
    const t = await setupOpen(START);
    t.p.rename();
    const named = t.p.finishNaming("New", true);
    await Promise.all([named, t.p.openItem(t.item(END), true)]);
    expect(t.row()).toBe("New.md [End.md]");
    expect(t.selected()).toEqual([END]);
    expect(t.state().focus).toBe(0);
  });

  it("opens a file that is clicked in a folder while that gets another name", async () => {
    const t = await setupOpen();
    t.p.select(PART);
    t.p.rename();
    const named = t.p.finishNaming("Piece", true);
    await Promise.all([named, t.p.openItem(t.item(`${PART}/In.md`), true)]);
    expect(t.row()).toBe("[In.md]");
    expect(t.selected()).toEqual(["Publications/One/Piece/In.md"]);
    // Nor does it try to open what is deleted meanwhile.
    t.p.select(START);
    t.answers.push("delete");
    const removed = t.p.remove();
    await Promise.resolve();
    await Promise.all([removed, t.p.openItem(t.item(START), true)]);
    expect(t.row()).toBe("[In.md]");
  });

  it("leaves the selection alone if the user selects something else meanwhile", async () => {
    const t = await setupOpen();
    t.p.newFolder();
    let named = t.p.finishNaming("New", true);
    t.p.select(END);
    await named;
    expect(t.selected()).toEqual([END]);
    await t.p.newFile();
    named = t.p.finishNaming("Fresh", true);
    t.p.select(START);
    await named;
    expect(t.selected()).toEqual([START]);
    // The file is there, but what was clicked shows.
    expect(t.item("Publications/One/Fresh.md")).toBeDefined();
    expect(t.row()).toBe("");
    const archived = t.p.archive();
    t.p.select(PART);
    await archived;
    expect(t.selected()).toEqual([PART]);
  });

  it("keeps the selection for the open menu", async () => {
    const t = await setupOpen(START);
    const opening = t.p.openItem(t.item(END), false);
    t.p.select(PART);
    t.p.holdSelection(true);
    await opening;
    expect(t.row()).toBe("Start.md [~End.md]");
    expect(t.selected()).toEqual([PART]);
    // The menu is about an item that goes: then it is about nothing.
    const archived = t.p.archive();
    await archived;
    expect(t.selected()).toEqual([]);
    t.p.holdSelection(false);
    await t.tabs.show(1);
    await t.tabs.nextTab();
    expect(t.selected()).not.toEqual([]);
  });

  it("does not take the focus from the tree after a click there", async () => {
    const t = await setupOpen(START);
    const { focused } = t.view();
    t.p.rename();
    const named = t.p.finishNaming("New", true);
    t.p.select(PART);
    await named;
    expect(t.view().focused).toBe(focused);
  });

  it("says so if another program has removed what gets a name, or its folder", async () => {
    const t = await setupOpen();
    t.p.select(START);
    t.p.rename();
    await t.backend.remove("/Saga", [START]);
    await t.p.finishNaming("New");
    expect(t.state().naming).toBeNull();
    expect(t.state().message).toBe("Start could not be renamed: it does not exist.");
    t.p.select(PART);
    await t.p.newFile();
    await t.backend.remove("/Saga", [PART]);
    t.backend.createFile = () => Promise.reject(new FileError("missing", "missing"));
    await t.p.finishNaming("New");
    expect(t.state().naming).toBeNull();
    expect(t.state().message).toBe("The file could not be made: it does not exist.");
  });

  it("moves items to another folder, with their tabs, and undoes it", async () => {
    const t = await setupOpen(START, END);
    t.p.select(START);
    t.p.select(END, "toggle");
    expect(t.p.moving.names).toBe("2 files");
    expect(t.p.moving.folders.filter((d) => !d.isHere).map((d) => d.path)).toEqual(["Publications", PART, "Research"]);
    await t.p.moveTo({ folder: PART, place: null });
    expect(t.state().last?.text).toBe("Moved 2 files to Part");
    expect(t.selected()).toEqual([`${PART}/Start.md`, `${PART}/End.md`]);
    expect(t.state().open.has(PART)).toBe(true);
    expect(t.row()).toBe("Start.md [End.md]");
    t.view().type("!");
    // What was typed since is saved first, and the tab follows back.
    await t.p.undo();
    expect(t.state().last).toBeNull();
    expect(t.selected()).toEqual([START, END]);
    expect(t.tabs.records().tabs.map((r) => r.path)).toEqual([`/Saga/${START}`, `/Saga/${END}`]);
    expect(t.state().message).toBeNull();
  });

  it("moves items up and down, and sorts a folder", async () => {
    const t = await setupOpen();
    const names = (): string => t.item("Publications/One").items.map((i) => i.name).join(" ");
    t.p.select(END);
    expect(t.p.possible).toMatchObject({ moveUp: true, moveDown: false });
    await t.p.step("up");
    expect(names()).toBe("Start End? Part");
    expect(t.state().last?.text).toBe("Moved End? in One");
    expect(t.selected()).toEqual([END]);
    await t.p.step("up");
    expect(names()).toBe("End? Start Part");
    await t.p.step("up");
    expect(names()).toBe("End? Start Part");
    // Only the last one.
    await t.p.undo();
    expect(names()).toBe("Start End? Part");
    await t.p.undo();
    expect(names()).toBe("Start End? Part");
    t.p.select("Publications/One");
    await t.p.sort();
    expect(names()).toBe("End? Part Start");
    expect(t.state().last?.text).toBe("Sorted One by name");
    await t.p.undo();
    expect(names()).toBe("Start End? Part");
  });

  it("takes the offer to undo away when it is dismissed", async () => {
    const t = await setupOpen(START);
    t.p.rename();
    await t.p.finishNaming("New");
    const { focus } = t.state();
    t.p.dismiss(true);
    expect(t.state().last).toBeNull();
    expect(t.state().focus).toBe(focus);
    // Nothing is left to undo, and the change stays.
    await t.p.undo(true);
    expect(t.item("Publications/One").items.map((i) => i.name)).toContain("New");
    t.p.dismiss();
    expect(t.state().focus).not.toBe(focus);
  });

  it("offers to undo a rename and archiving, and nothing that came before a new one", async () => {
    const t = await setupOpen(START);
    t.p.rename();
    await t.p.finishNaming("New");
    expect(t.state().last?.text).toBe("Renamed Start to New");
    const { focus } = t.state();
    await t.p.undo(true);
    expect(t.state().focus).toBe(focus);
    expect(t.row()).toBe("[Start.md]");
    t.p.select(START);
    await t.p.archive();
    expect(t.state().last?.text).toBe("Moved Start to the Archive");
    t.p.select(PART);
    t.answers.push("delete");
    await t.p.remove();
    expect(t.state().last).toBeNull();
    t.p.select(END);
    await t.p.archive();
    await t.p.newFile();
    await t.p.finishNaming("Fresh");
    expect(t.state().last).toBeNull();
    t.p.select("Publications/One");
    await t.p.archive();
    await t.p.open("/Other");
    expect(t.state().last).toBeNull();
  });

  it("says so if a moved item gets a number, or cannot be moved", async () => {
    const t = await setupOpen();
    t.p.select(START);
    const { move, rename } = t.backend;
    t.backend.move = async (root, [path = ""]) => rename(root, path, "Start 2", []);
    await t.p.moveTo({ folder: PART, place: null });
    expect(t.state().last?.text).toBe("Moved Start to Part as Start 2");
    t.backend.move = move;
    t.p.select(END);
    t.fail.at = END;
    await t.p.moveTo({ folder: PART, place: null });
    expect(t.state().message).toBe("End? could not be moved: it is in use.");
    // Still the one before: this one has moved nothing.
    expect(t.state().last?.text).toBe("Moved Start to Part as Start 2");
    expect(t.selected()).toEqual([END]);
  });

  it("moves what its window named, whatever is selected since", async () => {
    const t = await setupOpen();
    t.p.select(END);
    const { names, move } = t.p.moving;
    // A file that was clicked before opens only now.
    await t.p.openItem(t.item(START), false);
    expect(t.selected()).toEqual([START]);
    expect(names).toBe("End?");
    await move(PART);
    expect(t.state().last?.text).toBe("Moved End? to Part");
    expect(t.disk.files.has(`/Saga/${START}`)).toBe(true);
  });

  it("takes the field for a name along, or away with its folder", async () => {
    const t = await setupOpen();
    t.p.select(PART);
    t.p.rename();
    await t.p.finishNaming("P2");
    const renamed = "Publications/One/P2";
    t.p.select(renamed);
    await t.p.newFile();
    expect(t.state().naming?.place.folder).toBe(renamed);
    await t.p.undo(true);
    expect(t.state().naming).toMatchObject({ what: "file", place: { folder: PART, after: null } });
    t.p.cancelNaming();
    // The item that is to get a name goes back too.
    t.p.select(END);
    await t.p.moveTo({ folder: PART, place: null });
    t.p.rename();
    await t.p.undo(true);
    expect(t.state().naming).toMatchObject({ what: { path: END }, place: { folder: "Publications/One", after: END } });
    t.p.cancelNaming();
    // Of a folder that goes, nothing is left to name.
    t.p.select(PART);
    await t.p.newFile();
    t.answers.push("delete");
    await t.p.remove();
    expect(t.state().naming).toBeNull();
  });

  it("says what could not be put back, and offers it again", async () => {
    const t = await setupOpen();
    t.p.select(START);
    t.p.select(END, "toggle");
    await t.p.archive();
    t.fail.at = "Archive/Start.md";
    await t.p.undo();
    expect(t.state().message).toBe("Start could not be put back: it is in use. None of the 2 items were put back.");
    expect(t.state().last?.text).toBe("Moved 2 files to the Archive");
    // Nor does an operation that did nothing take the offer away.
    t.p.toggle("Archive");
    t.p.select("Archive/Start.md");
    t.answers.push("delete");
    await t.p.remove();
    expect(t.state().message).toContain("could not be deleted");
    expect(t.state().last?.text).toBe("Moved 2 files to the Archive");
    t.fail.at = null;
    await t.p.undo();
    expect(t.state().last).toBeNull();
    expect(t.disk.files.has(`/Saga/${START}`)).toBe(true);
  });

  it("drops from the selection what no longer shows", async () => {
    const t = await setupOpen();
    t.p.select(START);
    t.p.select("Research", "toggle");
    t.p.toggle("Publications/One");
    expect(t.selected()).toEqual(["Research"]);
    t.p.toggle("Publications/One");
    t.p.select(END);
    t.p.toggle("Publications");
    expect(t.state().selection).toMatchObject({ items: new Set(), current: "Publications" });
  });
});

describe("changes by another program", () => {
  const NEW = "Publications/One/New.md";
  /** Opens the project, and lets it look at the disk once the watcher has started. */
  const opened = async (t: ReturnType<typeof setup>): Promise<void> => {
    await t.p.open("/Saga");
    await vi.advanceTimersByTimeAsync(0);
  };

  it("are watched for in the open project", async () => {
    const t = setup();
    await opened(t);
    await t.p.open("/Other");
    await t.p.close();
    await vi.advanceTimersByTimeAsync(0);
    expect(t.watched).toEqual(["/Saga", "/Other", null]);
  });

  it("show in the tree, and the selection stays", async () => {
    const t = setup();
    await opened(t);
    t.p.select(START);
    t.put("/Saga", "Publications/One", text(NEW));
    await t.p.diskChanged();
    expect(t.item(NEW)).toBeTruthy();
    expect(t.selected()).toEqual([START]);
    t.move("/Saga", START, "");
    await t.p.diskChanged();
    expect(t.selected()).toEqual([]);
  });

  it("leave everything as it is if nothing has changed", async () => {
    const t = setup();
    await opened(t);
    const before = t.state();
    t.projects.set("/Saga", structuredClone(t.projects.get("/Saga")!));
    await t.p.diskChanged();
    expect(t.state()).toBe(before);
  });

  it("rename an open file: its tab follows, also if the new one comes first", async () => {
    const t = setup();
    await opened(t);
    await t.p.openItem(t.item(START), true);
    // A copy, and only later the old one goes.
    t.disk.files.set(`/Saga/${NEW}`, t.disk.files.get(`/Saga/${START}`)!);
    t.put("/Saga", "Publications/One", text(NEW));
    await t.p.diskChanged();
    expect(t.row()).toBe("[Start.md]");
    t.move("/Saga", START, "");
    await t.p.diskChanged();
    expect(t.row()).toBe("[New.md]");
    expect(t.selected()).toEqual([NEW]);
  });

  it("rename an open file there and back", async () => {
    const t = setup();
    await opened(t);
    await t.p.openItem(t.item(START), true);
    for (const [from, to] of [[START, NEW], [NEW, START], [START, NEW]] as const) {
      t.move("/Saga", from, to);
      await t.p.diskChanged();
      expect(t.row()).toBe(`[${to.split("/").pop()}]`);
    }
  });

  it("delete an open file: long ago made files are not it", async () => {
    const t = setup();
    await opened(t);
    await t.p.openItem(t.item(START), true);
    t.disk.files.set(`/Saga/${NEW}`, t.disk.files.get(`/Saga/${START}`)!);
    t.put("/Saga", "Publications/One", text(NEW));
    await t.p.diskChanged();
    await vi.advanceTimersByTimeAsync(NEW_FOR_MS);
    t.move("/Saga", START, "");
    await t.p.diskChanged();
    expect(t.row()).toBe("[Start.md]");
  });

  it("wait for an operation, whose tree they do not replace", async () => {
    const t = setup();
    await opened(t);
    await t.p.openItem(t.item(START), true);
    const { rename } = t.backend;
    let looking: Promise<void> | undefined;
    t.backend.rename = async (...args) => {
      const done = await rename(...args);
      looking = t.p.diskChanged();
      await looking;
      return done;
    };
    t.p.select(START);
    t.p.rename();
    await t.p.finishNaming("First");
    await vi.advanceTimersByTimeAsync(0);
    expect(t.row()).toBe("[First.md]");
    expect(t.selected()).toEqual(["Publications/One/First.md"]);
    expect(looking).toBeDefined();
  });

  it("do not bring back an older tree that was read slowly", async () => {
    const t = setup();
    await opened(t);
    const { read } = t.backend;
    let slow = (): void => {};
    t.backend.read = async (root) => {
      const old = await read(root);
      await new Promise<void>((resolve) => (slow = resolve));
      return old;
    };
    const first = t.p.refresh();
    await vi.advanceTimersByTimeAsync(0);
    t.backend.read = read;
    t.put("/Saga", "Publications/One", text(NEW));
    await t.p.refresh();
    slow();
    await first;
    expect(t.item(NEW)).toBeTruthy();
  });

  it("take the field for a name along, or away with its folder", async () => {
    const t = setup();
    await opened(t);
    t.p.select(START);
    await t.p.newFile();
    t.move("/Saga", START, "");
    await t.p.diskChanged();
    expect(t.state().naming?.place).toEqual({ folder: "Publications/One", after: null });
    t.move("/Saga", "Publications/One", "");
    await t.p.diskChanged();
    expect(t.state().naming).toBeNull();
  });

  it("make the project unreadable for a while", async () => {
    const t = setup();
    await opened(t);
    const project = t.projects.get("/Saga")!;
    t.projects.delete("/Saga");
    await t.p.diskChanged();
    expect(t.state().message).toMatch(/could not be read again/);
    expect(t.state().project).not.toBeNull();
    t.projects.set("/Saga", project);
    await t.p.diskChanged();
    expect(t.state().message).toBeNull();
  });

  it("reach files outside a project too", async () => {
    const t = setup();
    t.disk.files.set("/x.md", "one");
    await t.tabs.openNamed("/x.md");
    t.disk.files.set("/x.md", "two");
    await t.p.diskChanged();
    expect(t.view().text).toBe("two");
  });

  it("show if they came while the project was opening", async () => {
    const t = setup();
    const { watch } = t.backend;
    t.backend.watch = async (root) => {
      if (!t.watched.includes(root)) t.put("/Saga", "Publications/One", text(NEW));
      await watch(root);
    };
    await opened(t);
    expect(t.item(NEW)).toBeTruthy();
  });

  it("are watched for again when the folder was away or could not be watched", async () => {
    const t = setup();
    vi.spyOn(console, "error").mockImplementation(() => {});
    const { watch } = t.backend;
    t.backend.watch = () => Promise.reject(new FileError("other", "no"));
    await opened(t);
    t.backend.watch = watch;
    await t.p.diskChanged();
    await vi.advanceTimersByTimeAsync(0);
    expect(t.watched).toEqual(["/Saga"]);
    const project = t.projects.get("/Saga")!;
    t.projects.delete("/Saga");
    await t.p.diskChanged();
    t.projects.set("/Saga", project);
    await t.p.diskChanged();
    await vi.advanceTimersByTimeAsync(0);
    expect(t.watched).toEqual(["/Saga", "/Saga"]);
    vi.restoreAllMocks();
  });

  it("rename an open file while an operation runs", async () => {
    const t = setup();
    await opened(t);
    await t.p.openItem(t.item(START), true);
    const { archive } = t.backend;
    t.backend.archive = async (...args) => {
      const done = await archive(...args);
      t.move("/Saga", START, NEW);
      return done;
    };
    t.p.select(END);
    await t.p.archive();
    await t.p.diskChanged();
    expect(t.row()).toBe("[New.md]");
  });

  it("rename an open .txt file", async () => {
    const t = setup();
    const notes = { ...text("Publications/One/notes.txt"), kind: "other" as const };
    t.put("/Saga", "Publications/One", notes);
    t.disk.files.set("/Saga/Publications/One/notes.txt", "notes");
    await opened(t);
    await t.p.openItem(t.item(notes.path), true);
    t.move("/Saga", notes.path, "Publications/One/ideas.txt");
    await t.p.diskChanged();
    expect(t.row()).toBe("[ideas.txt]");
  });

  it("rename the shown file: what else is selected stays selected", async () => {
    const t = setup();
    await opened(t);
    await t.p.openItem(t.item(START), true);
    t.p.select(END);
    t.move("/Saga", START, NEW);
    await t.p.diskChanged();
    expect(t.row()).toBe("[New.md]");
    expect(t.selected()).toEqual([END]);
    // Selected together.
    t.p.select(NEW, "toggle");
    t.move("/Saga", NEW, START);
    await t.p.diskChanged();
    expect(t.selected().sort()).toEqual([END, START].sort());
  });

  it("are watched for afresh when the window gets the focus, once at a time", async () => {
    const t = setup();
    t.p.windowFocused();
    await opened(t);
    expect(t.watched).toEqual(["/Saga"]);
    const { watch } = t.backend;
    let start = (): void => {};
    t.backend.watch = async (root) => {
      await new Promise<void>((resolve) => (start = resolve));
      await watch(root);
    };
    t.put("/Saga", "Publications/One", text(NEW));
    t.p.windowFocused();
    t.p.windowFocused();
    await vi.advanceTimersByTimeAsync(0);
    // The tree does not wait for the watcher.
    expect(t.item(NEW)).toBeTruthy();
    start();
    await vi.advanceTimersByTimeAsync(0);
    expect(t.watched).toEqual(["/Saga", "/Saga"]);
  });
});

describe("links to files that another program has renamed", () => {
  it("follow when the user says so", async () => {
    const t = setup();
    await t.p.open("/Saga");
    t.disk.files.set("/Saga/Publications/One/End.md", "see [[Old name]]");
    await t.tabs.openNamed("/Saga/Publications/One/End.md");
    t.p.linksLeft({ root: "/Other", links: [["x", "y.md"]] });
    expect(t.state().left).toEqual([]);
    t.p.linksLeft({ root: "/Saga", links: [["Old name", "Research/New.md"]] });
    expect(t.state().left).toHaveLength(1);
    await t.p.catchUp();
    expect(t.caughtUp).toEqual([["Old name"]]);
    expect(t.state().left).toEqual([]);
    expect(t.view().text).toBe("see [[New]]");
    t.p.linksLeft({ root: "/Saga", links: [["Old name", "Research/New.md"]] });
    t.p.leaveLinks();
    await t.p.catchUp();
    expect(t.caughtUp).toHaveLength(1);
    t.p.linksLeft({ root: "/Saga", links: [["Old name", "Research/New.md"]] });
    await t.p.close();
    expect(t.state().left).toEqual([]);
  });
});

describe("links that Lexi could not finish", () => {
  it("are told about when the project opens", async () => {
    const t = setup();
    await t.p.open("/Saga");
    expect(t.state().message).toBeNull();
    await t.p.close();
    t.unlinked.push("Research/x.md");
    await t.p.open("/Saga");
    expect(t.state().message).toContain("links had followed");
    expect(t.state().message).toContain("They are in: x.md.");
  });

  it("do not take the way to undo the last operation", async () => {
    const t = setup();
    await t.p.open("/Saga");
    t.p.select(START);
    await t.p.archive();
    const { last } = t.state();
    expect(last).not.toBeNull();
    t.p.linksLeft({ root: "/Saga", links: [["Old name", "Research/New.md"]] });
    expect(t.state().last).toBe(last);
    await t.p.catchUp();
    expect(t.state()).toMatchObject({ left: [], last });
    await t.p.undo();
    expect(t.disk.files.has(`/Saga/${START}`)).toBe(true);
  });
});

describe("a project in two windows", () => {
  it("is released when it is left, or was not opened after all", async () => {
    const t = setup();
    await t.p.open("/Saga");
    await t.p.open("/Other");
    expect(t.released).toEqual(["/Saga"]);
    await t.tabs.newFile();
    t.view().type("draft");
    // Cancelled.
    t.answers.push(null);
    await t.p.open("/Saga");
    expect(t.state().project?.root).toBe("/Other");
    expect(t.released).toEqual(["/Saga", "/Saga"]);
    t.answers.push("discard");
    await t.p.close();
    expect(t.released).toEqual(["/Saga", "/Saga", "/Other"]);
  });

  it("does not open the second time, nor the file named with it", async () => {
    const t = setup();
    t.backend.open = () => Promise.reject(new FileError("inUse", "in use"));
    await t.p.start({ project: "/Saga", file: `/Saga/${START}` });
    expect(t.state()).toMatchObject({ project: null });
    expect(t.state().message).toMatch(/open in another window/);
    expect(t.row()).toBe("");
  });
});

describe("the cards of a folder", () => {
  const ONE = "Publications/One";
  const PART = `${ONE}/Part`;
  const IN = `${PART}/In.md`;

  async function cards(folder = ONE) {
    const t = setup();
    await t.p.open("/Saga");
    await t.p.showCardsOf(folder);
    t.p.goOnIn("cards");
    return t;
  }

  it("show also in the tree, and what was selected in them stays", async () => {
    const t = setup();
    await t.p.open("/Saga");
    t.p.toggle("Publications");
    t.p.select("Publications");
    await t.p.showCardsOf(ONE);
    expect(t.state()).toMatchObject({ cards: ONE, inCards: true });
    expect([...t.state().open]).toEqual(expect.arrayContaining(["Publications", ONE]));
    expect(t.selected()).toEqual([ONE]);
    // The folder itself is not on a card, so no command is about it.
    expect(t.p.possible.rename).toBe(false);
    t.p.selectCard(START);
    expect(t.p.possible.rename).toBe(true);
    await t.tabs.openNamed(`/Saga/${END}`);
    expect(t.state()).toMatchObject({ cards: null, inCards: false });
    t.p.select(START);
    await t.p.showCards();
    expect(t.state().cards).toBe(ONE);
    expect(t.selected()).toEqual([START]);
  });

  it("lead into a folder and back to its card", async () => {
    const t = await cards();
    t.p.selectCard(PART);
    await t.p.showCards();
    expect(t.state().cards).toBe(PART);
    expect(t.selected()).toEqual([PART]);
    expect(t.p.canShowCards).toBe(false);
    await t.p.showCardsOf("Publications");
    expect(t.selected()).toEqual([ONE]);
    // The key for the cards shows the text of a file.
    await t.p.showCardsOf(ONE);
    t.p.selectCard(START);
    await t.p.showCards();
    expect(t.view().text).toBe(t.disk.files.get(`/Saga/${START}`));
  });

  it("are selected among themselves, also if the folder is closed in the tree", async () => {
    const t = await cards();
    t.p.selectCard(START);
    t.p.selectCard(END, "range");
    expect(t.selected()).toEqual([START, PART, END]);
    t.p.selectCard(PART, "toggle");
    expect(t.selected()).toEqual([START, END]);
    t.p.hideCards(ONE, new Set([START]));
    expect(t.selected()).toEqual([START]);
    t.p.toggle(ONE);
    expect(t.selected()).toEqual([]);
    t.p.selectCard(END, "toggle");
    expect(t.selected()).toEqual([END]);
    expect(t.state().open.has(ONE)).toBe(true);
  });

  it("are selected only where they show", async () => {
    const t = await cards();
    t.p.hideCards(ONE, new Set([START, END]));
    t.p.selectCard(START);
    t.p.selectCard(END, "range");
    expect(t.selected()).toEqual([START, END]);
    // With what they go on from.
    t.p.hideCards(ONE, new Set([START]));
    expect(t.state().selection).toMatchObject({ current: null, anchor: START });
    // Those of another folder all show.
    await t.p.showCardsOf("Publications");
    t.p.selectCard(ONE);
    expect(t.selected()).toEqual([ONE]);
  });

  it("show everything below the folder, in sections", async () => {
    const t = await cards();
    t.p.showWhole(true);
    t.p.selectCard(START);
    t.p.selectCard(IN, "range");
    expect(t.selected()).toEqual([START, PART, IN]);
    t.p.selectCard(IN);
    expect(t.p.possible.rename).toBe(true);
    // A new one goes behind the selected card, or into the section whose heading is selected.
    await t.p.newFile();
    expect(t.state().naming).toMatchObject({ at: "cards", place: { folder: PART, after: IN } });
    t.p.cancelNaming();
    t.p.selectCard(PART);
    await t.p.newFile();
    expect(t.state().naming).toMatchObject({ at: "cards", place: { folder: PART, after: null } });
    await t.p.finishNaming("Later");
    expect(t.selected()).toEqual([`${PART}/Later.md`]);
    expect(t.state().cards).toBe(ONE);
    // Only what is right in it again: the card of the folder with it is selected.
    t.p.showWhole(false);
    expect(t.selected()).toEqual([PART]);
    // What is selected somewhere else in the tree has nothing to do with it.
    t.p.goOnIn("tree");
    t.p.select("Research");
    t.p.showWhole(true);
    expect(t.selected()).toEqual(["Research"]);
  });

  it("go from one section to another, and stay selected", async () => {
    const t = await cards();
    t.p.showWhole(true);
    t.p.selectCard(START);
    await t.p.moveTo({ folder: PART, place: "first" });
    expect(t.item(PART).items.map((i) => i.name)).toEqual(["Start", "In"]);
    expect(t.selected()).toEqual([`${PART}/Start.md`]);
    await t.p.undo();
    expect(t.selected()).toEqual([START]);
    // Into a closed one they are gone from sight.
    t.p.toggleSection(PART);
    await t.p.moveTo({ folder: PART, place: null });
    expect(t.selected()).toEqual([PART]);
  });

  it("can be closed, which follows the folder and is kept with the project", async () => {
    const t = await cards();
    t.p.showWhole(true);
    t.p.selectCard(IN);
    t.p.toggleSection(PART);
    expect(t.selected()).toEqual([PART]);
    t.p.selectCard(START);
    t.p.selectCard(END, "range");
    expect(t.selected()).toEqual([START, PART, END]);
    // The field for a new name must show.
    t.p.selectCard(PART);
    await t.p.newFile();
    expect(t.state().sections.closed.size).toBe(0);
    t.p.toggleSection(PART);
    expect(t.state().naming).toBeNull();
    t.p.selectCard(PART);
    t.p.rename();
    await t.p.finishNaming("Second");
    expect([...t.state().sections.closed]).toEqual([`${ONE}/Second`]);
    await t.p.close();
    expect(t.state().project).toBeNull();
    await t.p.open("/Saga");
    expect(t.state().sections).toEqual({ whole: true, closed: new Set([`${ONE}/Second`]) });
    await t.p.close();
    await t.p.open("/Other");
    expect(t.state().sections).toEqual({ whole: false, closed: new Set() });
  });

  it("are selected without the headings that show only for them", async () => {
    const t = await cards("Publications");
    t.p.showWhole(true);
    t.p.hideCards("Publications", new Set([ONE, START, PART, IN]), new Set([ONE, PART]));
    t.p.selectCard(START);
    t.p.selectCard(IN, "range");
    expect(t.selected()).toEqual([START, IN]);
    // The one that the user clicks counts.
    t.p.selectCard(PART, "range");
    expect(t.selected()).toEqual([START, PART]);
  });

  it("keep the heading selected when its section closes while a new card is made", async () => {
    const t = await cards();
    t.p.showWhole(true);
    for (const what of ["file", "folder"] as const) {
      t.p.selectCard(PART);
      if (what === "file") await t.p.newFile();
      else t.p.newFolder();
      const making = t.p.finishNaming(`New ${what}`, true);
      t.p.toggleSection(PART);
      await making;
      expect(t.item(PART).items.map((i) => i.name)).toContain(`New ${what}`);
      expect(t.selected()).toEqual([PART]);
      expect(t.p.possible.rename).toBe(true);
      expect(t.state().sections.closed.has(PART)).toBe(true);
    }
  });

  it("come back around a text that was opened from a section", async () => {
    const t = await cards();
    t.p.showWhole(true);
    t.p.selectCard(IN);
    await t.p.showCards();
    expect(t.state().cards).toBeNull();
    t.p.toggleSection(PART);
    t.p.goOnIn("tree");
    t.p.select(IN);
    await t.p.showCards();
    expect(t.state().cards).toBe(ONE);
    expect(t.selected()).toEqual([IN]);
    expect(t.state().sections.closed.size).toBe(0);
  });

  it("give up a name or an abstract when others take their place", async () => {
    const t = await cards();
    t.p.selectCard(PART);
    await t.p.newFile();
    await t.p.showCardsOf(PART);
    expect(t.state().naming).toBeNull();
    await t.p.newFile();
    expect(t.state().naming).toMatchObject({ at: "cards", place: { folder: PART } });
    await t.p.showCardsOf(ONE);
    t.p.editAbstract();
    expect(t.state().writing).toEqual({ path: PART });
    await t.p.showCardsOf(PART);
    expect(t.state().writing).toBeNull();
  });

  it("stay with what is left when some are moved away", async () => {
    const t = await cards();
    const { focus } = t.state();
    t.p.selectCard(START);
    await t.p.moveTo({ folder: PART, place: null });
    expect(t.item(PART).items.map((i) => i.name)).toContain("Start");
    expect(t.selected()).toEqual([PART]);
    expect(t.state().cards).toBe(ONE);
    expect(t.state().focus).toBe(focus + 1);
    await t.p.undo();
    expect(t.selected()).toEqual([START]);
    // In their order they stay selected.
    await t.p.step("down");
    expect(t.item(ONE).items.map((i) => i.name)).toEqual(["Part", "Start", "End?"]);
    expect(t.selected()).toEqual([START]);
  });

  it("get new files behind the selected one, and stay", async () => {
    const t = await cards();
    t.p.selectCard(PART);
    await t.p.newFile();
    expect(t.state().naming).toMatchObject({ at: "cards", place: { folder: ONE, after: PART } });
    await t.p.finishNaming("New");
    expect(t.state().cards).toBe(ONE);
    expect(t.selected()).toEqual([`${ONE}/New.md`]);
    t.p.rename();
    expect(t.state().naming).toMatchObject({ at: "cards" });
    const { focus } = t.state();
    t.p.cancelNaming();
    expect(t.state().focus).toBe(focus + 1);
    // From the tree the field is there.
    t.p.goOnIn("tree");
    t.p.rename();
    expect(t.state().naming).toMatchObject({ at: "tree" });
    t.p.cancelNaming();
    // It goes with the cards.
    t.p.goOnIn("cards");
    t.p.rename();
    await t.tabs.openNamed(`/Saga/${START}`);
    expect(t.state().naming).toBeNull();
  });

  it("have abstracts, which can be undone", async () => {
    const t = await cards();
    expect(t.p.canEditAbstract).toBe(false);
    t.p.selectCard(PART);
    t.p.editAbstract();
    expect(t.state().writing).toEqual({ path: PART });
    expect(await t.p.setAbout(PART, { summary: "At sea" })).toBeNull();
    t.p.endAbstract(false);
    expect(t.state().writing).toBeNull();
    expect(t.item(PART).summary).toBe("At sea");
    expect(t.state().last?.text).toBe("Changed the abstract of Part");
    expect(t.selected()).toEqual([PART]);
    await t.p.undo();
    expect(t.item(PART).summary).toBeNull();

    const before = t.disk.files.get(`/Saga/${START}`);
    await t.p.setAbout(START, { summary: "A storm" });
    expect(t.disk.files.get(`/Saga/${START}`)).toBe(`${before}~A storm~`);
    await t.p.undo();
    // Of the selected card it goes through its document.
    t.p.selectCard(START);
    const id = (t.tabs as unknown as { active: { id: number } }).active.id;
    await t.tabs.attach(id, `/Saga/${START}`);
    await t.p.setAbout(START, { summary: "A calm" });
    expect(t.tabs.documentOf(id)?.text).toBe(`${before}~A calm~`);
    expect(t.state().last).toBeNull();
    expect(t.selected()).toEqual([START]);
  });

  it("take an abstract also while another command runs", async () => {
    const t = await cards();
    const { relocate } = t.tabs;
    let tries = 0;
    t.tabs.relocate = async (...args) => {
      if (tries++ === 0) return false;
      return relocate.apply(t.tabs, args);
    };
    const setting = t.p.setAbout(PART, { summary: "Late" });
    await vi.advanceTimersByTimeAsync(500);
    expect(await setting).toBeNull();
    expect(t.item(PART).summary).toBe("Late");
  });

  it("leave alone what is typed while a change is made", async () => {
    const t = await cards();
    const end = vi.spyOn(t.tabs, "endInput");
    await t.p.setAbout(PART, { tags: ["sea"] });
    expect(end).not.toHaveBeenCalled();
    t.p.selectCard(PART);
    await t.p.step("up");
    expect(end).toHaveBeenCalled();
  });

  it("take one change after the other, also when the first has to wait", async () => {
    const t = await cards();
    const { relocate } = t.tabs;
    let tries = 0;
    t.tabs.relocate = async (...args) => (tries++ === 0 ? false : relocate.apply(t.tabs, args));
    const both = [t.p.setAbout(PART, { summary: "First" }), t.p.setAbout(PART, { summary: "Second" })];
    await vi.advanceTimersByTimeAsync(500);
    expect(await Promise.all(both)).toEqual([null, null]);
    expect(t.item(PART).summary).toBe("Second");
  });

  it("have what is being typed taken before the project is left", async () => {
    const t = await cards();
    // The field gives its text when it is asked to.
    let typed: string | null = "Just now";
    t.tabs.endInput = async () => {
      if (typed !== null) void t.p.setAbout(PART, { summary: typed });
      typed = null;
    };
    let summary: string | null | undefined;
    const { closeAll } = t.tabs;
    t.tabs.closeAll = (before) => {
      summary = t.item(PART).summary;
      return closeAll.call(t.tabs, before);
    };
    await t.p.close();
    expect(summary).toBe("Just now");
    expect(t.state().project).toBeNull();
  });

  it("ask about an abstract that failed before, unless it is given up", async () => {
    const t = await cards();
    const { changeAbout } = t.backend;
    t.backend.changeAbout = async () => Promise.reject(new FileError("other", "it is damaged"));
    expect(await t.p.setAbout(PART, { summary: "Typed" })).toBe("Part could not be changed: it is damaged.");
    t.answers.push(null);
    await t.p.close();
    expect(t.state().project).not.toBeNull();
    expect(t.asked.at(-1)?.text).toBe("Part could not be changed: it is damaged.");
    t.p.giveUp(PART);
    expect(await t.p.mayLeave()).toBe(true);
    // Before that it is tried again.
    await t.p.setAbout(PART, { summary: "Typed" });
    t.backend.changeAbout = changeAbout;
    expect(await t.p.mayLeave()).toBe(true);
    expect(t.item(PART).summary).toBe("Typed");
  });

  it("have a name taken that was being typed when they go", async () => {
    const t = await cards();
    t.p.selectCard(START);
    await t.p.newFile();
    t.p.typed("Chapter 5");
    await t.tabs.openNamed(`/Saga/${END}`);
    expect(t.state().naming).toBeNull();
    await vi.waitFor(() => expect(t.disk.files.has(`/Saga/${ONE}/Chapter 5.md`)).toBe(true));
    await vi.advanceTimersByTimeAsync(0);
    // The user stays with what they went on with.
    expect(t.selected()).toEqual([END]);

    t.p.goOnIn("tree");
    await t.p.showCardsOf(ONE);
    t.p.goOnIn("cards");
    t.p.selectCard(PART);
    t.p.rename();
    t.p.typed("Section");
    await t.p.showCardsOf("Publications");
    await vi.waitFor(() => expect(t.item(`${ONE}/Section`).name).toBe("Section"));
    // What was given up does not count, and neither for the next one.
    await t.p.showCardsOf(ONE);
    await t.p.newFile();
    t.p.typed("Never");
    t.p.cancelNaming();
    await t.p.newFile();
    await t.p.showCardsOf("Publications");
    await vi.advanceTimersByTimeAsync(500);
    expect(t.disk.files.has(`/Saga/${ONE}/Never.md`)).toBe(false);
  });

  it("have an abstract follow its folder when that is renamed meanwhile", async () => {
    const t = await cards();
    t.p.selectCard(PART);
    t.p.rename();
    await t.p.finishNaming("Section");
    t.p.editAbstract();
    expect(t.state().writing).toEqual({ path: `${ONE}/Section` });
    const undoing = t.p.undo(true);
    const setting = t.p.setAbout(`${ONE}/Section`, { summary: "At sea" });
    await undoing;
    expect(t.state().writing).toEqual({ path: PART });
    expect(await setting).toBeNull();
    expect(t.item(PART).summary).toBe("At sea");
  });

  it("leave the last operation there to undo when nothing changes", async () => {
    const t = await cards();
    t.p.selectCard(START);
    await t.p.moveTo({ folder: PART, place: null });
    const { last } = t.state();
    expect(last).not.toBeNull();
    const { changeAbout } = t.backend;
    t.backend.changeAbout = async (...args) => ({ ...(await changeAbout(...args)), undo: null });
    expect(await t.p.setAbout(PART, { tags: ["sea"] })).toBeNull();
    expect(t.state().last).toBe(last);
  });

  it("go to another folder also while an abstract is being saved", async () => {
    const t = await cards();
    const { changeAbout } = t.backend;
    // The click comes while the disk is still at work.
    let going: Promise<void> | undefined;
    t.backend.changeAbout = async (...args) => {
      going = t.p.showCardsOf("Publications");
      await vi.advanceTimersByTimeAsync(50);
      return changeAbout(...args);
    };
    const setting = t.p.setAbout(PART, { summary: "At sea" });
    await setting;
    await going;
    expect(t.state().cards).toBe("Publications");
    expect(await setting).toBeNull();
  });

  it("ask before a change is lost that could not be made", async () => {
    const t = await cards();
    let isTyped = true;
    t.tabs.endInput = async () => {
      if (isTyped) void t.p.setAbout(`${ONE}/Gone`, { summary: "Nowhere" });
      isTyped = false;
    };
    t.answers.push(null, null);
    await t.p.close();
    expect(t.state().project).not.toBeNull();
    isTyped = true;
    expect(await t.p.mayLeave()).toBe(false);
    isTyped = true;
    t.answers.push("leave");
    await t.p.close();
    expect(t.state().project).toBeNull();
  });
});
