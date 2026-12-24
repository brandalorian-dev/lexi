// The open project (M3_PLAN section 3.4): creating, opening and leaving one, its tree with
// the open folders and the selected item, naming a new file, and what is kept for the next
// time. Its files open in tabs (tabs.ts).
//
// Nothing here knows Tauri, Svelte or the engine, so the rules are tested without them
// (projects.test.ts).

import { fileName, FileError, reason } from "./files";
import {
  canOpen,
  findItem,
  foldersAbove,
  foldersOpenAtFirst,
  fullPath,
  placeForNew,
  placeIn,
  type NewPlace,
  type ProjectData,
  type ProjectItem,
} from "./project";
import { readSession, storedSession, type Session, type StoredSession, type TabRecords } from "./session";
import type { TabsState } from "./tabs";

export interface RecentProject {
  readonly root: string;
  readonly name: string;
}

/** The disk, the records and the folder dialog. Operations throw `FileError`. */
export interface ProjectBackend {
  /** Opens the project in a folder, or the one the folder is in. */
  open(root: string): Promise<{ project: ProjectData; session: unknown }>;
  read(root: string): Promise<ProjectData>;
  /** Returns the project's folder and the place of its first file. */
  create(parent: string, name: string, manuscript: string | null): Promise<{ root: string; first: string | null }>;
  createFile(root: string, place: NewPlace, name: string): Promise<{ path: string; unordered: boolean }>;
  /** The projects opened before, the last one first. */
  recent(): Promise<RecentProject[]>;
  isThere(root: string): Promise<boolean>;
  forget(root: string): Promise<void>;
  leave(root: string, session: StoredSession): Promise<void>;
  /** Where a new project is likely to go. */
  likelyFolder(): Promise<string | null>;
  /** The folder the user picked, or null. */
  pickFolder(title: string, start?: string): Promise<string | null>;
}

/** What is needed from the tabs. */
export interface ProjectTabs {
  newFile(): Promise<void>;
  openNamed(path: string, temporary?: boolean): Promise<void>;
  restore(records: TabRecords): Promise<void>;
  records(): TabRecords;
  closeAll(before: () => void): Promise<boolean>;
}

/** The name of a new file is being typed. */
export interface Naming {
  readonly place: NewPlace;
  readonly error: string | null;
  /** Goes up each time the user asks for a new file, so that the field takes the focus. */
  readonly asked: number;
}

export interface ProjectsState {
  readonly project: ProjectData | null;
  /** The places of the folders that are open in the tree. */
  readonly open: ReadonlySet<string>;
  readonly selected: string | null;
  readonly naming: Naming | null;
  readonly recent: readonly RecentProject[];
  /** The recent projects that are no longer where they were. */
  readonly gone: ReadonlySet<string>;
  /** The system's folder dialog is open. */
  readonly picking: boolean;
  /** What went wrong, until the next command or until the user closes it. */
  readonly message: string | null;
}

export const NO_PROJECTS: ProjectsState = {
  project: null,
  open: new Set(),
  selected: null,
  naming: null,
  recent: [],
  gone: new Set(),
  picking: false,
  message: null,
};

/** How long after a change the open tabs and folders are kept, for when Lexi crashes. */
export const KEEP_AFTER_MS = 1_000;

function openingFailed(root: string, error: unknown): string {
  const name = fileName(root.replace(/[\\/]+$/, ""));
  switch (error instanceof FileError ? error.kind : "other") {
    case "notAProject":
      return (
        `${name} is not a Lexi project: it has no lexi.yaml. Lexi cannot turn a folder into a project yet. ` +
        "Make a new project, and copy your files into its folder with the file manager."
      );
    case "newer":
      return `${name} was made by a newer version of Lexi, and this one could damage it. Update Lexi to open it.`;
    default:
      return `${name} could not be opened: ${reason(error)}`;
  }
}

export class Projects {
  private state = NO_PROJECTS;
  /** A command is running. Others are ignored. */
  private busy = false;
  private timer: ReturnType<typeof setTimeout> | undefined;
  /** What the tabs were when they were looked at last. */
  private shownPath: string | null = null;
  private tabsKey = "";
  /** The files clicked in the tree, one after the other. */
  private opening: Promise<void> = Promise.resolve();

  constructor(
    private readonly tabs: ProjectTabs,
    private readonly backend: ProjectBackend,
    private readonly onState: (state: ProjectsState) => void,
  ) {}

  destroy(): void {
    clearTimeout(this.timer);
  }

