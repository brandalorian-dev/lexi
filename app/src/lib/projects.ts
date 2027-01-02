// The open project (M3_PLAN sections 3.4 and 3.5): creating, opening and leaving one, its
// tree with the open folders and the selected items, making, renaming, archiving, restoring
// and deleting what is in it, and what is kept for the next time. Its files open in tabs
// (tabs.ts).
//
// Nothing here knows Tauri, Svelte or the engine, so the rules are tested without them
// (projects.test.ts).

import { hasAbout, isCardOf, openSections, showsInside, type AboutChange, type Sections } from "./cards";
import { fileName, FileError, reason, type Along, type Ask, type FileErrorKind, type LinkChanges } from "./files";
import {
  canOpen,
  chosenItems,
  deleteQuestion,
  destinations,
  findItem,
  foldersAbove,
  foldersOpenAtFirst,
  isIn,
  keepItems,
  filesIn,
  fullPath,
  nameItems,
  neighbourOf,
  noticeOf,
  NOTHING,
  parentOf,
  placeAfter,
  placeForNew,
  placeIn,
  possible,
  rowsOf,
  selecting,
  unfinishedNotice,
  selectionIn,
  stepTo,
  type CompendiumChange,
  type Destination,
  type Done,
  type LinksLeft,
  type MoveTo,
  type NewPlace,
  type Possible,
  type ProjectData,
  type ProjectItem,
  type ProjectStyle,
  type Row,
  type Selecting,
  type Selection,
  type StyleChanges,
} from "./project";
import type { CardData, LinkLook } from "./card";
import type { KeywordData, MentionLook } from "./keywords";
import { sameBond, type Bond, type EntryType, type FoundEntry, type LinkChange, type LinkTarget, type Lookup } from "./details";
import type { HeaderLink } from "./engine";
import type { MomentChange, MomentUse } from "./moments";
import { rowsOf as nameRowsOf, type NameEntry, type NameRow, type NewNameKind } from "./names";
import {
  contextOf,
  corrected,
  hasLinks,
  holdersOf,
  isChanged,
  keptNames,
  keptRank,
  leadText,
  renaming,
  rowsAfterFile,
  withFile,
  withOwnName,
  wordPairs,
  type AskNames,
  type EntryAction,
  type EntryChange,
  type LinkedEntry,
  type LinksInto,
  type NameAnswer,
  type NameChoice,
  type NameQuestion,
  type RankChange,
  type Renaming,
} from "./renaming";
import { readSession, storedSession, type Session, type StoredSession, type TabRecords } from "./session";
import type { Relocated, TabsState } from "./tabs";

export interface RecentProject {
  readonly root: string;
  readonly name: string;
}

/** The disk, the records and the folder dialog. Operations throw `FileError`. */
export interface ProjectBackend {
  /** Opens the project in a folder, or the one the folder is in. No other Lexi can until `release`. */
  /** `unlinked`: files in which links could not follow after Lexi was stopped. */
  open(root: string): Promise<{ project: ProjectData; session: unknown; unlinked: readonly string[] }>;
  release(root: string): Promise<void>;
  read(root: string): Promise<ProjectData>;
  /** Tells of changes in that folder from now on (`Projects.diskChanged`), or of none any more. */
  watch(root: string | null): Promise<void>;
  /** Returns the project's folder and the place of its first file. */
  create(parent: string, name: string, manuscript: string | null): Promise<{ root: string; first: string | null }>;
  // Operations on what is in the project. Paths are places in it. Where links follow, `names`
  // are what links in open documents name.
  createFile(root: string, place: NewPlace, name: string, names: readonly string[]): Promise<Done>;
  createFolder(root: string, place: NewPlace, name: string): Promise<Done>;
  rename(root: string, path: string, name: string, names: readonly string[]): Promise<Done>;
  move(root: string, paths: readonly string[], to: MoveTo, names: readonly string[]): Promise<Done>;
  /** Puts what is in a folder in the order of the names. */
  sort(root: string, folder: string): Promise<Done>;
  /** Changes the style that the files follow. Returns all of it. */
  setStyle(root: string, changes: StyleChanges): Promise<ProjectStyle>;
  /** Undoes the last operation. `undo` came with it. */
  undo(root: string, undo: unknown, names: readonly string[]): Promise<Done>;
  archive(root: string, paths: readonly string[], names: readonly string[]): Promise<Done>;
  restore(root: string, paths: readonly string[], names: readonly string[]): Promise<Done>;
  /** Lets links follow the files that other programs have renamed or moved (`linksLeft`). */
  catchUp(root: string, names: readonly string[]): Promise<Done>;
  /**
   * What the index knows about a file, and where links with these targets lead. Null if the
   * project is not open.
   */
  lookUp(root: string, path: string, targets: readonly string[]): Promise<Lookup | null>;
  /** The entries of the Compendium that fit what was typed, the best first. */
  /** Those of these types, or of all if there are none. */
  findEntries(root: string, query: string, types: readonly EntryType[]): Promise<FoundEntry[]>;
  /** The files for a link in the text that fit what was typed, entries first. All fit an empty text. */
  findFiles(root: string, query: string): Promise<FoundEntry[]>;
  /** Where links with these targets lead. Null if the project is not open. */
  whereLinksLead(root: string, targets: readonly string[]): Promise<LinkTarget[] | null>;
  lookAtLink(root: string, target: string): Promise<LinkLook | null>;
  /** What files say about themselves, without those that are not there. */
  readCards(root: string, paths: readonly string[]): Promise<CardData[]>;
  /** The words that lead to entries. Null if the project is not open. */
  readKeywords(root: string): Promise<KeywordData | null>;
  /** What the text of a file mentions, and which files mention it. */
  lookAtMentions(root: string, path: string): Promise<MentionLook | null>;
  /** What to write in a link to a file, or null if no link can lead there. */
  linkTargetFor(root: string, path: string): Promise<string | null>;
  /**
   * Changes the links of one kind and time to the file `to`, in the header of a file that is not
   * open.
   */
  changeLinks(root: string, path: string, to: string, bond: Bond, change: LinkChange): Promise<Done>;
  /** What has each of the moments. */
  lookAtMoments(root: string): Promise<MomentUse[]>;
  changeMoments(root: string, change: MomentChange): Promise<Done>;
  /** Lets a folder, or a file that is not open, take place at a moment, or at none. */
  setMoment(root: string, path: string, moment: string | null): Promise<Done>;
  /** Changes the abstract or the tags of a folder, or of a file that is not open. */
  changeAbout(root: string, path: string, change: AboutChange): Promise<Done>;
  /** Adds a kind of name for entries of the type of the one at `path`. */
  addNameKind(root: string, path: string, kind: NewNameKind): Promise<void>;
  lookAtCompendiumName(root: string, name: string): Promise<CompendiumChange>;
  /** Gives the Compendium of the project another name, and its folder too. */
  renameCompendium(root: string, name: string, names: readonly string[]): Promise<Done>;
  /** Adds a kind of relationship to those of the project, with its name for the other side. */
  addRelationship(root: string, name: string, other: string | null): Promise<void>;
  /** An entry of the Compendium with the links to it; null if the file is none. */
  lookAtEntry(root: string, path: string): Promise<LinkedEntry | null>;
  /** The characters that are or were members of an organization or of its parts. */
  lookAtMembers(root: string, organization: string): Promise<LinkedEntry[]>;
  /** The links to the entries among these items from everything else. */
  lookAtLinksInto(root: string, paths: readonly string[]): Promise<LinksInto>;
  /** How often these names stand in the texts without a link. */
  countMentions(root: string, names: readonly string[]): Promise<number>;
  /**
   * Changes names of entries and the links to them along with what happens to the files. What
   * is archived or deleted so loses the links from outside.
   */
  changeEntries(root: string, action: EntryAction, changes: readonly EntryChange[], names: readonly string[]): Promise<Done>;
  /** Puts them in the system's recycle bin. */
  remove(root: string, paths: readonly string[]): Promise<Done>;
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

/** What is needed from an open document to change its links. */
export interface LinkedDocument {
  readonly metadata: { readonly links: readonly HeaderLink[]; readonly names: readonly NameEntry[] } | null;
  /**
   * Changes those of one kind and time that say one of `targets`. Returns why that was not
   * possible, if so.
   */
  changeLinks(targets: readonly string[], bond: Bond, change: LinkChange): string | null;
  /** Lets it take place at one of the moments of the project, or at none. */
  setMoment(moment: string | null, moments: readonly string[]): string | null;
  /** Changes its abstract or its tags. */
  setAbout(change: AboutChange): string | null;
}

/** What is needed from the tabs. */
export interface ProjectTabs {
  newFile(): Promise<void>;
  openNamed(path: string, temporary?: boolean, across?: boolean): Promise<void>;
  openBeside(path: string): Promise<void>;
  /** Shows the cards of a folder, by its path on disk. `isInside`: in place of those that show. */
  showCards(folder: string, isInside?: boolean): Promise<void>;
  /** What is still being typed counts now. */
  endInput(): Promise<void>;
  /** Waits until no command of the tabs runs. */
  whenFree(): Promise<void>;
  restore(records: TabRecords): Promise<void>;
  records(): TabRecords;
  closeAll(before: () => void): Promise<boolean>;
  relocate(
    paths: readonly string[],
    root: string,
    run: (names: string[]) => Promise<Relocated>,
    settled: () => void,
    changed?: readonly string[],
    endsInput?: boolean,
  ): Promise<boolean>;
  /** Saves the open files in a folder that can be saved without asking. */
  saveIn(root: string): Promise<void>;
  look(appeared: readonly string[]): Promise<void>;
  /** Changes the document of a file and saves it. False if the file is not open. */
  changeDocument(
    path: string,
    change: (document: LinkedDocument) => Promise<string | null>,
  ): Promise<string | null | false>;
}

/** A name is being typed: of a new file or folder, or another one for an item. */
export interface Naming {
  readonly what: "file" | "folder" | ProjectItem;
  /** Where the new one goes, or the item is. */
  readonly place: NewPlace;
  /** Where the field for it is: in the tree, or on the cards. */
  readonly at: "tree" | "cards";
  readonly error: string | null;
  /** Goes up each time the user asks for it, so that the field takes the focus. */
  readonly asked: number;
}

/** The last operation, which can be undone. */
export interface LastOperation {
  /** What was done, for the user. */
  readonly text: string;
  /** Where the items are that it was about. */
  readonly paths: readonly string[];
  /** The files whose links or words it changed. Undoing changes them again. */
  readonly written: readonly string[];
  /** What the backend needs to undo it. */
  readonly undo: unknown;
}

export interface ProjectsState {
  readonly project: ProjectData | null;
  /** The places of the folders that are open in the tree. */
  readonly open: ReadonlySet<string>;
  readonly selection: Selection;
  /** The folder whose cards show in the half of the window that is used, if cards do. */
  readonly cards: string | null;
  /** Whether cards show everything below their folder, and which sections are closed then. */
  readonly sections: Sections;
  /** The user goes on in those cards, not in the tree: the commands are about the cards. */
  readonly inCards: boolean;
  /** The item whose abstract is being written on its card. */
  readonly writing: { readonly path: string } | null;
  /** Goes up when the tree, or the cards, are to take the focus, at the current item. */
  readonly focus: number;
  readonly naming: Naming | null;
  /** The last operation, until the next one. */
  readonly last: LastOperation | null;
  /** Links to files that another program has renamed or moved, until the user has decided about them. */
  readonly left: LinkChanges;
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
  selection: NOTHING,
  cards: null,
  sections: { whole: false, closed: new Set() },
  inCards: false,
  writing: null,
  focus: 0,
  naming: null,
  last: null,
  left: [],
  recent: [],
  gone: new Set(),
  picking: false,
  message: null,
};

/** How long after a change the open tabs and folders are kept, for when Lexi crashes. */
export const KEEP_AFTER_MS = 1_000;

/**
 * A program that moves a file can make the new one a while before the old one goes. For so
 * long a file counts as new.
 */
export const NEW_FOR_MS = 10_000;

/** So often, and so long after each other, what is written on a card is tried while a tab closes. */
const ABOUT_TRIES = 20;
const ABOUT_AGAIN_MS = 100;

const UNREADABLE = "The project could not be read again";

/** What the operations are called when they fail. */
type Verb = "moved" | "archived" | "restored" | "deleted";

const NOTHING_DONE: Done = { moved: [], failed: null, unordered: [], untitled: [], unrecorded: false, unlinked: [], unrenamed: [], moments: null, momentsIn: null, links: [], work: null, written: [], stayed: [], undo: null };

/** An operation on the items at `paths`. `names` are what links in open documents name. */
type Run = (root: string, paths: string[], names: readonly string[]) => Promise<Done>;

/** What an operation is called afterwards. */
type Said = (done: Done, project: ProjectData) => string;

function errorOf({ kind, message }: { kind: string; message: string }): FileError {
  return new FileError(kind as FileErrorKind, message);
}

/** A sentence from a reason, which may end in a period or not. */
/** What a change of the moments has done. */
function momentText(change: MomentChange): string {
  if ("add" in change) return `Added the moment ${change.add.trim()}`;
  if ("move" in change) return `Moved the moment ${change.move[0]}`;
  if ("rename" in change) return `Renamed the moment ${change.rename[0]} to ${change.rename[1].trim()}`;
  const [name, instead] = change.remove;
  return instead === null ? `Removed the moment ${name}` : `Put the moment ${instead} in the place of ${name}`;
}

function because(what: string, error: unknown): string {
  return `${what}: ${reason(error).replace(/\.$/, "")}.`;
}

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
    case "inUse":
      return `${name} is open in another window of Lexi. Go on there, or close it there first.`;
    default:
      return `${name} could not be opened: ${reason(error)}`;
  }
}