  // Opening and leaving

  /** Opens what was named at start, if anything was. */
  async start(named: { project: string | null; file: string | null }): Promise<void> {
    if (named.project !== null) await this.open(named.project);
    if (named.file !== null) await this.tabs.openNamed(named.file);
    await this.loadRecent();
  }

  /** Opens a project in place of what is open. `first` is a file in it to show. */
  open(root: string, first: string | null = null): Promise<void> {
    return this.command(() => this.openNow(root, first));
  }

  /** Asks for the folder. */
  pick(): Promise<void> {
    return this.command(async () => {
      const root = await this.pickFolder("Open Project");
      if (root !== null) await this.openNow(root, null);
    });
  }

  /** Leaves the project, back to the start screen. */
  close(): Promise<void> {
    return this.command(async () => {
      if (!this.state.project || !(await this.leave())) return;
      this.set({ project: null, open: new Set(), selected: null, naming: null });
      await this.loadRecent();
    });
  }

  /** Makes a project on disk, for `open` to open. Throws a `FileError`. */
  create(parent: string, name: string, manuscript: string): Promise<{ root: string; first: string | null }> {
    return this.backend.create(parent, name, manuscript.trim() || null);
  }

  /** Asks for a folder with the system's dialog. */
  async pickFolder(title: string, start?: string): Promise<string | null> {
    this.set({ picking: true });
    try {
      return await this.backend.pickFolder(title, start);
    } finally {
      this.set({ picking: false });
    }
  }

  likelyFolder(): Promise<string | null> {
    return this.backend.likelyFolder();
  }

  /** Takes a project off the list. Its files stay. */
  async forget(root: string): Promise<void> {
    try {
      await this.backend.forget(root);
    } catch (error) {
      this.set({ message: reason(error) });
    }
    await this.loadRecent();
  }

  /** Keeps the tabs and folders now, before Lexi closes. */
  async keep(): Promise<void> {
    clearTimeout(this.timer);
    const { project } = this.state;
    if (project) await this.keepSession(project, this.session());
  }

  private async openNow(root: string, first: string | null): Promise<void> {
    let opened;
    try {
      opened = await this.backend.open(root);
    } catch (error) {
      this.set({ message: openingFailed(root, error) });
      return;
    }
    const { project } = opened;
    if (project.root === this.state.project?.root) this.set({ project });
    else {
      if (!(await this.leave())) return;
      const session = readSession(opened.session, project.root);
      this.set({
        project,
        open: new Set(session?.folders ?? foldersOpenAtFirst(project.items)),
        selected: null,
        naming: null,
      });
      if (session) await this.tabs.restore(session);
    }
    if (first !== null) await this.tabs.openNamed(fullPath(project.root, first));
  }

  /** Closes the tabs and keeps how the project was left. False if the user cancelled. */
  private async leave(): Promise<boolean> {
    const { project } = this.state;
    let session: Session | undefined;
    const closed = await this.tabs.closeAll(() => {
      session = this.session();
      // The tabs that go now were open.
      clearTimeout(this.timer);
      this.shownPath = null;
      this.tabsKey = "";
      this.state = { ...this.state, project: null };
    });
    if (closed && project && session) await this.keepSession(project, session);
    return closed;
  }

  private async loadRecent(): Promise<void> {
    try {
      const recent = await this.backend.recent();
      this.set({ recent });
      // Not waited for: a network drive that is away takes long to say so.
      for (const { root } of recent) void this.lookFor(root);
    } catch (error) {
      console.error("lexi: the recent projects could not be read", error);
    }
  }

  private async lookFor(root: string): Promise<void> {
    const there = await this.backend.isThere(root).catch(() => false);
    if (there !== this.state.gone.has(root)) return;
    const gone = new Set(this.state.gone);
    if (there) gone.delete(root);
    else gone.add(root);
    this.set({ gone });
  }

  // The tree

  toggle(path: string): void {
    const open = new Set(this.state.open);
    if (!open.delete(path)) open.add(path);
    const { naming } = this.state;
    const folder = naming?.place.folder ?? "";
    // The field would go on waiting for a name where nobody sees it.
    const hides = naming && !open.has(path) && (folder === path || folder.startsWith(`${path}/`));
    this.set({ open, ...(hides && { naming: null }) });
    this.keepSoon();
  }

  select(path: string): void {
    this.set({ selected: path });
  }