/** What an operation has done to a file by its full path, besides moving it and changing where links lead. */
function alongOf(done: Done, root: string): (path: string) => Along | null {
  const { work, written, stayed } = done;
  if (!work && stayed.length === 0) return () => null;
  const versions = new Map(written);
  return (path) => {
    const place = placeIn(root, path);
    if (place === null) return null;
    // The versions are those of the files where they are now.
    const now = placeAfter(done, place);
    const stays = now !== null && stayed.includes(now);
    if (!work) return stays ? { rework: null, hasHeader: false, written: null, stays } : null;
    const isWithin = work.within.some((folder) => isIn(place, folder));
    const hasHeader = work.headers.includes(place);
    return { rework: isWithin ? null : work, hasHeader, written: (now !== null && versions.get(now)) || null, stays };
  };
}

/** What came of asking what is to happen when a name or a rank changes. */
export type NameOutcome =
  /** There was nothing to ask: it can be changed like anything else. */
  | "unasked"
  | "done"
  | "cancelled"
  /** The old name is to be kept until this moment, and nothing has been changed. */
  | { readonly until: string }
  | { readonly error: string };

const CHOICES: Readonly<Record<NameChoice, { label: string; about: string }>> = {
  correct: { label: "Correct it everywhere", about: "Linked words get the new name" },
  keep: { label: "Keep the old name too", about: "The texts stay as they are, and the entry remembers the old name" },
  remove: { label: "Remove the links", about: "The words stay as plain text" },
  new: { label: "Make a new entry", about: "This one stays as it is, with all its links" },
  leave: { label: "Leave the characters", about: "They keep the rank as it was" },
};

const choicesOf = (...ids: NameChoice[]): NameQuestion["choices"] => ids.map((id) => ({ id, ...CHOICES[id] }));

/** Those of the items that an operation got to. */
function movedOf(items: readonly ProjectItem[], { moved }: Done): ProjectItem[] {
  return items.filter((i) => moved.some(([from]) => from === i.path));
}

export class Projects {
  private state = NO_PROJECTS;
  /** A command is running. Others are ignored, or wait for `free`. */
  private busy = false;
  private free: Promise<void> = Promise.resolve();
  private timer: ReturnType<typeof setTimeout> | undefined;
  /** What the tabs were when they were looked at last. */
  private shownPath: string | null = null;
  private tabsKey = "";
  /** An operation is running: the tabs follow it, and the tree does not follow the tabs. */
  private changing = false;
  /** The files clicked in the tree and the operations on it, one after the other. */
  private opening: Promise<void> = Promise.resolve();
  /** Where the clicked files are that wait in it; null if one is gone. */
  private readonly waiting = new Set<{ place: string | null }>();
  /** Goes up when the user selects something, which nothing may change that began before. */
  private selects = 0;
  /** A menu about the selected items is open. */
  private held = false;
  /** How often the tree was read, and which of these it shows: a slow one must not replace a later one. */
  private reads = 0;
  private shownRead = 0;
  /** The full paths of the files that other programs have made, and when. */
  private readonly appeared = new Map<string, number>();
  /** The disk is being looked at. */
  private looking = false;
  /** That is to be done again. */
  private lookAfter = false;
  private watching: Promise<void> = Promise.resolve();
  /** How many watchers have not started yet. */
  private starting = 0;
  /** The watcher did not start, or the folder was away, which ends it. */
  private unwatched = false;
  /** Another Lexi has the project that was to be opened last. */
  private isInUse = false;
  /** The selection before items in it went away, and what was left of it. */
  private vanished: { before: Selection; left: Selection } | null = null;
  private shownTab: number | null = null;
  /** What was written last on a card or beside it. */
  private writingAbout: Promise<unknown> = Promise.resolve();
  /** The last change of each abstract and of all tags of an item, until it is made. */
  private readonly unsettled = new Map<string, Promise<string | null>>();
  /** Those changes with the place of their item, which an operation before them can move. */
  private readonly abouts = new Set<{ path: string }>();
  /** The abstracts that could not be saved and are still in their fields, by the item. */
  private failed: ReadonlyMap<string, AboutChange> = new Map();
  /** The last operation: a field can still name an item by its place before. */
  private lastDone: Done = NOTHING_DONE;
  /** What has been typed for a name on the cards, until it counts. */
  private typedName: string | null = null;
  private isLeaving = false;
  /** The cards of a folder that show, which can be fewer than there are. */
  private visible: { readonly folder: string; readonly paths: ReadonlySet<string>; readonly around: ReadonlySet<string> } | null = null;
  /** Changes of the project's style, one after the other. */
  private styling: Promise<unknown> = Promise.resolve();

  constructor(
    private readonly tabs: ProjectTabs,
    private readonly backend: ProjectBackend,
    private readonly ask: Ask,
    private readonly onState: (state: ProjectsState) => void,
    private readonly askNames: AskNames,
  ) {}

  destroy(): void {
    clearTimeout(this.timer);
  }

  // Opening and leaving

  /** Opens what was named at start, if anything was. */
  async start(named: { project: string | null; file: string | null }): Promise<void> {
    if (named.project !== null) await this.open(named.project);
    // The file of a project that another Lexi has open: both would write it.
    if (named.file !== null && !this.isInUse) await this.tabs.openNamed(named.file);
    await this.loadRecent();
  }

  /** Opens a project in place of what is open. `first` is a file in it to show. */
  async open(root: string, first: string | null = null): Promise<void> {
    if (!(await this.mayLeave())) return;
    await this.command(() => this.openNow(root, first));
  }

  /** Asks for the folder. */
  async pick(): Promise<void> {
    if (!(await this.mayLeave())) return;
    await this.command(async () => {
      const root = await this.pickFolder("Open Project");
      if (root !== null) await this.openNow(root, null);
    });
  }

  /** Leaves the project, back to the start screen. */
  async close(): Promise<void> {
    if (!(await this.mayLeave())) return;
    await this.command(async () => {
      if (!this.state.project || !(await this.leave())) return;
      this.set({ project: null, open: new Set(), selection: NOTHING, cards: null, inCards: false, writing: null, naming: null, last: null, left: [] });
      this.watch(null);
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
    await this.styling;
    const { project } = this.state;
    if (project) await this.keepSession(project, this.session());
  }

  private async openNow(root: string, first: string | null): Promise<void> {
    let opened;
    this.isInUse = false;
    try {
      opened = await this.backend.open(root);
    } catch (error) {
      this.isInUse = error instanceof FileError && error.kind === "inUse";
      this.set({ message: openingFailed(root, error) });
      return;
    }
    const { project } = opened;
    this.shownRead = ++this.reads;
    if (project.root === this.state.project?.root) this.set({ project });
    else {
      if (!(await this.leave())) {
        await this.release(project.root);
        return;
      }
      const session = readSession(opened.session, project.root);
      this.set({
        project,
        open: new Set(session?.folders ?? foldersOpenAtFirst(project.items)),
        selection: NOTHING,
        cards: null,
        sections: { whole: session?.whole ?? false, closed: new Set(session?.closed) },
        inCards: false,
        writing: null,
        naming: null,
        last: null,
        left: [],
      });
      this.appeared.clear();
      if (session) await this.tabs.restore(session);
      const { unlinked } = opened;
      if (unlinked.length > 0) this.set({ message: unfinishedNotice(unlinked, project.items) });
    }
    this.watch(project.root);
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
      this.shownTab = null;
      this.tabsKey = "";
      this.state = { ...this.state, project: null };
    });
    if (closed) [this.failed, this.lastDone, this.typedName] = [new Map(), NOTHING_DONE, null];
    if (closed && project && session) {
      await this.styling;
      await this.keepSession(project, session);
      await this.release(project.root);
    }
    return closed;
  }

  private async release(root: string): Promise<void> {
    await this.backend.release(root).catch((error: unknown) => console.error("lexi: the project is still locked", error));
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

  // The style

  /** Changes the style that the files follow. Returns why it could not, if so. */
  setStyle(changes: StyleChanges): Promise<string | null> {
    const root = this.state.project?.root;
    const change = this.styling.then(async () => {
      if (root === undefined) return null;
      try {
        const style = await this.backend.setStyle(root, changes);
        const { project } = this.state;
        if (project?.root === root) {
          this.set({ project: { ...project, style } });
          // One that began before may still have the old style.
          this.shownRead = ++this.reads;
          void this.refresh();
        }
        return null;
      } catch (error) {
        return because("The style of the project could not be changed", error);
      }
    });
    this.styling = change;
    return change;
  }

  // The tree

  toggle(path: string): void {
    const open = new Set(this.state.open);
    if (!open.delete(path)) open.add(path);
    const { naming } = this.state;
    const folder = naming?.place.folder ?? "";
    // The field would go on waiting for a name where nobody sees it.
    const hides = naming && !open.has(path) && (folder === path || folder.startsWith(`${path}/`));
    // What no longer shows is not selected either. The keys go on from the folder.
    const { selection } = this.state;
    const left = selectionIn(selection, this.rows(this.state.project, open));
    const current = left.current ?? (selection.current === null ? null : path);
    this.set({
      open,
      ...(!open.has(path) && { selection: { ...left, current } }),
      ...(hides && { naming: null }),
    });
    this.keepSoon();
  }

  select(path: string, how: Selecting = "alone"): void {
    this.selects++;
    this.set({ selection: selecting(this.state.selection, how, path, this.rows()) });
  }

  /** While a menu about the selected items is open, nothing else gets selected. */
  holdSelection(held: boolean): void {
    this.held = held;
  }

  private rows(project = this.state.project, open = this.state.open): Row[] {
    return project ? rowsOf(project.items, open) : [];
  }

  private get chosen(): ProjectItem[] {
    const chosen = chosenItems(this.rows(), this.state.selection);
    // Only what the user sees there.
    return this.cards === null ? chosen : chosen.filter((i) => this.isCard(i.path));
  }

  /** The folder whose cards the user goes on in, or null for the tree. */
  private get cards(): string | null {
    return this.state.inCards ? this.state.cards : null;
  }

  /** The rows among which the user goes on: those of the tree, or one for each card. */
  private get around(): Row[] {
    const { project } = this.state;
    if (this.cards === null || !project) return this.rows();
    const items = findItem(project.items, this.cards)?.items ?? [];
    const rows = rowsOf(items, openSections(items, this.state.sections));
    const { visible } = this;
    return visible?.folder === this.cards ? rows.filter((r) => r.item && visible.paths.has(r.item.path)) : rows;
  }

  /** What can be done with the selected items now. */
  get possible(): Possible {
    return possible(this.state.project?.items ?? [], this.chosen);
  }

  // Cards (cards.ts)

  /** To call when the user goes on in the cards, or in the tree. */
  goOnIn(place: "tree" | "cards"): void {
    this.set({ inCards: place === "cards" });
  }

  /** Whether an item has a card among those that show in the half that is used. */
  private isCard(path: string): boolean {
    const { cards, sections } = this.state;
    return cards !== null && isCardOf(cards, path, sections);
  }

  /** Lets cards show everything below their folder, or only what is right in it. */
  showWhole(whole: boolean): void {
    const { cards, sections, selection } = this.state;
    if (sections.whole === whole) return;
    this.leaveCardFields();
    this.set({ sections: { ...sections, whole } });
    this.keepSoon();
    const { current } = selection;
    if (cards === null || !current?.startsWith(`${cards}/`) || this.isCard(current)) return;
    // The card of the folder that has it.
    this.select(`${cards}/${current.slice(cards.length + 1).split("/")[0]}`);
  }

  /** Closes the section of a folder among the cards, or opens it. */
  toggleSection(path: string): void {
    const { sections, selection, naming, writing } = this.state;
    const closed = new Set(sections.closed);
    const isInside = (p: string | null): boolean => p !== null && p !== path && isIn(p, path);
    if (!closed.delete(path)) {
      closed.add(path);
      // The fields would go on where nobody sees them.
      if ((naming?.at === "cards" && isIn(naming.place.folder, path)) || isInside(writing?.path ?? null)) this.leaveCardFields();
      const left = [...selection.items].filter((p) => !isInside(p));
      const goOn = (p: string | null): string | null => (isInside(p) ? path : p);
      const items = left.length === 0 && selection.items.size > 0 ? [path] : left;
      if (left.length < selection.items.size || isInside(selection.current)) {
        this.set({ selection: { items: new Set(items), current: goOn(selection.current), anchor: goOn(selection.anchor) } });
      }
    }
    this.set({ sections: { ...sections, closed } });
    this.keepSoon();
  }

  /** The sections with these folders open. */
  private withSections(folders: readonly string[]): Sections {
    const { sections } = this.state;
    if (!folders.some((f) => sections.closed.has(f))) return sections;
    return { ...sections, closed: new Set([...sections.closed].filter((f) => !folders.includes(f))) };
  }

  /** Selects cards, among those of their folder. */
  selectCard(path: string, how: Selecting = "alone"): void {
    this.selects++;
    this.set({ inCards: true });
    const { around, visible } = this;
    const old = selectionIn(this.state.selection, around);
    // A range leaves out the headings that show only for a card below them: with them it would
    // take the cards of their sections that do not show.
    const isMeant = (p: string): boolean => p === path || p === old.anchor || visible?.folder !== this.cards || !visible.around.has(p);
    const selection = selecting(old, how, path, around.filter((r) => r.item && isMeant(r.item.path)));
    // What does not show in the tree cannot be selected.
    this.set({ open: this.withOpen([path, ...selection.items].flatMap(foldersAbove)), selection });
  }

  /** Only these cards of a folder show. No other one stays selected. `around`: headings that show only for a card below them. */
  hideCards(folder: string, shown: ReadonlySet<string>, around: ReadonlySet<string> = new Set()): void {
    this.visible = { folder, paths: shown, around };
    const { selection } = this.state;
    const isLeft = (path: string): boolean => !isCardOf(folder, path, this.state.sections) || shown.has(path);
    const kept = (path: string | null): string | null => (path !== null && isLeft(path) ? path : null);
    const [current, anchor] = [kept(selection.current), kept(selection.anchor)];
    const items = new Set([...selection.items].filter(isLeft));
    if (items.size < selection.items.size || current !== selection.current || anchor !== selection.anchor) {
      this.set({ selection: { items, current, anchor } });
    }
  }

  /** What `showCards` shows: a folder, or from the cards the text of the selected one. */
  private get shows(): ProjectItem | null {
    const { chosen } = this;
    const [item] = chosen;
    if (!item || chosen.length !== 1) return null;
    if (item.kind === "folder" || this.cards !== null) return item.kind === "folder" || canOpen(item) ? item : null;
    return findItem(this.state.project?.items ?? [], parentOf(item.path));
  }

  get canShowCards(): boolean {
    return this.shows !== null;
  }

  /** Shows the cards of the selected folder, or of that of the selected file; on the cards, what the selected one is about. */
  async showCards(): Promise<void> {
    const item = this.shows;
    if (!item) return;
    if (item.kind !== "folder") return this.openItem(item, true);
    const [chosen] = this.chosen;
    const shown = this.cards === null && chosen && chosen !== item ? this.cardsWith(chosen.path) : null;
    if (chosen && shown !== null) this.set({ sections: this.withSections(foldersAbove(chosen.path)) });
    await this.showCardsOf(shown ?? item.path);
  }

  /** The folder nearest to a file whose cards are in a tab and have it in a section: the user goes back to them. */
  private cardsWith(path: string): string | null {
    const { project, sections } = this.state;
    if (!project || !sections.whole) return null;
    const folders = this.tabs.records().tabs.flatMap((t) => (t.view === "cards" ? (placeIn(project.root, t.path) ?? []) : []));
    return folders.filter((f) => isIn(path, f)).sort((a, b) => b.length - a.length)[0] ?? null;
  }

  /** Shows the cards of a folder. From the cards of another one, those take its place. */
  async showCardsOf(folder: string): Promise<void> {
    const { project } = this.state;
    if (!project) return;
    this.dismissMessage();
    const isInside = this.cards !== null;
    this.set({ inCards: true });
    const clicked: { place: string | null } = { place: folder };
    this.waiting.add(clicked);
    // The click can have ended an abstract, which is being saved.
    this.opening = this.opening.then(async () => {
      this.waiting.delete(clicked);
      if (clicked.place === null || this.state.project?.root !== project.root) return;
      await this.tabs.showCards(fullPath(project.root, clicked.place), isInside);
    });
    await this.opening;
  }

  /** The cards of a folder show now. The tree shows it too. */
  private cardsShown(folder: string, isSameTab: boolean): void {
    // The fields on the cards that showed until now are gone.
    this.leaveCardFields();
    const { selection, cards: before } = this.state;
    const open = this.withOpen([...foldersAbove(folder), folder]);
    this.set({ cards: folder, open });
    if (this.held || [...selection.items].some((path) => this.isCard(path))) return;
    // Back from a folder in it, that one's card is selected.
    const from = isSameTab && before?.startsWith(`${folder}/`) ? before.slice(folder.length + 1).split("/")[0] : undefined;
    const inside = from === undefined ? folder : `${folder}/${from}`;
    const path = before !== null && isSameTab && this.isCard(before) ? before : inside;
    this.set({ open: this.withOpen(foldersAbove(path)), selection: selecting(selection, "alone", path, []) });
  }

  /** The cards with the field for a name or an abstract go. What was typed counts. */
  private leaveCardFields(): void {
    const { naming } = this.state;
    const { typedName } = this;
    if (naming?.at !== "cards") {
      this.set({ writing: null });
      return;
    }
    this.typedName = null;
    this.set({ writing: null, naming: null });
    if (typedName !== null) void this.nameLater(naming, typedName);
  }

  /** Finishes a name whose field is gone, as soon as nothing else runs. */
  private async nameLater(naming: Naming, typed: string): Promise<void> {
    const root = this.state.project?.root;
    while (this.busy) await this.free;
    await this.command(async () => {
      await this.tabs.whenFree();
      if (this.state.project?.root === root) await this.finish(naming, typed, true, true);
    });
  }

  /** To call with each change of the name that is typed on a card. */
  typed(name: string): void {
    this.typedName = name;
  }

  get canEditAbstract(): boolean {
    const [item] = this.chosen;
    return this.cards !== null && this.chosen.length === 1 && item !== undefined && hasAbout(item);
  }

  /** Lets the user write the abstract of the selected card on it. */
  editAbstract(): void {
    const [item] = this.chosen;
    if (item && this.canEditAbstract) this.set({ writing: { path: item.path }, naming: null });
  }

  /** `away`: the user went on with something else, which keeps the focus. */
  endAbstract(away: boolean): void {
    if (!this.state.writing) return;
    this.set({ writing: null });
    if (!away) this.focusTree();
  }

  /**
   * Changes the abstract or the tags of a folder or file: of a file that is open in its
   * document. Returns why it could not, if so.
   */
  setAbout(path: string, change: AboutChange): Promise<string | null> {
    const root = this.state.project?.root;
    // Its project was left, and the user was asked before that.
    if (root === undefined) return Promise.resolve(null);
    const isThere = findItem(this.state.project?.items ?? [], path) !== null;
    const about = { path: isThere ? path : (placeAfter(this.lastDone, path) ?? path) };
    this.abouts.add(about);
    // One after the other, so that the last one counts.
    const changing = this.writingAbout.then(() => this.changeAbout(root, about, change));
    this.writingAbout = changing;
    const key = JSON.stringify([about.path, ...Object.keys(change)]);
    this.unsettled.set(key, changing);
    void changing.then((error) => {
      this.abouts.delete(about);
      if (this.unsettled.get(key) !== changing) return;
      this.unsettled.delete(key);
      if (!("summary" in change) || this.state.project?.root !== root) return;
      this.giveUp(about.path);
      if (error !== null) this.failed = new Map([...this.failed, [about.path, change]]);
    });
    return changing;
  }

  /** An abstract that could not be saved is not in its field any more, or is saved. */
  giveUp(path: string): void {
    if (this.failed.has(path)) this.failed = new Map([...this.failed].filter(([p]) => p !== path));
  }

  /** The same, if the field is gone: then only this says so. */
  lost(path: string, message: string): void {
    this.giveUp(path);
    this.giveUp(placeAfter(this.lastDone, path) ?? path);
    this.set({ message });
  }

  /**
   * To call before the project or Lexi is left: what is still being typed about folders and
   * files is taken. If that fails, the user is asked. False if they would rather stay.
   */
  async mayLeave(): Promise<boolean> {
    if (this.isLeaving) return false;
    this.isLeaving = true;
    try {
      await this.tabs.endInput();
      // It may work now.
      for (const [path, change] of this.failed) {
        if (!this.unsettled.has(JSON.stringify([path, "summary"]))) void this.setAbout(path, change);
      }
      const failed = (await Promise.all(this.unsettled.values())).find((error) => error !== null);
      if (failed === undefined) return true;
      const choices = [{ id: "leave", label: "Go On Without It" }] as const;
      return (await this.ask({ title: "Your last change is not saved", text: failed ?? "", choices, careful: true })) === "leave";
    } finally {
      this.isLeaving = false;
    }
  }

  /** `about.path` can become another one until its turn comes. */
  private async changeAbout(root: string, about: { readonly path: string }, change: AboutChange): Promise<string | null> {
    let result: string | null = "Lexi is still busy with something else.";
    for (let tries = 0; tries < ABOUT_TRIES; tries++) {
      while (this.busy) await this.free;
      const { path } = about;
      const { project } = this.state;
      const item = project && findItem(project.items, path);
      if (!project || !item || project.root !== root) return `${fileName(path)} is not there any more, so it was not changed.`;
      let isDone = false;
      await this.command(async () => {
        try {
          const error = item.kind === "folder" ? false : await this.tabs.changeDocument(fullPath(project.root, path), async (d) => d.setAbout(change));
          if (error !== false) [result, isDone] = [error, true];
          else {
            const what = "summary" in change ? "abstract" : "tags";
            const done = await this.change(
              // Nothing in a folder changes.
              item.kind === "folder" ? [] : [path],
              (root) => this.backend.changeAbout(root, path, change),
              () => `Changed the ${what} of ${item.name}`,
              {},
              [],
              false,
            );
            if (done) [result, isDone] = [null, true];
          }
        } catch (error) {
          [result, isDone] = [because(`${item.name} could not be changed`, error), true];
        }
      });
      if (isDone) return result;
      // A tab is just being closed, for example.
      await new Promise((resolve) => setTimeout(resolve, ABOUT_AGAIN_MS));
    }
    return result;
  }

  /** Shows the selected file in the half of the window that is not used now. */
  openAcross(): Promise<void> {
    const [item] = this.chosen;
    return item && this.possible.openAcross ? this.openItem(item, true, true) : Promise.resolve();
  }

  /**
   * Shows a file of the tree, in the temporary tab unless it is to stay. `across`: in the half
   * that is not used now.
   */
  openItem(item: ProjectItem, stays: boolean, across = false): Promise<void> {
    this.select(item.path);
    this.dismissMessage();
    const { project } = this.state;
    if (!project || !canOpen(item)) return Promise.resolve();
    const clicked: { place: string | null } = { place: item.path };
    this.waiting.add(clicked);
    // The second click of a double click comes while the first one still reads the file. An
    // operation that runs before may move the file.
    this.opening = this.opening.then(async () => {
      this.waiting.delete(clicked);
      if (clicked.place === null || this.state.project?.root !== project.root) return;
      await this.tabs.openNamed(fullPath(project.root, clicked.place), !stays, across);
    });
    return this.opening;
  }

  /** Reads the tree again. */
  async refresh(): Promise<void> {
    const { project } = this.state;
    if (!project) return;
    const turn = ++this.reads;
    let read;
    try {
      read = await this.read(project);
    } catch (error) {
      if (this.state.project?.root !== project.root) return;
      this.unwatched = true;
      this.set({ message: `${UNREADABLE}: ${reason(error)}` });
      return;
    }
    const shown = this.state.project;
    if (shown?.root !== project.root || turn < this.shownRead) return;
    if (this.changing) {
      // The operation has its own tree, which the tabs and the selection follow.
      this.lookAfter = true;
      return;
    }
    this.shownRead = turn;
    if (this.state.message?.startsWith(UNREADABLE)) this.set({ message: null });
    if (this.unwatched) this.watch(project.root);
    // Mostly it was Lexi itself that changed something.
    if (JSON.stringify(read) === JSON.stringify(shown)) return;
    this.noteAppeared(NOTHING_DONE, read);
    const { selection: before } = this.state;
    const left = selectionIn(before, this.rows(read));
    const isWhole = left.items.size === before.items.size && left.current === before.current && left.anchor === before.anchor;
    if (!isWhole) this.vanished = { before, left };
    this.set({ project: read, selection: isWhole ? before : left, naming: this.namingAfter(NOTHING_DONE, read) });
  }

  /** Reads the tree again. What is as in the one that shows stays the same object. */
  private async read({ root }: ProjectData): Promise<ProjectData> {
    const read = await this.backend.read(root);
    const shown = this.state.project;
    return shown?.root === root ? { ...read, items: keepItems(shown.items, read.items) } : read;
  }

  /** Notes the files in a new tree that are neither in the shown one nor there because of the operation. */
  private noteAppeared(done: Done, { root, items }: ProjectData): void {
    const known = new Set(filesIn(this.state.project?.items ?? []).map((path) => placeAfter(done, path)));
    for (const path of filesIn(items)) if (!known.has(path)) this.appeared.set(fullPath(root, path), Date.now());
  }

  /**
   * To call when another program may have changed something on disk. The tree is read again,
   * and then the open files are looked at.
   */
  async diskChanged(): Promise<void> {
    this.lookAfter = true;
    if (this.looking) return;
    this.looking = true;
    try {
      while (this.lookAfter && !this.changing) {
        this.lookAfter = false;
        await this.refresh();
        for (const [path, at] of this.appeared) if (Date.now() - at >= NEW_FOR_MS) this.appeared.delete(path);
        await this.tabs.look([...this.appeared.keys()]);
      }
    } finally {
      this.looking = false;
    }
  }

  /**
   * To call when the window gets the focus. The watcher starts afresh too: it stays with the
   * folder that it began with, also when another program has put another one in its place.
   */
  windowFocused(): void {
    const { project } = this.state;
    // On a slow drive the last one may not have started yet.
    if (project && this.starting === 0) this.watch(project.root);
    void this.diskChanged();
  }

  /** One after the other, so that the last one counts. */
  private watch(root: string | null): void {
    const isShown = (): boolean => root !== null && this.state.project?.root === root;
    this.unwatched = false;
    this.starting++;
    this.watching = this.watching
      .then(() => this.backend.watch(root))
      .then(
        () => {
          // Something may have changed since the tree was read.
          if (isShown()) void this.diskChanged();
        },
        (error: unknown) => {
          // Lexi still looks when its window gets the focus, and then tries this again.
          console.error("lexi: the project cannot be watched", error);
          if (isShown()) this.unwatched = true;
        },
      )
      .finally(() => this.starting--);
  }

  /** To call with every state of the tabs. */
  tabsChanged({ tabs, active }: TabsState): void {
    const { project } = this.state;
    if (!project) return;
    const folder = active?.folder ? placeIn(project.root, active.folder) : null;
    // The file of the selected card: the user has selected it, or something else since.
    const path = active?.folder ? null : (active?.file.path ?? null);
    const isSameTab = active?.id === this.shownTab;
    this.shownTab = active?.id ?? null;
    if (folder !== null) {
      if (this.changing) this.set({ cards: folder });
      else if (folder !== this.state.cards || !isSameTab) this.cardsShown(folder, isSameTab);
    } else {
      const { writing } = this.state;
      this.leaveCardFields();
      this.set({ cards: null, inCards: false });
      if (writing) this.keepSoon();
    }
    if (path !== this.shownPath) {
      const old = this.shownPath;
      this.shownPath = path;
      const place = path === null || this.changing ? null : placeIn(project.root, path);
      if (place !== null && old !== null && isSameTab && active?.file.news === "followed") {
        this.selectFollowed(placeIn(project.root, old), place);
      } else if (place !== null) {
        this.reveal(place);
        // Saved under a new name, or made by another program.
        if (!findItem(project.items, place)) void this.refresh();
      }
    }
    const key = JSON.stringify([active?.id, tabs.map((t) => [t.folder ?? t.file.path, t.temporary, t.half, t.view])]);
    if (key !== this.tabsKey) {
      this.tabsKey = key;
      this.keepSoon();
    }
  }

  /**
   * Another program has renamed or moved the shown file. It is selected again if it was;
   * what else the user has selected stays.
   */
  private selectFollowed(old: string | null, path: string): void {
    const { vanished } = this;
    if (old === null || !vanished || vanished.left !== this.state.selection) return;
    const { items, current, anchor } = vanished.before;
    const follow = (p: string | null): string | null => (p === old ? path : p);
    const open = items.has(old) ? this.withOpen(foldersAbove(path)) : this.state.open;
    const before = { items: new Set([...items].map((p) => (p === old ? path : p))), current: follow(current), anchor: follow(anchor) };
    this.vanished = null;
    this.set({ open, selection: selectionIn(before, this.rows(this.state.project, open)) });
  }

  /** Selects what is new, unless its section among the cards was closed meanwhile. */
  private revealMade(path: string, where: Naming["at"]): void {
    if (where === "tree" || this.isCard(path)) this.reveal(path);
  }

  private reveal(path: string): void {
    const { selection: old } = this.state;
    const selection = this.held ? old : selecting(old, "alone", path, []);
    this.set({ selection, open: this.withOpen(foldersAbove(path)) });
  }

  private withOpen(folders: readonly string[]): ReadonlySet<string> {
    const { open } = this.state;
    return folders.every((f) => open.has(f)) ? open : new Set([...open, ...folders]);
  }

  // Names

  /** Asks in the tree for the name of a new file. Without a project it makes an untitled text. */
  async newFile(): Promise<void> {
    if (this.state.project) return this.askNewName("file");
    this.set({ message: null });
    return this.tabs.newFile();
  }

  /** Asks in the tree for the name of a new folder. */
  newFolder(): void {
    this.askNewName("folder");
  }

  private askNewName(what: "file" | "folder"): void {
    const { project, naming, selection } = this.state;
    if (!project || this.busy) return;
    // Asked again while the field is there: only the focus was lost.
    const going = naming?.what === what ? naming : null;
    const place = going?.place ?? this.placeForCard() ?? placeForNew(project.items, this.cards ?? selection.current);
    if (!place) {
      this.set({ message: `There is no manuscript to put a new ${what} in. Select a folder in the project first.` });
      return;
    }
    if (!going) this.typedName = null;
    // The field must show.
    if (this.cards !== null) this.set({ sections: this.withSections([...foldersAbove(place.folder), place.folder]) });
    this.set({
      naming: { what, place, at: going?.at ?? this.fieldAt(place.folder), error: going?.error ?? null, asked: (naming?.asked ?? 0) + 1 },
      writing: null,
      open: this.withOpen([...foldersAbove(place.folder), place.folder]),
      message: null,
    });
  }

  /** Where a new card goes: behind the selected one. Null if the cards do not lead, or the folder has no order. */
  private placeForCard(): NewPlace | null {
    const { project, selection } = this.state;
    const { cards } = this;
    if (cards === null || !project) return null;
    const place = placeForNew(project.items, cards);
    if (place?.folder !== cards) return null;
    const { current } = selection;
    if (current === null || !this.isCard(current)) return { folder: cards, after: null };
    // Into the section whose heading is selected, as in the tree.
    return this.state.sections.whole ? placeForNew(project.items, current) : { folder: cards, after: current };
  }

  /** Whether what is right in a folder has cards in the half that is used. */
  private showsCardsIn(folder: string): boolean {
    const { cards, sections } = this.state;
    return cards !== null && showsInside(cards, folder, sections);
  }

  private fieldAt(folder: string): Naming["at"] {
    return this.cards !== null && this.showsCardsIn(folder) ? "cards" : "tree";
  }

  /** Asks in the tree for another name for the selected item. */
  rename(): void {
    const [item] = this.chosen;
    if (!item || !this.possible.rename || this.busy) return;
    const place = { folder: parentOf(item.path), after: item.path };
    const old = this.state.naming?.what;
    if (typeof old !== "object" || old.path !== item.path) this.typedName = null;
    this.set({ naming: { what: item, place, at: this.fieldAt(place.folder), error: null, asked: (this.state.naming?.asked ?? 0) + 1 }, writing: null, message: null });
  }

  /** `away`: the user went on with something else, which keeps the focus. */
  cancelNaming(away = false): void {
    const { naming } = this.state;
    this.typedName = null;
    this.set({ naming: null });
    if (naming && (naming.what !== "file" || naming.at === "cards") && !away) this.focusTree();
  }

  /**
   * Makes the file or folder, or gives the item its name. A blank name does nothing. What is
   * new gets selected and a file opens, unless the user has selected something else meanwhile.
   */
  finishNaming(typed: string, away = false): Promise<void> {
    return this.command(async () => {
      const { naming } = this.state;
      this.typedName = null;
      if (naming) await this.finish(naming, typed, away);
    });
  }

  /** `isGone`: the field went with its cards. Then the user stays with what they went on with. */
  private async finish(naming: Naming, typed: string, away: boolean, isGone = false): Promise<void> {
    const { project } = this.state;
    if (!project) return;
    const { selects } = this;
    const name = typed.trim();
    const { what, place, at: where } = naming;
    const item = typeof what === "string" ? null : what;
    if (name === "" || name === item?.name) {
      if (!isGone) this.cancelNaming(away);
      return;
    }
    try {
      if (item) await this.renameTo(item, name, away);
      else if (what === "file") {
        const done = await this.change(
          [],
          (root, _, names) => this.backend.createFile(root, place, name, names),
          undefined,
          { naming: null },
        );
        const path = done?.moved[0]?.[1] ?? null;
        if (path === null || isGone || this.selects !== selects) return;
        if (where === "tree") await this.tabs.openNamed(fullPath(project.root, path));
        else {
          // The cards stay.
          this.revealMade(path, where);
          if (!away) this.focusTree();
        }
      } else {
        const path = this.made(await this.backend.createFolder(project.root, place, name));
        // First, or the cards would say that there is no such card to select.
        await this.refresh();
        if (path !== null && !isGone && this.selects === selects) this.revealMade(path, where);
        if (!away && this.selects === selects) this.focusTree();
      }
    } catch (error) {
      const exists = error instanceof FileError && error.kind === "exists";
      if (!exists && !item) await this.refresh();
      const { items } = this.state.project ?? project;
      const at = item?.path ?? place.folder;
      if (at !== "" && !findItem(items, at)) {
        // Another program has removed it, and the field with it.
        const failed = item ? `${item.name} could not be renamed` : `The ${what} could not be made`;
        this.set({ naming: null, message: because(failed, error) });
        if (!away) this.focusTree();
        return;
      }
      const why = exists ? "There is something with this name already." : reason(error);
      if (isGone || (where === "cards" && !this.showsCardsIn(place.folder))) {
        // The user has left those cards, and the field with them.
        this.set({ naming: null, message: `${item ? `${item.name} could not be renamed` : `The ${what} could not be made`}: ${why}` });
        return;
      }
      this.set({ naming: { ...naming, error: why } });
    }
  }

  /** The place of a new item. The field for its name goes. */
  private made(done: Done): string | null {
    const { items } = this.state.project ?? { items: [] };
    this.set({ naming: null, last: null, message: noticeOf(done, items) });
    return done.moved[0]?.[1] ?? null;
  }

  // Operations on the selected items

  private async renameTo(item: ProjectItem, name: string, away: boolean): Promise<void> {
    const entry = item.kind === "text" ? await this.linkedEntry(item.path) : null;
    const done =
      entry && hasLinks(entry.into)
        ? await this.renameLinked(entry, name)
        : await this.renameAlone(item, entry, name);
    // Without it the user cancelled, and the name is still there to go on with.
    const { naming } = this.state;
    if (!done && naming) this.set({ naming: { ...naming, asked: naming.asked + 1 } });
    else if (!away) this.focusTree();
  }

  /** Renames what nothing links to. The names of an entry that say what its file was called follow. */
  private renameAlone(item: ProjectItem, found: LinkedEntry | null, name: string): Promise<Done | null> {
    const said: Said = (done, { items }) => `Renamed ${item.name} to ${findItem(items, done.moved[0]?.[1] ?? "")?.name ?? name}`;
    const then = { naming: null };
    if (found?.readable) {
      const entry = withOwnName(found);
      const rows = rowsAfterFile(nameRowsOf(entry.names), contextOf(entry), name, false);
      if (JSON.stringify(rows) !== JSON.stringify(nameRowsOf(found.names))) {
        return this.changeEntries({ rename: [item.path, name] }, [{ path: item.path, names: rows, links: "keep" }], said, then);
      }
    }
    return this.change([item.path], (root, [path = ""], names) => this.backend.rename(root, path, name, names), said, then);
  }

  // Entries that get another name (M4_PLAN 3.4)

  /** An entry with the links to it, as its document says if it is open. Null if the file is none. */
  private async linkedEntry(path: string, names?: readonly NameEntry[]): Promise<LinkedEntry | null> {
    const { project } = this.state;
    if (!project) return null;
    // Links that were just written count too.
    await this.saveOpen(project.root);
    const entry = await this.backend.lookAtEntry(project.root, path);
    return entry && (names ? { ...entry, names } : this.asOpen(project.root, entry));
  }

  /** Saves what is open, in turn with the files that the user has clicked. */
  private saveOpen(root: string): Promise<void> {
    this.opening = this.opening.then(() => this.tabs.saveIn(root));
    return this.opening;
  }

  /** The entry with the names in its document if it is open: not all of it may be on disk. */
  private async asOpen(root: string, entry: LinkedEntry): Promise<LinkedEntry> {
    let names: readonly NameEntry[] | undefined;
    await this.tabs.changeDocument(fullPath(root, entry.path), async ({ metadata }) => {
      names = metadata?.names;
      return null;
    });
    return { ...entry, names: names ?? entry.names };
  }

  /** What every question about names has in common. */
  private question(
    asked: Pick<NameQuestion, "title" | "text" | "choices" | "button"> & Partial<NameQuestion>,
    names: readonly string[] = [],
  ): NameQuestion {
    const { project } = this.state;
    return {
      lines: [],
      others: 0,
      holders: [],
      mentions: async () => (project && names.length > 0 ? this.backend.countMentions(project.root, names) : 0),
      moments: project?.moments ?? [],
      onmoment: (name) => this.addMoment(name),
      ...asked,
    };
  }

  private askAbout(title: string, entry: LinkedEntry, plan: Renaming, button: string, choices: NameQuestion["choices"]): Promise<NameAnswer | null> {
    const changed = plan.lines.filter((l) => isChanged(l) && l.usage !== "inFront" && l.usage !== "behind");
    const text = leadText(entry.into, `to ${entry.name}`);
    const { lines, others } = plan;
    return this.askNames(this.question({ title, text, choices, button, lines, others }, changed.map((l) => l.before)));
  }

  /** For the question that is open: `changeMoments` would wait until it is answered. */
  private async addMoment(name: string): Promise<string | null> {
    try {
      await this.change([], (root) => this.backend.changeMoments(root, { add: name }), () => momentText({ add: name }));
      return null;
    } catch (error) {
      const kind = error instanceof FileError ? error.kind : null;
      return kind === "exists" ? "There is a moment with this name already." : because("The moment could not be added", error);
    }
  }

  /** Changes entries that stay where they are, or one that gets another name. */
  private changeEntries(action: EntryAction, changes: readonly EntryChange[], said: Said, then: Partial<ProjectsState> = {}): Promise<Done | null> {
    const paths = changes.map((c) => c.path);
    return this.change(paths, (root, _, names) => this.backend.changeEntries(root, action, changes, names), said, then);
  }

  /** Asks what is to happen to the links when an entry is renamed in the tree. Null if the user cancelled. */
  private async renameLinked(found: LinkedEntry, name: string): Promise<Done | null> {
    const entry = withOwnName(found);
    const { path } = entry;
    const plan = renaming(entry, rowsAfterFile(nameRowsOf(entry.names), contextOf(entry), name), name);
    const title = `Rename ${entry.name} to ${name}?`;
    const answer = await this.askAbout(title, entry, plan, "Rename", choicesOf("correct", "keep", "remove", "new"));
    if (!answer) return null;
    const said: Said = (done, { items }) => `Renamed ${entry.name} to ${findItem(items, done.moved[0]?.[1] ?? "")?.name ?? name}`;
    const then = { naming: null };
    // A header that cannot be read stays as it is.
    const named = (names: readonly NameRow[]) => (found.readable ? { path, names } : { path });
    if (answer.choice === "new") {
      const { selects } = this;
      const place = { folder: parentOf(path), after: path };
      const done = await this.change([], (root, _, names) => this.backend.createFile(root, place, name, names), undefined, then);
      const made = done?.moved[0]?.[1];
      const root = this.state.project?.root;
      if (made !== undefined && root !== undefined && this.selects === selects) await this.tabs.openNamed(fullPath(root, made));
      return done;
    }
    if (answer.choice === "keep") {
      const names = keptNames(entry, name, answer.until ?? "");
      return this.changeEntries({ rename: [path, name] }, [{ ...named(names), links: "keep" }], said, then);
    }
    if (answer.choice === "remove") {
      return this.changeEntries({ rename: [path, name] }, [{ ...named(plan.rows), links: "remove" }], said, then);
    }
    const { rows, file, say } = corrected(plan, answer.lines, entry.into);
    return this.changeEntries({ rename: [path, file] }, [{ ...named(rows), links: { say } }], said, then);
  }

  /**
   * Asks what is to happen to the links when names of an entry change in its form, from
   * `before` to `next`, and does it.
   */
  async changeNames(path: string, before: readonly NameRow[], next: readonly NameRow[]): Promise<NameOutcome> {
    return this.outcome(path, async () => {
      const entry = await this.linkedEntry(path, before);
      if (!entry || !hasLinks(entry.into)) return "unasked";
      const { rows, file } = withFile(entry, before, next);
      const plan = renaming(entry, rows, file);
      const answer = await this.askAbout(`Change the name of ${entry.name}?`, entry, plan, "Change", choicesOf("correct", "keep", "remove"));
      if (!answer) return "cancelled";
      if (answer.choice === "keep") return { until: answer.until ?? "" };
      const said: Said = () => `Changed the names of ${entry.name}`;
      if (answer.choice === "remove") {
        return (await this.changeEntries("stay", [{ path, names: next, links: "remove" }], said)) ? "done" : "cancelled";
      }
      const now = corrected(plan, answer.lines, entry.into);
      const action = now.file === entry.name ? "stay" : { rename: [path, now.file] as const };
      const done = await this.changeEntries(action, [{ path, names: now.rows, links: { say: now.say } }], said);
      return done ? "done" : "cancelled";
    });
  }

  /** Asks what is to happen to the characters that have a rank when an organization changes it, and does it. */
  async changeRank(path: string, change: RankChange): Promise<NameOutcome> {
    return this.outcome(path, async () => {
      const { project } = this.state;
      if (!project) return "unasked";
      const { root } = project;
      await this.saveOpen(root);
      const members = await this.backend.lookAtMembers(root, path);
      const holders = holdersOf(await Promise.all(members.map((m) => this.asOpen(root, m))), change);
      if (holders.length === 0) return "unasked";
      const [old, now] = [change.rank[change.name] ?? "", change.text.trim()];
      const one = holders.length === 1;
      const answer = await this.askNames(
        this.question({
          title: `Change ${old} to ${now}?`,
          text: `${one ? "1 character has" : `${holders.length} characters have`} this rank.`,
          choices: [
            { id: "correct", label: "Correct it everywhere", about: "The characters and linked words get the new rank" },
            { id: "keep", label: "Keep the old rank too", about: "The characters get the new rank and remember the old one. The texts stay as they are" },
            ...choicesOf("leave"),
          ],
          button: "Change",
          holders: holders.map(({ entry, corrected, isPast }) => {
            const count = corrected.lines.filter(isChanged).reduce((n, l) => n + l.count, 0);
            const about = [isPast ? "had it once" : "", count > 0 ? `${count} ${count === 1 ? "place" : "places"} in the text` : ""];
            return { path: entry.path, name: entry.name, about: about.filter((t) => t !== "").join(", "), isPast };
          }),
        }),
      );
      if (!answer) return "cancelled";
      if (answer.choice === "leave") return "unasked";
      const changes = holders.flatMap(({ entry, corrected }): EntryChange[] => {
        if (answer.without.has(entry.path)) return [];
        if (answer.choice === "correct") {
          return [{ path: entry.path, names: corrected.rows, links: { say: wordPairs(corrected.lines, entry.into) } }];
        }
        const names = keptRank(entry, change, answer.until ?? "");
        return names ? [{ path: entry.path, names, links: "keep" }] : [];
      });
      if (changes.length === 0) return "unasked";
      const { field, at, name, text } = change;
      const own: EntryChange = { path, group: { field, at, name, text }, links: "keep" };
      const done = await this.changeEntries("stay", [own, ...changes], () => `Changed the rank ${old} to ${now}`);
      return done ? "done" : "cancelled";
    });
  }

  /** Runs what asks and changes names, after what is running now. */
  private async outcome(path: string, run: () => Promise<NameOutcome>): Promise<NameOutcome> {
    let result: NameOutcome = "cancelled";
    const root = this.state.project?.root;
    while (this.busy) await this.free;
    if (this.state.project?.root !== root) return result;
    await this.command(async () => {
      try {
        result = await run();
      } catch (error) {
        const exists = error instanceof FileError && error.kind === "exists";
        const name = findItem(this.state.project?.items ?? [], path)?.name ?? fileName(path);
        result = { error: exists ? "There is a file with this name already." : because(`${name} could not be changed`, error) };
      }
    });
    return result;
  }

  /**
   * Asks what is to happen to the links to entries that go to the Archive or are deleted.
   * Null if the user cancelled, and false if nothing leads there.
   */
  private async askAboutLinks(items: readonly ProjectItem[], title: string, text: string, verb: "Archive" | "Delete"): Promise<"keep" | "remove" | false | null> {
    const { project } = this.state;
    if (!project) return null;
    await this.saveOpen(project.root);
    const into = await this.backend.lookAtLinksInto(
      project.root,
      items.map((i) => i.path),
    );
    if (!hasLinks(into)) return false;
    const where = leadText(into, "there");
    // Files that are deleted come back from the recycle bin, but not the links.
    const last = verb === "Delete" ? " That cannot be undone." : "";
    return this.ask<"keep" | "remove">({
      title,
      text: `${text} ${where} If the links are removed, their words stay as plain text.${last}`.trim(),
      choices: [
        { id: "keep", label: `${verb} and Keep the Links` },
        { id: "remove", label: `${verb} and Remove the Links` },
      ],
    });
  }

  /**
   * For the window that asks where the selected items go: what they are called, the folders
   * there are, and what moves them. Another item can be selected before the user is done.
   */
  get moving(): { names: string; folders: Destination[]; move: (folder: string) => Promise<void> } {
    const { chosen } = this;
    return {
      names: nameItems(chosen),
      folders: destinations(this.state.project?.items ?? [], chosen),
      move: (folder) => this.command(() => this.moveItems(chosen, { folder, place: null })),
    };
  }

  /** Moves the selected items to another folder, or to another place in theirs. */
  moveTo(to: MoveTo): Promise<void> {
    return this.command(() => this.moveItems(this.chosen, to));
  }

  /** Moves the selected items one place up or down in their folder. */
  step(way: "up" | "down"): Promise<void> {
    return this.command(async () => {
      const { chosen } = this;
      const to = stepTo(this.state.project?.items ?? [], chosen, way);
      if (to) await this.moveItems(chosen, to);
    });
  }

  private async moveItems(items: readonly ProjectItem[], to: MoveTo): Promise<void> {
    if (items.length === 0 || items.some((i) => i.fixed)) return;
    const { selects } = this;
    const same = items.every((i) => parentOf(i.path) === to.folder);
    const said: Said = (done, project) => {
      const folder = to.folder === "" ? project.name : findItem(project.items, to.folder)?.name;
      const now = findItem(project.items, done.moved[0]?.[1] ?? "")?.name;
      // Its name was taken there, so it has a number now.
      const as = items.length === 1 && now !== undefined && now !== items[0]?.name ? ` as ${now}` : "";
      return `Moved ${nameItems(movedOf(items, done))} ${same ? "in" : "to"} ${folder ?? to.folder}${as}`;
    };
    const done = await this.perform("moved", items, (root, paths, names) => this.backend.move(root, paths, to, names), said);
    if (done && !done.failed && !same) this.showMoved(done, selects);
    this.focusTree();
  }

  /** Puts what is in the selected folder in the order of the names. */
  sort(): Promise<void> {
    return this.command(async () => {
      const [folder] = this.chosen;
      if (!folder || !this.possible.sort) return;
      try {
        await this.change([], (root) => this.backend.sort(root, folder.path), () => `Sorted ${folder.name} by name`);
      } catch (error) {
        this.set({ message: because(`${folder.name} could not be sorted`, error) });
      }
      this.focusTree();
    });
  }

  /** Undoes the last operation. `away`: the focus stays where it is. */
  undo(away = false): Promise<void> {
    return this.command(async () => {
      const { last, project } = this.state;
      if (!last || !project) return;
      const { selects } = this;
      try {
        const done = await this.change(last.paths, (root, _, names) => this.backend.undo(root, last.undo, names), undefined, {}, last.written);
        if (done?.failed) {
          const { path, error } = done.failed;
          const name = findItem(this.state.project?.items ?? [], path)?.name ?? path;
          // All or nothing, but bringing the others back can fail too.
          const count = `${done.moved.length > 0 ? done.moved.length : "None"} of the ${last.paths.length} items`;
          const others = last.paths.length > 1 ? ` ${count} ${done.moved.length === 1 ? "was" : "were"} put back.` : "";
          this.set({ message: `${because(`${name} could not be put back`, errorOf(error))}${others}` });
        } else if (done && done.moved.length > 0) this.showMoved(done, selects);
      } catch (error) {
        this.set({ message: because("It could not be undone", error) });
      }
      if (!away) this.focusTree();
    });
  }

  /** Takes the notice about the last operation away. `away`: the focus stays where it is. */
  dismiss(away = false): void {
    this.set({ last: null });
    if (!away) this.focusTree();
  }

  /** Another program has renamed or moved files that links lead to, or none any more. */
  linksLeft({ root, links }: LinksLeft): void {
    if (this.state.project?.root === root) this.set({ left: links });
  }

  /** Lets those links follow. `away`: the focus stays where it is. */
  catchUp(away = false): Promise<void> {
    return this.command(async () => {
      if (this.state.left.length === 0) return;
      try {
        await this.change([], (root, _, names) => this.backend.catchUp(root, names), undefined, {
          left: [],
          // It moves nothing, so what was before can still be undone.
          last: this.state.last,
        });
      } catch (error) {
        this.set({ message: because("The links could not be changed", error) });
      }
      if (!away) this.focusTree();
    });
  }

  /** Leaves them as they are. */
  leaveLinks(away = false): void {
    this.set({ left: [] });
    if (!away) this.focusTree();
  }

  // Links in headers

  /** What the index knows about a file of the project (`ProjectBackend.lookUp`). */
  async lookUp(path: string, targets: readonly string[]): Promise<Lookup | null> {
    const { project } = this.state;
    return project && this.backend.lookUp(project.root, path, targets);
  }

  async findEntries(query: string, types: readonly EntryType[]): Promise<FoundEntry[]> {
    const { project } = this.state;
    return project ? this.backend.findEntries(project.root, query, types) : [];
  }

  // Links in the text (links.ts)

  async findFiles(query: string): Promise<FoundEntry[]> {
    const { project } = this.state;
    return project ? this.backend.findFiles(project.root, query) : [];
  }

  async whereLinksLead(targets: readonly string[]): Promise<LinkTarget[] | null> {
    const { project } = this.state;
    return project && this.backend.whereLinksLead(project.root, targets);
  }

  async lookAtLink(target: string): Promise<LinkLook | null> {
    const { project } = this.state;
    return project && this.backend.lookAtLink(project.root, target);
  }

  async readCards(paths: readonly string[]): Promise<CardData[]> {
    const { project } = this.state;
    return project ? this.backend.readCards(project.root, paths) : [];
  }

  async readKeywords(): Promise<KeywordData | null> {
    const { project } = this.state;
    return project && this.backend.readKeywords(project.root);
  }

  async lookAtMentions(path: string): Promise<MentionLook | null> {
    const { project } = this.state;
    return project && this.backend.lookAtMentions(project.root, path);
  }

  async linkTargetFor(path: string): Promise<string | null> {
    const { project } = this.state;
    return project && this.backend.linkTargetFor(project.root, path);
  }

  /** Makes a file for a link, without opening it. Returns why it could not, if so. */
  async makeFile(folder: string, name: string): Promise<{ path: string; target: string | null } | string> {
    let result: { path: string; target: string | null } | string = "The project is no longer open.";
    const root = this.state.project?.root;
    while (this.busy) await this.free;
    if (root === undefined || this.state.project?.root !== root) return result;
    await this.command(async () => {
      try {
        const place: NewPlace = { folder, after: null };
        const done = await this.change([], (root, _, names) => this.backend.createFile(root, place, name, names));
        const path = done?.moved[0]?.[1];
        if (path === undefined) result = "The file could not be made.";
        else result = { path, target: await this.backend.linkTargetFor(root, path) };
      } catch (error) {
        const exists = error instanceof FileError && error.kind === "exists";
        result = exists ? "There is something with this name in that folder already." : because("The file could not be made", error);
      }
    });
    return result;
  }

  /** Shows the file that a link leads to, next to the text with the link. */
  openBeside(path: string): Promise<void> {
    const { project } = this.state;
    const item = findItem(project?.items ?? [], path);
    this.dismissMessage();
    if (!project || !item || !canOpen(item)) return Promise.resolve();
    this.opening = this.opening.then(async () => {
      if (this.state.project?.root === project.root) await this.tabs.openBeside(fullPath(project.root, path));
    });
    return this.opening;
  }

  /**
   * Changes the links of one kind and time to the file `to`, in the header of another file: in its
   * document if it is open, where that is one undo step, otherwise on disk, which the status
   * bar can undo. If something else is running, it waits for that: leaving a field can make
   * one change, and the click that left it the next.
   */
  async changeLinks(path: string, to: string, bond: Bond, change: LinkChange): Promise<void> {
    const root = this.state.project?.root;
    while (this.busy) await this.free;
    if (this.state.project?.root !== root) return;
    await this.command(async () => {
      const { project } = this.state;
      if (!project) return;
      const name = (place: string): string => findItem(project.items, place)?.name ?? fileName(place);
      const isRemoval = "into" in change && change.into === null;
      const missing = new FileError("other", "it is no longer there");
      try {
        const error = await this.tabs.changeDocument(fullPath(project.root, path), async (document) => {
          const targets = (document.metadata?.links ?? []).filter((l) => sameBond(l, bond)).map((l) => l.target);
          const found = await this.lookUp(path, targets);
          const leads = targets.filter((_, i) => found?.targets[i]?.file?.path === to);
          if (leads.length === 0) return isRemoval ? null : missing.message;
          return document.changeLinks(leads, bond, change);
        });
        if (error === false) {
          const done = await this.change(
            [path],
            (root, [at = path]) => this.backend.changeLinks(root, at, to, bond, change),
            () =>
              isRemoval
                ? `Removed the link to ${name(to)} from ${name(path)}`
                : `Changed the relationship of ${name(path)} to ${name(to)}`,
          );
          if (done?.moved.length === 0 && !isRemoval) throw missing;
        } else if (error !== null) throw new FileError("other", error);
      } catch (error) {
        this.set({ message: because(`The link in ${name(path)} could not be ${isRemoval ? "removed" : "changed"}`, error) });
      }
    });
  }

  // Moments

  /** What has each moment of the project (`ProjectBackend.lookAtMoments`). */
  async lookAtMoments(): Promise<MomentUse[]> {
    const { project } = this.state;
    return project ? this.backend.lookAtMoments(project.root) : [];
  }

  /**
   * Changes the list of moments, with all that has them. Returns why it could not, or false if
   * the user cancelled.
   */
  async changeMoments(change: MomentChange): Promise<string | false | null> {
    let result: string | false | null = "Lexi is still busy with something else.";
    const root = this.state.project?.root;
    while (this.busy) await this.free;
    if (this.state.project?.root !== root) return null;
    await this.command(async () => {
      const { project } = this.state;
      result = null;
      if (!project) return;
      const isEverywhere = "rename" in change || ("remove" in change && change.remove[1] !== null);
      try {
        const done = await this.change(
          // Any file can have it, and an open one in its undo history only.
          isEverywhere ? project.items.map((i) => i.path) : [],
          (root) => this.backend.changeMoments(root, change),
          () => momentText(change),
        );
        if (!done) result = false;
      } catch (error) {
        const kind = error instanceof FileError ? error.kind : null;
        if (kind === "exists") result = "There is a moment with this name already.";
        else if (kind === "badName") result = "A moment cannot have this name.";
        else if (kind === "inUse") result = "It is in use since. Choose what takes its place.";
        else result = because("The moments could not be changed", error);
      }
    });
    return result;
  }

  /**
   * Lets a folder or file take place at a moment, or at none: a file that is open in its
   * document. Returns why it could not, or false if the user cancelled.
   */
  async setMoment(path: string, moment: string | null): Promise<string | false | null> {
    let result: string | false | null = null;
    const root = this.state.project?.root;
    while (this.busy) await this.free;
    if (this.state.project?.root !== root) return null;
    await this.command(async () => {
      const { project } = this.state;
      const item = project && findItem(project.items, path);
      if (!project || !item) return;
      try {
        const isFolder = item.kind === "folder";
        const error = isFolder
          ? false
          : await this.tabs.changeDocument(fullPath(project.root, path), async (document) => document.setMoment(moment, project.moments));
        if (error !== false) {
          result = error;
          return;
        }
        const done = await this.change(
          // Nothing in a folder changes.
          isFolder ? [] : [path],
          (root) => this.backend.setMoment(root, path, moment),
          () => (moment === null ? `${item.name} takes place at no moment in particular` : `${item.name} takes place at ${moment}`),
        );
        if (!done) result = false;
      } catch (error) {
        result = because(`${item.name} could not be changed`, error);
      }
    });
    return result;
  }

  /** Adds a kind of relationship to those of the project. Returns why it could not, if so. */
  async addRelationship(name: string, other: string | null): Promise<string | null> {
    const { project } = this.state;
    if (!project) return null;
    try {
      await this.backend.addRelationship(project.root, name, other);
      return null;
    } catch (error) {
      const exists = error instanceof FileError && error.kind === "exists";
      return exists ? "There is a relationship with this name already." : because("The relationship could not be added", error);
    }
  }

  /** Adds a kind of name for entries like the one at `path`. Returns why it could not, if so. */
  async addNameKind(path: string, kind: NewNameKind): Promise<string | null> {
    const { project } = this.state;
    if (!project) return null;
    try {
      await this.backend.addNameKind(project.root, path, kind);
      // Which names are found in texts depends on it. A watcher does not hear of every drive.
      void this.diskChanged();
      return null;
    } catch (error) {
      const exists = error instanceof FileError && error.kind === "exists";
      return exists ? "There is a kind of name with this name already." : because("The kind of name could not be added", error);
    }
  }

  /**
   * Gives the file of an entry one of its names, from its form. `names` are those it has then.
   * Returns why it could not, if so, or false if the user cancelled.
   */
  async renameEntry(path: string, name: string, names: readonly NameRow[]): Promise<string | false | null> {
    let result: string | false | null = false;
    await this.command(async () => {
      const item = findItem(this.state.project?.items ?? [], path);
      if (!item) return;
      try {
        const change: EntryChange = { path, names, links: "keep" };
        const done = await this.changeEntries({ rename: [path, name] }, [change], () => `Renamed ${item.name} to ${name}`);
        if (done) result = null;
      } catch (error) {
        const exists = error instanceof FileError && error.kind === "exists";
        result = exists ? `There is something with the name ${name} already.` : because(`${item.name} could not be renamed`, error);
      }
    });
    return result;
  }

  async lookAtCompendiumName(name: string): Promise<CompendiumChange | null> {
    const { project } = this.state;
    return project && this.backend.lookAtCompendiumName(project.root, name);
  }

  /** Gives the Compendium another name. Returns why it could not, if so. */
  async renameCompendium(name: string): Promise<string | null> {
    let result: string | null = "Lexi is still busy with something else.";
    await this.command(async () => {
      const { project } = this.state;
      result = null;
      if (!project) return;
      const old = project.compendium;
      try {
        await this.change(
          [old],
          (root, _, names) => this.backend.renameCompendium(root, name, names),
          (_, now) => `Renamed ${old} to ${now.compendium}`,
        );
      } catch (error) {
        const kind = error instanceof FileError ? error.kind : null;
        if (kind === "exists") result = `The project has something with the name ${name} already.`;
        else if (kind === "badName") result = "A folder cannot have this name.";
        else result = because(`${old} could not be renamed`, error);
      }
    });
    return result;
  }

  /** Opens a file of the project from outside the tree. `across`: in the half that is not used now. */
  openAt(path: string, across = false): Promise<void> {
    const item = findItem(this.state.project?.items ?? [], path);
    return item ? this.openItem(item, true, across) : Promise.resolve();
  }

  /** Selects moved items where they are now, unless the user has selected something since. */
  private showMoved(done: Done, selects: number): void {
    const places = done.moved.map(([, to]) => to);
    const [first = null] = places;
    if (first === null || this.selects !== selects || this.held) return;
    // On the cards the user goes on with what is still there.
    if (this.cards !== null && places.some((path) => !this.isCard(path))) return;
    this.set({
      open: this.withOpen(places.flatMap(foldersAbove)),
      selection: { items: new Set(places), current: first, anchor: first },
    });
  }

  /** Moves the selected items to the Archive. */
  archive(): Promise<void> {
    return this.command(async () => {
      if (!this.possible.archive) return;
      const { chosen } = this;
      const links = await this.askAboutLinks(chosen, `Archive ${nameItems(chosen)}?`, "", "Archive");
      if (links === null) this.focusTree();
      else await this.archiveItems(chosen, links === "remove");
    });
  }

  /** Puts the selected items back to where they were before they were archived. */
  restore(): Promise<void> {
    return this.command(async () => {
      if (!this.possible.restore) return;
      const { selects } = this;
      const { chosen } = this;
      const done = await this.perform(
        "restored",
        chosen,
        (root, paths, names) => this.backend.restore(root, paths, names),
        (done) => `Restored ${nameItems(movedOf(chosen, done))} from the Archive`,
      );
      // The user wants to see where they went.
      if (done && !done.failed) this.showMoved(done, selects);
      this.focusTree();
    });
  }

  /** Deletes the selected items, after a question. */
  remove(): Promise<void> {
    return this.command(async () => {
      const { chosen } = this;
      if (!this.possible.remove) return;
      const { title, text } = deleteQuestion(chosen);
      const links = await this.askAboutLinks(chosen, title, text, "Delete");
      const answer = links === false ? await this.ask({ title, text, choices: [{ id: "delete", label: "Delete" }] }) : links;
      if (answer !== null) await this.removeItems(chosen, links === "remove");
      this.focusTree();
    });
  }

  private async archiveItems(items: readonly ProjectItem[], removesLinks = false): Promise<void> {
    await this.perform(
      "archived",
      items,
      (root, paths, names) =>
        removesLinks ? this.backend.changeEntries(root, { archive: paths }, [], names) : this.backend.archive(root, paths, names),
      (done) => `Moved ${nameItems(movedOf(items, done))} to the Archive`,
    );
    this.focusTree();
  }

  private async removeItems(items: readonly ProjectItem[], removesLinks: boolean): Promise<void> {
    const done = await this.perform("deleted", items, (root, paths, names) =>
      removesLinks ? this.backend.changeEntries(root, { delete: paths }, [], names) : this.backend.remove(root, paths),
    );
    if (done?.failed?.error.kind !== "noRecycleBin") return;
    const left = items.filter((i) => placeAfter(done, i.path) !== null);
    if (!possible(this.state.project?.items ?? [], left).archive) return;
    const answer = await this.ask({
      title: left.length === 1 ? `Archive ${left[0]?.name} instead?` : `Archive ${left.length} items instead?`,
      text: `${this.state.message ?? ""} Lexi never deletes for good, but it can move things to the Archive.`.trim(),
      choices: [{ id: "archive", label: "Move to Archive" }],
    });
    if (answer !== null) {
      this.set({ message: null });
      await this.archiveItems(left, removesLinks);
    }
  }

  /** Runs an operation on items and says what of it did not work. Null if the user cancelled. */
  private async perform(
    verb: Verb,
    items: readonly ProjectItem[],
    run: Run,
    said?: Said,
  ): Promise<Done | null> {
    const what = items.length === 1 ? (items[0]?.name ?? "") : "The items";
    try {
      const done = await this.change(
        items.map((i) => i.path),
        run,
        said,
      );
      if (!done?.failed) return done;
      const { path, error } = done.failed;
      const name = items.find((i) => i.path === path)?.name ?? path;
      const count = items.length > 1 ? ` ${done.moved.length} of ${items.length} items were ${verb}.` : "";
      this.set({ message: `${because(`${name} could not be ${verb}`, errorOf(error))}${count}` });
      return done;
    } catch (error) {
      this.set({ message: because(`${what} could not be ${verb}`, error) });
      return null;
    }
  }

  /**
   * Runs an operation that changes where items are. Their open files are saved before, and
   * the tabs, the open folders and the selection follow. With `said` it can be undone.
   * `then` is set along with the new tree. `changed` are other files that it is known to
   * change. `endsInput`: see `Tabs.relocate`. Null if the user cancelled.
   */
  private async change(
    items: readonly string[],
    run: Run,
    said?: Said,
    then: Partial<ProjectsState> = {},
    changed: readonly string[] = [],
    endsInput = true,
  ): Promise<Done | null> {
    const { project } = this.state;
    if (!project) return null;
    const { selects } = this;
    const paths = [...items];
    const full = (path: string): string => fullPath(project.root, path);
    let done: Done | null = null;
    let read: ProjectData | null = null;
    const operate = async (): Promise<void> => {
      this.changing = true;
      try {
        await this.tabs.relocate(
          // An open file belongs to the nearest of them.
          paths.map(full).sort((a, b) => b.length - a.length),
          project.root,
          async (names) => {
            const result = await run(project.root, paths, names);
            done = result;
            read = await this.read(project).catch(() => null);
            const moves = new Map(result.moved.map(([from, to]) => [full(from), to === "" ? null : full(to)]));
            const { moments, momentsIn, unrenamed } = result;
            const [only, not] = [momentsIn && new Set(momentsIn.map(full)), new Set(unrenamed.map(full))];
            const hasMoment = (path: string): boolean => !not.has(path) && (only?.has(path) ?? true);
            return { moves, links: result.links, moment: moments && { names: moments, isIn: hasMoment }, along: alongOf(result, project.root) };
          },
          () => {
            if (!done) return;
            this.shownRead = ++this.reads;
            if (read) this.noteAppeared(done, read);
            for (const clicked of this.waiting) {
              if (clicked.place !== null) clicked.place = placeAfter(done, clicked.place);
            }
            const stays = this.held || this.selects !== selects;
            const now = read ?? project;
            const { undo, moved } = done;
            let last: LastOperation | null =
              // For a moment all files were held, and are again to undo it, as are entries whose names changed.
              said && undo
                ? { text: said(done, now), paths: this.placesOf(done, paths), written: done.written.map(([path]) => path), undo }
                : null;
            // Nothing has changed, so what was before can still be undone.
            if ((done.failed || (said && !undo)) && moved.length === 0) last = this.state.last;
            this.lastDone = done;
            for (const about of this.abouts) about.path = placeAfter(done, about.path) ?? about.path;
            const { failed } = this;
            const followed = (path: string): string => placeAfter(done ?? NOTHING_DONE, path) ?? path;
            if (failed.size > 0) this.failed = new Map([...failed].map(([path, change]) => [followed(path), change]));
            this.set({ ...this.after(done, paths, now, stays), last, ...then });
          },
          changed,
          endsInput,
        );
      } finally {
        this.changing = false;
        if (this.lookAfter) void this.diskChanged();
      }
    };
    const before = this.opening;
    const running = before.then(operate);
    this.opening = running.catch(() => {});
    try {
      await running;
    } catch (error) {
      // Another program may have changed something there.
      await this.refresh();
      throw error;
    }
    this.keepSoon();
    return done;
  }

  /** Where the items are that undoing an operation on those at `paths` is about. */
  private placesOf(done: Done, paths: readonly string[]): string[] {
    if (done.moments) return [...paths];
    const moved = done.moved.map(([, to]) => to);
    const headers = (done.work?.headers ?? []).map((path) => placeAfter(done, path) ?? path);
    return [...new Set([...moved, ...headers])];
  }

  /**
   * How the tree is after an operation on the items at `paths`. `stays`: the user has
   * selected something since, so nothing else gets selected.
   */
  private after(done: Done, paths: readonly string[], project: ProjectData, stays: boolean): Partial<ProjectsState> {
    const follow = (path: string | null): string | null => (path === null ? null : placeAfter(done, path));
    const isPlace = (path: string | null): path is string => path !== null;
    const { selection, open, sections } = this.state;
    const closed = sections.closed.size > 0 ? new Set([...sections.closed].map(follow).filter(isPlace)) : sections.closed;
    const folders = new Set([...open].map(follow).filter(isPlace));
    const rows = this.rows(project, folders);
    // All are where they were, such as after a change in the files.
    const isInPlace = !done.failed && done.moved.every(([from, to]) => from === to);
    let next = selectionIn(
      { items: new Set([...selection.items].map(follow).filter(isPlace)), current: follow(selection.current), anchor: follow(selection.anchor) },
      rows,
    );
    if (!stays && !isInPlace && (next.current === null || paths.some((p) => parentOf(follow(p) ?? "") !== parentOf(p)))) {
      // They went somewhere else. What could not is still selected, or else what was next to them.
      const gone = done.moved.map(([from]) => from);
      const left = paths.filter((p) => !gone.includes(p));
      const neighbour = neighbourOf(this.around, paths);
      const current = left[0] ?? follow(neighbour);
      const items = new Set(left.length > 0 ? left : current === null ? [] : [current]);
      next = selectionIn({ items, current, anchor: current }, rows);
    }
    const naming = this.namingAfter(done, project);
    const { writing: old } = this.state;
    const written = follow(old?.path ?? null);
    const writing = written === old?.path ? old : written === null ? null : { path: written };
    return { project, open: folders, sections: { ...sections, closed }, selection: next, naming, writing, message: noticeOf(done, project.items) };
  }

  /** The field for a name goes along with its item or folder, and goes if that is gone. */
  private namingAfter(done: Done, { items }: ProjectData): Naming | null {
    const { naming } = this.state;
    if (!naming) return null;
    const { what, place } = naming;
    const folder = placeAfter(done, place.folder);
    const after = place.after === null ? null : placeAfter(done, place.after);
    const item = typeof what === "string" ? null : findItem(items, placeAfter(done, what.path) ?? "");
    if (typeof what !== "string") {
      // It is in the row of the item, wherever that is.
      return item && { ...naming, what: item, place: { folder: parentOf(item.path), after: item.path } };
    }
    if (folder === null || (folder !== "" && !findItem(items, folder))) return null;
    // Behind an item that went somewhere else there is no place for it: then it is last.
    const isThere = after !== null && parentOf(after) === folder && findItem(items, after) !== null;
    return { ...naming, place: { folder, after: isThere ? after : null } };
  }

  /** The tree or the cards, wherever the user was last. */
  private focusTree(): void {
    this.set({ focus: this.state.focus + 1 });
  }

  /** To call when the user goes on with something else, too. */
  dismissMessage(): void {
    this.set({ message: null });
  }

  // Keeping how it was left

  private session(): Session {
    const { project, open, sections } = this.state;
    // A new folder with the name of one that is gone starts open.
    const closed = [...sections.closed].filter((path) => project && findItem(project.items, path));
    return { ...this.tabs.records(), folders: [...open], whole: sections.whole, closed };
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
    let end = (): void => {};
    this.free = new Promise((resolve) => (end = resolve));
    try {
      this.set({ message: null });
      await run();
    } catch (error) {
      this.set({ message: reason(error) });
    } finally {
      this.busy = false;
      end();
    }
  }

  private set(change: Partial<ProjectsState>): void {
    const keys = Object.keys(change) as Array<keyof ProjectsState>;
    if (keys.every((key) => this.state[key] === change[key])) return;
    this.state = { ...this.state, ...change };
    this.onState(this.state);
  }
}