  /** Shows a file of the tree, in the temporary tab unless it is to stay. */
  openItem(item: ProjectItem, stays: boolean): Promise<void> {
    this.select(item.path);
    this.dismissMessage();
    const { project } = this.state;
    if (!project || !canOpen(item)) return Promise.resolve();
    const path = fullPath(project.root, item.path);
    // The second click of a double click comes while the first one still reads the file.
    this.opening = this.opening.then(() => this.tabs.openNamed(path, !stays));
    return this.opening;
  }

  /** Reads the tree again. */
  async refresh(): Promise<void> {
    const { project } = this.state;
    if (!project) return;
    try {
      const read = await this.backend.read(project.root);
      if (this.state.project?.root === project.root) this.set({ project: read });
    } catch (error) {
      this.set({ message: `The project could not be read again: ${reason(error)}` });
    }
  }

  /** To call with every state of the tabs. */
  tabsChanged({ tabs, active }: TabsState): void {
    const { project } = this.state;
    if (!project) return;
    const path = active?.file.path ?? null;
    if (path !== this.shownPath) {
      this.shownPath = path;
      const place = path === null ? null : placeIn(project.root, path);
      if (place !== null) {
        this.reveal(place);
        // Saved under a new name, or made by another program.
        if (!findItem(project.items, place)) void this.refresh();
      }
    }
    const key = JSON.stringify([active?.id, tabs.map((t) => [t.file.path, t.temporary])]);
    if (key !== this.tabsKey) {
      this.tabsKey = key;
      this.keepSoon();
    }
  }

  private reveal(path: string): void {
    this.set({ selected: path, open: this.withOpen(foldersAbove(path)) });
  }

  private withOpen(folders: readonly string[]): ReadonlySet<string> {
    const { open } = this.state;
    return folders.every((f) => open.has(f)) ? open : new Set([...open, ...folders]);
  }

  // A new file

  /** Asks in the tree for the name of a new file. Without a project it makes an untitled text. */
  async newFile(): Promise<void> {
    const { project, naming, selected } = this.state;
    if (!project) {
      this.set({ message: null });
      return this.tabs.newFile();
    }
    if (this.busy) return;
    const place = naming?.place ?? placeForNew(project.items, selected);
    if (!place) {
      this.set({ message: "There is no manuscript to put a new file in. Select a folder in the project first." });
      return;
    }
    this.set({
      naming: { place, error: naming?.error ?? null, asked: (naming?.asked ?? 0) + 1 },
      open: this.withOpen([...foldersAbove(place.folder), place.folder]),
      message: null,
    });
  }

  cancelNaming(): void {
    this.set({ naming: null });
  }

  /** Makes the file and opens it. A blank name makes none. */
  finishNaming(name: string): Promise<void> {
    return this.command(async () => {
      const { project, naming } = this.state;
      if (!project || !naming) return;
      if (name.trim() === "") {
        this.set({ naming: null });
        return;
      }
      try {
        const made = await this.backend.createFile(project.root, naming.place, name.trim());
        this.set({
          naming: null,
          message: made.unordered
            ? "The file was made, but its place could not be kept: the folder's folder.yaml cannot be changed."
            : null,
        });
        await this.refresh();
        await this.tabs.openNamed(fullPath(project.root, made.path));
      } catch (error) {
        const exists = error instanceof FileError && error.kind === "exists";
        const why = exists ? "There is something with this name already." : reason(error);
        this.set({ naming: { ...naming, error: why } });
      }
    });
  }

  /** To call when the user goes on with something else, too. */
  dismissMessage(): void {
    this.set({ message: null });
  }

  // Keeping how it was left

  private session(): Session {
    return { ...this.tabs.records(), folders: [...this.state.open] };
  }

  private keepSoon(): void {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => void this.keep(), KEEP_AFTER_MS);
  }

  private async keepSession(project: ProjectData, session: Session): Promise<void> {
    try {
      await this.backend.leave(project.root, storedSession(session, project.root));
    } catch (error) {
      console.error("lexi: the open tabs could not be kept", error);
    }
  }

  private async command(run: () => Promise<void>): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    try {
      this.set({ message: null });
      await run();
    } catch (error) {
      this.set({ message: reason(error) });
    } finally {
      this.busy = false;
    }
  }

  private set(change: Partial<ProjectsState>): void {
    const keys = Object.keys(change) as Array<keyof ProjectsState>;
    if (keys.every((key) => this.state[key] === change[key])) return;
    this.state = { ...this.state, ...change };
    this.onState(this.state);
  }
}
