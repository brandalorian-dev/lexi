// The tabs above the page (M3_PLAN section 3.3): which documents are open and which one
// the page shows. New, Open and the commands for the shown file go through here, one at a
// time. Each tab has its own document and file (files.ts).
//
// The window has two halves next to each other (section 3.9), each with a page and tabs of
// its own. The second one shows only while it has tabs. The commands are about the half that
// was used last. A file has one tab, in one of them.
//
// A tab can also hold a view: the details of a file, with more room (M4_PLAN section 3.9). It
// shows the document of that file, which there is only once. So a document can be open behind
// its view without a tab of its own; it is saved, followed and asked about like all others.
//
// Or it holds the cards of a folder (section 3.10). The document of the card that is selected
// is open behind them, for the Information pane and for undo; `attach` says which one that is.
//
// The tab of an entry of the Compendium shows its profile, which is made from what is filled in
// in its form (profile.ts), until the user goes to the text of the file, its notes.
//
// Nothing here knows Tauri, Svelte or the engine, so the rules are tested without them
// (tabs.test.ts).

import {
  DocumentFile,
  FileError,
  fileName,
  NO_FILE,
  reason,
  type Along,
  type Ask,
  type DocumentView,
  type FileBackend,
  type FileState,
  type LinkChanges,
  type MomentNames,
} from "./files";
import { fullPath } from "./project";
import { NO_COPIES, type Copy, type CopyStore } from "./recovery";
import type { StyleValues } from "./engine";
import type { Spot, TabRecord, TabRecords, ViewKind } from "./session";

/** What is needed from an open document. */
export interface TabDocument extends DocumentView {
  /** Called after every change made in the page. */
  onChange: (() => void) | null;
  /** Where the user is in it, or was when it showed last. */
  readonly spot: Spot | null;
  /** Goes there when it shows next. */
  comeBackTo(spot: Spot): void;
  /** The style for what the file does not set. No change of the document. */
  setDefaults(values: StyleValues): void;
  destroy(): void;
}

/** The left and the right half of the window. */
export type Half = 0 | 1;

/** The page of a half, which shows one document or none, and puts the focus in it if asked. */
export interface TabPage<D> {
  show(document: D | null, focuses: boolean): void;
  /** Applies a value still being typed outside the page (`DocumentView.commitField`). */
  commitField?(): void;
}

export interface TabState {
  readonly id: number;
  readonly half: Half;
  /** What it shows of the file, if not its text. */
  readonly view: ViewKind | "profile" | null;
  /** It shows the text of an entry, which has a profile too. */
  readonly notes: boolean;
  /** The path on disk of the folder whose cards it shows, if it shows cards. */
  readonly folder: string | null;
  /** Of cards the file whose card is selected, or `NO_FILE`. */
  readonly file: FileState;
  /** The next file clicked in the Explorer replaces it. */
  readonly temporary: boolean;
}

export interface HalfState {
  readonly tabs: readonly TabState[];
  /** The tab that its page shows. */
  readonly active: TabState | null;
}

export interface TabsState {
  /** Those of the left half, then those of the right. */
  readonly tabs: readonly TabState[];
  /** The tab that shows in the half that is used. */
  readonly active: TabState | null;
  readonly halves: readonly [HalfState, HalfState];
  /** The half that is used, which the commands are about. */
  readonly half: Half;
  /** One of the system's file dialogs is open. */
  readonly picking: boolean;
  /** Why a file could not be opened, until the next command. */
  readonly message: string | null;
}

/** How soon a file is looked at again if an input method was writing in it. */
export const LOOK_AGAIN_MS = 1_000;

const NO_HALF: HalfState = { tabs: [], active: null };

export const NO_TABS: TabsState = {
  tabs: [],
  active: null,
  halves: [NO_HALF, NO_HALF],
  half: 0,
  picking: false,
  message: null,
};

const otherThan = (half: Half): Half => (half === 0 ? 1 : 0);

/** Where the files and folders of an operation are now; null if one is gone. */
export type Moves = ReadonlyMap<string, string | null>;

/** What an operation did: where its items are now, and what links to files say since. */
export interface Relocated {
  readonly moves: Moves;
  readonly links: LinkChanges;
  /** For a moment of the project that has another name, and the open files that it has it in. */
  readonly moment?: { readonly names: MomentNames; readonly isIn: (path: string) => boolean } | null;
  /** What else has happened to the file that was at this path, if anything. */
  readonly along?: (path: string) => Along | null;
}

/** Of a command that never waits for the user. */
const BRIEF = { isBrief: true };

interface TabBase<D> {
  readonly id: number;
  /** The document that it shows: of a view that of its file, or else itself. Cards can have none. */
  readonly text: TextTab<D> | null;
  half: Half;
  temporary: boolean;
}

interface TextTab<D> extends TabBase<D> {
  readonly view: null;
  readonly text: TextTab<D>;
  readonly document: D;
  readonly file: DocumentFile;
  state: FileState;
  /** Its file is read when it shows for the first time. This is how it was left. */
  asleep: { spot: Spot | null } | null;
  /** The user wants to see the text, also if it is an entry. */
  notes: boolean;
}

interface ViewTab<D> extends TabBase<D> {
  readonly view: "details";
  readonly text: TextTab<D>;
}

interface CardsTab<D> extends TabBase<D> {
  readonly view: "cards";
  text: TextTab<D> | null;
  /** Its path on disk. */
  folder: string;
}

type Tab<D> = TextTab<D> | ViewTab<D> | CardsTab<D>;

/** Where a file or folder is after its folder `at`, or itself, has gone to `to`. Null if it is not in it. */
function pathAfter(path: string, at: string, to: string): string | null {
  if (path === at) return to;
  const isInside = path.startsWith(at) && /[\\/]/.test(path.charAt(at.length));
  return isInside ? to + path.slice(at.length) : null;
}

export class Tabs<D extends TabDocument> {
  /** Those in the two rows. */
  private tabs: Array<Tab<D>> = [];
  /** What the page of each half shows. */
  private shown: [Tab<D> | null, Tab<D> | null] = [null, null];
  /** The document that each page shows now. */
  private paged: [D | null, D | null] = [null, null];
  /** The half that is used. */
  private half: Half = 0;
  private lastId = 0;
  private picking = false;
  private message: string | null = null;
  /** A command is running, perhaps waiting for an answer. Others are ignored. */
  private busy = false;
  /** Unless it only opens or shows files, which is done soon: this resolves then. */
  private brief: Promise<void> | null = null;
  /** Resolves when the running command is done. */
  private ended: Promise<void> = Promise.resolve();
  /** A tab is being shown that the user only looks at: the focus stays where it is. */
  private leavesFocus = false;
  /** A command waits for that. Only one can: a key that is held down must not go on later. */
  private waiting = false;
  /** The open files are being compared with those on disk. */
  private looking = false;
  /** That is to be done again. */
  private lookAfter = false;
  /** The files that other programs have made lately, for the next or the running look. */
  private appeared: readonly string[] = [];
  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor(
    private readonly pages: readonly [TabPage<D>, TabPage<D>],
    /** Makes an empty document. */
    private readonly create: () => D,
    private readonly backend: FileBackend,
    private readonly ask: Ask,
    private readonly onState: (state: TabsState) => void,
    /** For after a crash. */
    private readonly copies: CopyStore = NO_COPIES,
    /** The style that a file follows, or a text without one. */
    private readonly defaultsFor: (path: string | null) => StyleValues = () => ({}),
    /** Puts the focus in the view that a half shows; unless it is `isNew`, a field may keep it. */
    private readonly focusView: (half: Half, isNew: boolean) => void = () => {},
    /** Whether the file at a path is an entry of the Compendium. */
    private readonly isEntry: (path: string) => boolean = () => false,
  ) {}

  destroy(): void {
    clearTimeout(this.timer);
    // Not `discard`: nobody has decided about the text.
    for (const text of this.texts) this.release(text);
    this.tabs = [];
    this.shown = [null, null];
  }

  /** The tab that shows in the half that is used. */
  private get active(): Tab<D> | null {
    return this.shown[this.half];
  }

  /** What a tab shows in place of a page, if anything. */
  private viewOf(tab: Tab<D>): TabState["view"] {
    if (tab.view !== null) return tab.view;
    return !tab.notes && this.hasProfile(tab) ? "profile" : null;
  }

  private hasProfile({ state }: TextTab<D>): boolean {
    return state.path !== null && this.isEntry(state.path);
  }

  /** The document that the page is to show for a tab. */
  private pageOf(tab: Tab<D> | null): D | null {
    return tab?.view === null && this.viewOf(tab) === null ? tab.document : null;
  }

  private setPage(half: Half, document: D | null, focuses: boolean): void {
    this.paged[half] = document;
    this.pages[half].show(document, focuses);
  }

  /** All open documents, also those that only a view shows. */
  private get texts(): Array<TextTab<D>> {
    return [...new Set(this.tabs.flatMap((t) => t.text ?? []))];
  }

  /** The tabs of a half, in order. */
  private row(half: Half): Array<Tab<D>> {
    return this.tabs.filter((t) => t.half === half);
  }

  // Commands. Each waits for a brief one, and does nothing while another one is running. It is
  // about the tab that was shown when it was given.

  newFile(): Promise<void> {
    return this.command(() => this.addUntitled(), BRIEF);
  }

  open(): Promise<void> {
    return this.command(async () => {
      this.picking = true;
      this.emit();
      let path: string | null;
      try {
        path = await this.backend.pickOpen();
      } finally {
        this.picking = false;
        this.emit();
      }
      if (path !== null) await this.openPath(path, false);
    });
  }

  /**
   * Opens a file without asking which, or shows its tab if it has one. In a temporary
   * tab it stays only until the next one is opened there, and the focus stays in the tree: the
   * keys are still about the file, for example to move it. `across`: in the half that is not
   * used now, even if it has a tab in this one.
   */
  openNamed(path: string, temporary = false, across = false): Promise<void> {
    const open = async (): Promise<void> => {
      this.leavesFocus = temporary;
      try {
        await this.openPath(path, temporary, across);
      } finally {
        this.leavesFocus = false;
      }
    };
    return this.command(open, { focuses: !temporary, isBrief: true });
  }

  /**
   * Shows a file next to the text, for a link in it: in the temporary tab of the other half,
   * or where it is open already. The user stays in the text.
   */
  openBeside(path: string): Promise<void> {
    const open = async (): Promise<void> => {
      const from = this.half;
      this.leavesFocus = true;
      try {
        await this.openPath(path, true, "ifNew");
      } finally {
        this.leavesFocus = false;
      }
      this.use(from);
    };
    return this.command(open, { focuses: false, isBrief: true });
  }

  /**
   * Opens the tabs of a project as they were left. Only the file that shows is read; the
   * others are when they show.
   */
  restore({ tabs, active, beside }: TabRecords): Promise<void> {
    return this.command(async () => {
      const identities = await Promise.all(tabs.map((t) => (t.view === "cards" ? t.path : this.backend.identity(t.path))));
      const known = this.texts;
      const textOf = ({ path, half, spot }: TabRecord, i: number): [TextTab<D>, isNew: boolean] => {
        const identity = identities[i] ?? path;
        const open = known.find((t) => t.file.has(identity));
        if (open) return [open, false];
        const text = this.make(undefined, half);
        text.file.expect(path, identity);
        text.asleep = { spot };
        known.push(text);
        return [text, true];
      };
      const made: Array<Tab<D> | undefined> = tabs.map((record, i) => {
        if (record.view) return undefined;
        const [text, isNew] = textOf(record, i);
        text.temporary ||= isNew && record.temporary;
        return isNew ? text : undefined;
      });
      // Then the views, whose files may have no tab of their own.
      for (const [i, record] of tabs.entries()) {
        if (!record.view) continue;
        if (record.view === "cards") {
          made[i] = this.makeCards(record.path, record.half);
          continue;
        }
        const [text] = textOf(record, i);
        if (![...this.tabs, ...made].some((t) => t !== undefined && t.view === record.view && t.text === text)) made[i] = this.makeView(text, record.half);
      }
      // Together: with only some of them a half could be empty, which would close it.
      this.tabs.push(...made.filter((t) => t !== undefined));
      // The one that was used is not among them if it had no file.
      const first = made[active] ?? made[beside] ?? this.tabs[0];
      const second = first && (made.find((t, i) => t && t.half !== first.half && i === beside) ?? this.row(otherThan(first.half))[0]);
      this.emit();
      if (first) this.half = first.half;
      for (const tab of [second, first]) if (tab) await this.showNear(tab.half, this.row(tab.half).indexOf(tab));
    }, BRIEF);
  }

  /** The tabs with a file, to restore them later. */
  records(): TabRecords {
    const pathOf = (tab: Tab<D>): string | null => (tab.view === "cards" ? tab.folder : tab.text.state.path);
    const named = this.inOrder().filter((t) => pathOf(t) !== null);
    const record = (tab: Tab<D>): TabRecord => ({
      path: pathOf(tab) ?? "",
      half: tab.half,
      temporary: tab.temporary,
      spot: tab.view ? null : tab.asleep ? tab.asleep.spot : tab.document.spot,
      ...(tab.view && { view: tab.view }),
    });
    const placeOf = (tab: Tab<D> | null): number => (tab ? named.indexOf(tab) : -1);
    return { tabs: named.map(record), active: placeOf(this.active), beside: placeOf(this.shown[otherThan(this.half)]) };
  }

  /** Those of the left half first. */
  private inOrder(): Array<Tab<D>> {
    return [...this.row(0), ...this.row(1)];
  }

  /** Opens text that has no file, in place of the shown text if that has none either. */
  openText(text: string): Promise<void> {
    return this.command(async () => {
      if (this.active?.view !== null || this.active.state.path !== null) await this.addUntitled();
      await this.active?.text?.file.openText(text);
    });
  }

  /**
   * Opens text from before a crash, as unsaved, in the tab of its file if there is one. False
   * if that was not possible, or if it could not be kept for another crash.
   */
  async restoreCopy(copy: Copy): Promise<boolean> {
    let isKept = false;
    await this.command(async () => {
      const identity = copy.path === null ? null : await this.backend.identity(copy.path);
      const open = identity === null ? undefined : this.texts.find((t) => t.file.has(identity));
      if (open && !open.asleep && !open.file.isSafe) {
        // It has been written in since: the text goes beside it, without the file.
        const name = this.freeName(`${copy.name} (restored)`);
        const tab = this.make(name);
        isKept = await tab.file.restore({ ...copy, path: null, name, version: null }, () => this.add(tab));
        return;
      }
      const tab = open ?? this.make(copy.path === null ? this.freeName(copy.name) : undefined);
      isKept = await tab.file.restore(copy, async () => {
        if (!open) return this.add(tab);
        tab.asleep = null;
        await this.showText(tab);
      });
    });
    return isKept;
  }

  /**
   * Shows the details of a file, by its tab, in a tab of their own; from there, its text.
   * `across`: in the half that is not used now.
   */
  showDetails(id = this.active?.id, across = false): Promise<void> {
    return this.command(async () => {
      const tab = this.find(id);
      if (!tab) return;
      const { text } = tab;
      if (!text) return;
      if (tab.view === "details") {
        await this.showText(text, tab.half);
        return;
      }
      const half = across ? otherThan(tab.half) : tab.half;
      const open = this.tabs.find((t) => t.view === "details" && t.text === text);
      if (!open) await this.add(this.makeView(text, half));
      else if (across && open.half !== half && this.canMoveAcross(open.id)) await this.moveNow(open);
      else await this.activate(open);
    }, BRIEF);
  }

  /** Shows the text of the document that a view is about. */
  showTextOf(id: number): Promise<void> {
    return this.command(async () => {
      const tab = this.find(id);
      if (!tab?.text) return;
      const { text } = tab;
      text.notes = true;
      if (this.shown[text.half] === text) this.display(text.half, text);
      await this.showText(text, tab.half);
    }, BRIEF);
  }

  /** Shows the profile of an entry in the place of its text, or the text again (`notes`). */
  showProfile(id: number, notes = false): Promise<void> {
    return this.command(async () => {
      const text = this.find(id)?.text;
      if (!text || text.notes === notes) return;
      text.notes = notes;
      if (this.shown[text.half] === text) this.display(text.half, text);
    }, BRIEF);
  }

  /**
   * Shows the cards of a folder, by its path on disk: in the tab that has them, or else in the
   * shown one if that has cards. `isInside`: from the cards themselves, which stay where they are.
   */
  showCards(folder: string, isInside = false): Promise<void> {
    return this.command(async () => {
      const { active } = this;
      const cards = (t: Tab<D>): t is CardsTab<D> => t.view === "cards" && t.folder === folder;
      const open = isInside ? undefined : (this.row(this.half).find(cards) ?? this.tabs.find(cards));
      if (open) await this.activate(open);
      else if (active?.view === "cards") {
        await this.leaveText(active);
        active.folder = folder;
        this.emit();
      } else await this.add(this.makeCards(folder, this.half));
    }, BRIEF);
  }

  /**
   * Opens the document at `path` behind the cards of a tab, or none, in place of the one that
   * was there. That one is saved. False if another command runs: it is to be tried again.
   */
  async attach(id: number, path: string | null): Promise<boolean> {
    let ran = false;
    const isAttached = (): boolean => {
      const tab = this.find(id);
      return tab?.view !== "cards" || (tab.text?.state.path ?? null) === path;
    };
    if (isAttached()) return true;
    await this.command(async () => {
      ran = true;
      const tab = this.find(id);
      if (tab?.view !== "cards" || isAttached()) return;
      const text = path === null ? null : await this.openBehind(path, tab.half);
      if (tab.text === text) return;
      await this.leaveText(tab);
      tab.text = text;
      if (text) this.setDefaults(text);
      this.emit();
      // The user may be writing the abstract of the new card already, or read why it did not open.
    }, { focuses: false, isBrief: true, endsInput: false, clears: false });
    return ran;
  }

  /** A document without a tab of its own, or the one that is open. Null if it cannot be read. */
  private async openBehind(path: string, half: Half): Promise<TextTab<D> | null> {
    const identity = await this.backend.identity(path).catch(() => path);
    const open = this.texts.find((t) => t.file.has(identity));
    const nothing = async (): Promise<void> => {};
    if (open) return !open.asleep || (await this.wake(open, nothing)) ? open : null;
    const text = this.make(undefined, half);
    try {
      await text.file.read(path, nothing);
      return text;
    } catch {
      // Opening the card says why.
      this.discard(text);
      return null;
    }
  }

  /** Takes the document away from the cards of a tab. What cannot be saved gets a tab of its own. */
  private async leaveText(tab: CardsTab<D>): Promise<void> {
    const { text } = tab;
    if (!text) return;
    const isShown = this.tabs.some((t) => t !== tab && t.text === text);
    if (!isShown) await text.file.saveQuietly();
    tab.text = null;
    if (isShown) return;
    // Another program can have deleted a file in which nothing was written.
    const { state } = text;
    if (text.file.isSafe || (state.conflict === "missing" && !state.dirty)) {
      this.discard(text);
      return;
    }
    text.half = tab.half;
    text.temporary = false;
    this.tabs.splice(this.tabs.indexOf(tab) + 1, 0, text);
  }

  /** The document that a tab shows, or whose details it shows. */
  documentOf(id: number): D | undefined {
    return this.find(id)?.text?.document;
  }

  show(id: number): Promise<void> {
    return this.command(async () => {
      const tab = this.find(id);
      if (tab) await this.activate(tab);
    }, BRIEF);
  }

  nextTab(): Promise<void> {
    return this.step(1);
  }

  previousTab(): Promise<void> {
    return this.step(-1);
  }

  /** Whether a tab can go to the other half: not if it would only leave its own empty. */
  canMoveAcross(id = this.active?.id): boolean {
    const tab = this.find(id);
    return tab !== undefined && (this.row(otherThan(tab.half)).length > 0 || this.row(tab.half).length > 1);
  }

  /**
   * Moves a tab, or the one that is shown, to the other half and shows it there, at that
   * place in the row or at its end.
   */
  moveAcross(id = this.active?.id, index?: number): Promise<void> {
    return this.command(async () => {
      const tab = this.find(id);
      if (tab && this.canMoveAcross(tab.id)) await this.moveNow(tab, index);
    }, BRIEF);
  }

  private async moveNow(tab: Tab<D>, index = this.tabs.length): Promise<void> {
    const from = tab.half;
    const to = otherThan(from);
    const at = this.row(from).indexOf(tab);
    const wasShown = this.shown[from] === tab;
    if (wasShown) {
      this.shown[from] = null;
      this.setPage(from, null, false);
    }
    // The user has put it there, so it stays.
    tab.temporary = false;
    tab.half = to;
    this.half = to;
    const rest = this.tabs.filter((t) => t !== tab);
    const row = rest.filter((t) => t.half === to);
    row.splice(index, 0, tab);
    this.tabs = [...rest.filter((t) => t.half === from), ...row];
    if (wasShown && this.row(from).length > 0) await this.showNear(from, at);
    // The file of an unread one could be gone, and the row empty.
    if (!(await this.activate(tab)) && !this.shown[tab.half]) await this.showNear(tab.half, 0);
  }

  /** Closes a tab, or the one that is shown. Saves or asks first. */
  closeTab(id = this.active?.id): Promise<void> {
    return this.command(async () => {
      const tab = this.find(id);
      if (!tab) return;
      const { text } = tab;
      if (!text) return this.remove(tab);
      // As long as something else shows the document, nothing gets lost.
      const isLast = this.tabs.every((t) => t === tab || t.text !== text);
      if (isLast && !(await text.file.mayClose())) return;
      await this.remove(tab);
    });
  }

  /**
   * Closes all tabs, after saving or asking. False if the user cancelled, or while another
   * command runs. `before` is called when nothing can stop it any more.
   */
  async closeAll(before: () => void): Promise<boolean> {
    let closed = false;
    await this.command(async () => {
      if (!(await this.settleOrResume())) return;
      closed = true;
      before();
      const { texts } = this;
      this.tabs = [];
      for (const half of [1, 0] as const) {
        this.shown[half] = null;
        this.setPage(half, null, false);
      }
      this.emit();
      for (const text of texts) this.discard(text);
    });
    return closed;
  }

  save(id = this.active?.id): Promise<void> {
    return this.command(async () => this.find(id)?.text?.file.save());
  }

  saveAs(id = this.active?.id): Promise<void> {
    return this.command(async () => {
      const tab = this.find(id);
      const text = tab?.text;
      if (!text) return;
      const { path } = text.state;
      await text.file.saveAs();
      if (text.state.path !== path) this.keep(tab.id);
    });
  }

  /** Answers a conflict of the shown file that autosave found. */
  resolve(id = this.active?.id): Promise<void> {
    return this.command(async () => this.find(id)?.text?.file.resolve());
  }

  /** Runs `work` with autosave of the shown document and all commands off. */
  undisturbed(work: () => Promise<void>): Promise<void> {
    return this.command(async () => this.active?.text?.file.undisturbed(work));
  }

  /**
   * Whether the window may close. Saves everything, or asks about it. `last` runs when all
   * is saved; what is written in meanwhile is saved after it.
   */
  async mayClose(last?: () => Promise<void>): Promise<boolean> {
    let may = false;
    await this.command(async () => {
      may = await this.settleOrResume(last);
      // What the user has given up must not come back at the next start.
      if (may) await Promise.all(this.texts.map((t) => t.file.dropCopy()));
    });
    return may;
  }

  /**
   * Saves the open files in the folder `root` that can be saved without asking, before
   * something is worked out from what is on disk. The focus stays where it is.
   */
  async saveIn(root: string): Promise<void> {
    if (this.texts.every((tab) => tab.asleep || tab.file.isSafe)) return;
    await this.command(async () => {
      const identity = await this.backend.identity(root).catch(() => root);
      const open = this.texts.filter((tab) => !tab.asleep && tab.file.within(root, identity) !== null);
      for (const tab of open) await tab.file.saveQuietly();
    }, { focuses: false });
  }

  /**
   * Runs an operation that renames, moves or deletes the files and folders at `paths`. The
   * open files among them are saved first, or asked about, and autosave waits. Then their
   * tabs follow them, or close if the file is gone. `settled` is called right before that.
   * The focus stays where the page leaves it.
   *
   * Links in the other open files of the project in the folder `root` can change too, and
   * those in it at `changed` do. `run` gets what links name in open documents.
   *
   * `endsInput`: what is being typed counts first. Not if the operation is itself about what
   * was typed, and the user goes on: half a word would be taken.
   *
   * False if the user cancelled, or while another command runs: `run` was not called.
   * Throws what `run` throws.
   */
  async relocate(
    paths: readonly string[],
    root: string,
    run: (names: string[]) => Promise<Relocated>,
    settled: () => void,
    changed: readonly string[] = [],
    endsInput = true,
  ): Promise<boolean> {
    let ran = false;
    let failure: { error: unknown } | undefined;
    await this.command(async () => {
      const [rootIdentity, ...identities] = await Promise.all([
        this.backend.identity(root).catch(() => root),
        ...paths.map((p) => this.identityOfItem(p)),
      ]);
      const placeOf = (tab: TextTab<D>): { at: string; rest: string } | null => {
        for (const [i, at] of paths.entries()) {
          const rest = tab.file.within(at, identities[i] ?? at);
          if (rest !== null) return { at, rest };
        }
        return null;
      };
      const held: Array<{ tab: TextTab<D>; at: string; rest: string }> = [];
      const linked: Array<TextTab<D>> = [];
      // Each is read as soon as it is held, so that what another program changes from then on
      // shows, also while the user is asked about the next. None waits for another.
      const reads: Array<Promise<void>> = [];
      try {
        for (const tab of this.texts) {
          if (!placeOf(tab)) continue;
          if (!(await tab.file.hold())) return;
          // Asked again: the user may have saved the text as another file.
          const place = placeOf(tab);
          if (place) {
            held.push({ tab, ...place });
            reads.push(tab.file.readHeld());
          } else tab.file.release();
        }
        // Lexi changes no links in a file outside the project that one in it only leads to.
        const isOurs = (tab: TextTab<D>): boolean => tab.file.isReallyIn(rootIdentity);
        const isMoving = (tab: TextTab<D>): boolean => held.some((h) => h.tab === tab);
        const changing = new Set(changed);
        for (const tab of this.texts) {
          const place = tab.file.within(root, rootIdentity);
          if (tab.asleep || isMoving(tab) || place === null || !isOurs(tab)) continue;
          const canChange = changing.has(place) || tab.file.linkNames.length > 0;
          if (canChange && (await tab.file.holdForLinks())) {
            linked.push(tab);
            reads.push(tab.file.readHeld());
          }
        }
        await Promise.all(reads);
        const open = [...held.map((h) => h.tab), ...linked].filter((tab) => !tab.asleep);
        const names = new Set(open.filter(isOurs).flatMap((tab) => tab.file.linkNames));
        const ours = new Set(held.filter((h) => isOurs(h.tab)).map((h) => h.tab));
        ran = true;
        const { moves, links, moment = null, along = () => null } = await run([...names]);
        const gone = new Set<TextTab<D>>();
        // Read at the same time, and taken over in this order.
        const follow: Array<Promise<() => void>> = [];
        for (const tab of linked) {
          const more = along(tab.state.path ?? "");
          if (links.length > 0 || more) follow.push(tab.file.followed(null, links, null, more));
        }
        for (const { tab, at, rest } of held) {
          const to = moves.get(at);
          if (to === null) gone.add(tab);
          else {
            const now = to === undefined ? null : rest === "" ? to : fullPath(to, rest);
            const names = moment?.isIn(rest === "" ? at : fullPath(at, rest)) ? moment.names : null;
            const more = ours.has(tab) ? along(rest === "" ? at : fullPath(at, rest)) : null;
            follow.push(tab.file.followed(now, ours.has(tab) ? links : [], names, more));
          }
        }
        const moved = await Promise.all(follow);
        // The user goes on writing meanwhile: what an input method has not given yet would be
        // lost when the page is drawn. From here on nothing comes in between.
        while (open.some((tab) => tab.document.composing)) {
          for (const tab of open) await tab.document.finishComposition();
        }
        const empty = this.moveCards(moves);
        settled();
        for (const move of moved) move();
        this.emit();
        if (gone.size + empty.size > 0) await this.removeAll(gone, empty);
      } catch (error) {
        failure = { error };
      } finally {
        await Promise.all(reads);
        const open = new Set(this.texts);
        for (const tab of [...held.map((h) => h.tab), ...linked]) if (open.has(tab)) tab.file.release();
      }
    }, { focuses: false, endsInput });
    if (failure) throw failure.error;
    return ran;
  }

  /** Lets cards follow their folders. Returns the tabs whose folder is gone. */
  private moveCards(moves: Moves): Set<Tab<D>> {
    const gone = new Set<Tab<D>>();
    // The nearest first: that is where a folder in another one went.
    const nearest = [...moves].sort(([a], [b]) => b.length - a.length);
    for (const tab of this.tabs) {
      if (tab.view !== "cards") continue;
      const move = nearest.find(([at]) => pathAfter(tab.folder, at, "") !== null);
      if (!move) continue;
      const [at, to] = move;
      if (to === null) gone.add(tab);
      else tab.folder = pathAfter(tab.folder, at, to) ?? tab.folder;
    }
    return gone;
  }

  /**
   * To call when another program may have changed something on disk: the open files go along
   * (`DocumentFile.look`), after the running command if there is one. `appeared` are the
   * files that other programs have made lately.
   */
  async look(appeared: readonly string[]): Promise<void> {
    // Those of a look that has not been done yet count however long it had to wait.
    this.appeared = this.lookAfter ? [...new Set([...this.appeared, ...appeared])] : appeared;
    this.lookAfter = true;
    if (this.looking) return;
    this.looking = true;
    try {
      while (this.lookAfter && !this.busy) {
        this.lookAfter = false;
        const files = this.appeared;
        // Those not read yet are when they show.
        for (const tab of this.texts.filter((t) => !t.asleep)) {
          if (!this.busy && (await tab.file.look(files))) continue;
          if (this.busy) {
            // When the command is done.
            void this.look(files);
            break;
          }
          clearTimeout(this.timer);
          this.timer = setTimeout(() => void this.look(files), LOOK_AGAIN_MS);
        }
      }
    } finally {
      this.looking = false;
    }
  }

  /** The identity of a file or folder itself: that of a link is what it points to. */
  private async identityOfItem(path: string): Promise<string> {
    const name = fileName(path);
    return fullPath(await this.backend.identity(path.slice(0, path.length - name.length)), name);
  }

  /**
   * Runs a change on the document of the file at `path`, wherever its tab is, and saves it. The
   * change returns why it was not possible, if so. False if the file is not open, or has not
   * been read yet.
   */
  async changeDocument(path: string, change: (document: D) => Promise<string | null>): Promise<string | null | false> {
    const identity = await this.backend.identity(path).catch(() => path);
    const tab = this.texts.find((t) => !t.asleep && t.file.within(path, identity) === "");
    if (!tab) return false;
    const { revision } = tab.document;
    const error = await change(tab.document);
    if (tab.document.revision !== revision) tab.file.saveSoon();
    return error;
  }

  // These need no waiting.

  /** Makes a temporary tab one that stays. */
  keep(id: number): void {
    const tab = this.find(id);
    if (!tab?.temporary) return;
    tab.temporary = false;
    this.emit();
  }

  /** Moves a tab to another place in its row. */
  move(id: number, index: number): void {
    const tab = this.find(id);
    if (!tab || this.row(tab.half).indexOf(tab) === index) return;
    const row = this.row(tab.half).filter((t) => t !== tab);
    row.splice(index, 0, tab);
    this.tabs = [...this.row(otherThan(tab.half)), ...row];
    this.emit();
  }

  /** The user goes on in that half: the commands are about it from now on. */
  use(half: Half): void {
    if (half === this.half || this.row(half).length === 0) return;
    // A value being typed for the document that was used until now.
    this.commitField();
    this.half = half;
    this.emit();
  }

  /** To call when the style that the files follow may have changed, or which files are entries. */
  restyle(): void {
    for (const text of this.texts) this.setDefaults(text);
    if (this.shown.some((tab, half) => this.pageOf(tab) !== this.paged[half])) this.emit();
  }

  private setDefaults({ document, state }: TextTab<D>): void {
    document.setDefaults(this.defaultsFor(state.path));
  }

  dismissMessage(): void {
    if (this.message !== null) {
      this.message = null;
      this.emit();
    } else this.active?.text?.file.dismissMessage();
  }

  // Opening

  private async addUntitled(): Promise<void> {
    await this.add(this.make(this.freeName(NO_FILE.name)));
  }

  /** The name, with a number if a tab has it already. */
  private freeName(name: string): string {
    const names = new Set(this.texts.map((t) => t.state.name));
    let free = name;
    for (let n = 2; names.has(free); n++) free = `${name} ${n}`;
    return free;
  }

  /** `across`: in the half that is not used now; `ifNew`: unless it is open in this one. */
  private async openPath(path: string, temporary: boolean, across: boolean | "ifNew" = false): Promise<void> {
    const half = across && this.tabs.length > 0 ? otherThan(this.half) : this.half;
    const identity = await this.backend.identity(path);
    const open = this.texts.find((t) => t.file.has(identity));
    if (open && !this.tabs.includes(open)) {
      open.temporary = temporary && !open.state.dirty && !open.state.conflict;
      await this.showText(open, half);
      return;
    }
    if (open) {
      if (!temporary) this.keep(open.id);
      if (across === true && open.half !== half && this.canMoveAcross(open.id)) await this.moveNow(open);
      else await this.activate(open);
      return;
    }
    const tab = this.make(undefined, half);
    tab.temporary = temporary;
    try {
      await tab.file.read(path, () => this.add(tab));
    } catch (error) {
      if (this.tabs.includes(tab)) throw error;
      this.discard(tab);
      this.message = `${fileName(path)} could not be opened: ${reason(error)}`;
      this.emit();
    }
  }

  private makeView(text: TextTab<D>, half: Half): ViewTab<D> {
    return { id: ++this.lastId, view: "details", text, half, temporary: false };
  }

  private makeCards(folder: string, half: Half): CardsTab<D> {
    return { id: ++this.lastId, view: "cards", text: null, folder, half, temporary: false };
  }

  private make(name?: string, half = this.half): TextTab<D> {
    const document = this.create();
    const file = new DocumentFile(
      document,
      this.backend,
      async (question) => {
        // The user must see what the question is about: the text, or its view if that is all.
        const seen = this.tabs.includes(tab) ? tab : this.tabs.find((t) => t.text === tab);
        if (this.active?.text !== tab && seen) await this.activate(seen);
        return this.ask(question);
      },
      (state) => {
        tab.state = state;
        // What was written in stays. So does text that is no longer on disk.
        if (state.dirty || state.conflict) tab.temporary = false;
        this.emit();
      },
      name,
      (identity) => this.texts.some((t) => t !== tab && t.file.has(identity)),
      (copy) => (copy ? this.copies.keep(tab.id, copy) : this.copies.drop(tab.id)),
      () => this.active === tab,
    );
    const state = { ...NO_FILE, ...(name !== undefined && { name }) };
    const tab: TextTab<D> = {
      id: ++this.lastId,
      view: null,
      half,
      document,
      file,
      state,
      temporary: false,
      asleep: null,
      notes: false,
      get text() {
        return tab;
      },
    };
    document.onChange = () => file.documentChanged();
    return tab;
  }

  /**
   * Puts a new tab behind the shown one of its half and shows it. It takes the place of a
   * temporary tab there if it is one itself, and of an untitled one that nobody has written in.
   */
  private async add(tab: Tab<D>): Promise<void> {
    await this.endInput();
    const active = this.shown[tab.half];
    const row = this.row(tab.half);
    // Asked only now: it may have been written in while the file was read.
    const old = tab.temporary ? row.find((t) => t.temporary) : undefined;
    const unused = active && tab.text !== active && (tab.view === "cards" || tab.text.state.path !== null) && this.isUnused(active) ? active : undefined;
    const replaced = old ?? unused;
    const beside = replaced ?? active ?? row.at(-1);
    const index = beside ? this.tabs.indexOf(beside) : this.tabs.length - 1;
    this.tabs.splice(replaced ? index : index + 1, replaced ? 1 : 0, tab);
    this.half = tab.half;
    this.display(tab.half, tab);
    if (replaced) this.letGo(replaced);
  }

  private isUnused(tab: Tab<D>): boolean {
    return tab.view === null && tab.state.path === null && tab.file.isSafe && tab.document.markdown() === "";
  }

  // Showing

  private find(id: number | undefined): Tab<D> | undefined {
    return this.tabs.find((t) => t.id === id);
  }

  private step(by: number): Promise<void> {
    return this.command(async () => {
      const row = this.row(this.half);
      const count = row.length;
      // Without a shown one, the next is the first and the previous the last.
      const at = this.active ? row.indexOf(this.active) : by > 0 ? -1 : count;
      const tab = row[(at + by + count) % count];
      if (tab) await this.activate(tab);
    }, BRIEF);
  }

  /** Shows a tab and goes to its half. False if its file had to be read and could not be. */
  private async activate(tab: Tab<D>): Promise<boolean> {
    if (tab === this.active) return true;
    if (tab.half !== this.half) {
      await this.endInput();
      this.half = tab.half;
      if (tab === this.shown[tab.half]) {
        this.emit();
        return true;
      }
    }
    return this.bring(tab);
  }

  /** Shows the text of a document, with a tab for it in `half` if only a view has shown it so far. */
  private async showText(text: TextTab<D>, half = this.half): Promise<boolean> {
    if (this.tabs.includes(text)) return this.activate(text);
    // Without a tab it has not followed what happened to the halves.
    text.half = half;
    if (text.asleep) return this.wake(text, () => this.add(text));
    await this.add(text);
    return true;
  }

  /** Shows a tab in its half, whichever half is used. */
  private async bring(tab: Tab<D>): Promise<boolean> {
    if (tab.text?.asleep) {
      return this.wake(tab.text, async () => {
        await this.endInput();
        this.display(tab.half, tab);
      });
    }
    await this.endInput();
    this.display(tab.half, tab);
    return true;
  }

  /** Reads the file of a tab, and then lets `show` show it. */
  private async wake(tab: TextTab<D>, show: () => Promise<void>): Promise<boolean> {
    const path = tab.state.path ?? "";
    try {
      await tab.file.read(path, async () => {
        if (tab.asleep?.spot) tab.document.comeBackTo(tab.asleep.spot);
        tab.asleep = null;
        await show();
      });
      return true;
    } catch (error) {
      if (!tab.asleep) throw error;
      this.message = `${fileName(path)} could not be opened: ${reason(error)}`;
      // A drive that is away may come back; a deleted file does not.
      if (error instanceof FileError && error.kind === "missing") {
        this.tabs = this.tabs.filter((t) => t.text !== tab);
        this.discard(tab);
      }
      this.emit();
      return false;
    }
  }

  /** Shows the tab at a place in the row of a half, or the nearest one whose file can be read. */
  private async showNear(half: Half, index: number): Promise<void> {
    const row = this.row(half);
    for (const tab of [...row.slice(index), ...row.slice(0, index).reverse()]) {
      if (!tab.text?.asleep) return this.display(tab.half, tab);
      // Nothing may be typed into the old document while the file is read.
      this.display(tab.half, null);
      if (await this.bring(tab)) return;
    }
    // The half may have closed meanwhile, and what the other one showed is here now.
    const shown = this.shown[half];
    if (!shown || !this.tabs.includes(shown)) this.display(half, null);
  }

  private display(half: Half, tab: Tab<D> | null): void {
    this.shown[half] = tab;
    if (tab?.text) this.setDefaults(tab.text);
    this.setPage(half, this.pageOf(tab), half === this.half && !this.leavesFocus);
    this.emit();
  }

  /** A half without tabs goes: what is in the right one moves to the left. */
  private closeEmptyHalf(): void {
    if (this.row(1).length === 0) this.half = 0;
    else if (this.row(0).length === 0) {
      const tab = this.shown[1];
      if (this.shown[0]) this.setPage(0, null, false);
      this.setPage(1, null, false);
      // The one that shows may be about to close, and is no longer in the row.
      for (const t of tab ? [...this.tabs, tab] : this.tabs) t.half = 0;
      this.shown = [tab, null];
      this.half = 0;
      this.setPage(0, this.pageOf(tab), true);
    }
  }

  /** Text that is still being written belongs to the document that is shown now. */
  async endInput(): Promise<void> {
    await this.active?.text?.document.finishComposition();
    this.commitField();
  }

  private commitField(): void {
    const { active } = this;
    if (active?.text && active.view !== "cards") active.text.document.commitField();
    // It may be the abstract of a folder, on its card or beside it.
    else if (active) this.pages[active.half].commitField?.();
  }

  /** Waits until no command runs, however long it takes. */
  async whenFree(): Promise<void> {
    while (this.busy) await this.ended;
  }

  // Closing

  private async remove(tab: Tab<D>): Promise<void> {
    const index = this.row(tab.half).indexOf(tab);
    this.tabs = this.tabs.filter((t) => t !== tab);
    if (tab === this.shown[tab.half]) await this.showNear(tab.half, index);
    else this.emit();
    this.letGo(tab);
  }

  /** To call when a tab is out of its row: its document goes too, unless something shows it. */
  private letGo({ text }: Tab<D>): void {
    if (text && !this.texts.includes(text)) this.discard(text);
  }

  /** Closes the tabs of files that are gone, without asking, and those of `empty`. */
  private async removeAll(gone: ReadonlySet<TextTab<D>>, empty: ReadonlySet<Tab<D>>): Promise<void> {
    // The cards of a folder stay when one of its files goes.
    const behind = this.tabs.flatMap((t) => (t.view === "cards" && t.text && !gone.has(t.text) && empty.has(t) ? t.text : []));
    for (const tab of this.tabs) if (tab.view === "cards" && tab.text && gone.has(tab.text)) tab.text = null;
    const isGone = (tab: Tab<D>): boolean => empty.has(tab) || (tab.text !== null && gone.has(tab.text));
    const places = this.shown.map((shown) => {
      const row = shown ? this.row(shown.half) : [];
      return { shown, index: row.slice(0, shown ? row.indexOf(shown) : 0).filter((t) => !isGone(t)).length };
    });
    this.tabs = this.tabs.filter((t) => !isGone(t));
    // The half that is used last, as it gets the focus.
    for (const { shown, index } of this.half === 0 ? places.reverse() : places) {
      if (shown && isGone(shown)) await this.showNear(shown.half, index);
    }
    this.emit();
    for (const tab of gone) this.discard(tab);
    for (const text of behind) if (!this.texts.includes(text)) this.discard(text);
  }

  private discard(tab: TextTab<D>): void {
    void tab.file.dropCopy();
    this.release(tab);
  }

  private release(tab: TextTab<D>): void {
    tab.file.destroy();
    tab.document.destroy();
  }

  private async settleOrResume(last?: () => Promise<void>): Promise<boolean> {
    const may = await this.settleAll(last);
    if (!may) for (const text of this.texts) text.file.resume();
    return may;
  }

  private async settleAll(last?: () => Promise<void>): Promise<boolean> {
    /** The user gave these up, as they were then. */
    const givenUp = new Map<TextTab<D>, number>();
    const isDone = (tab: TextTab<D>): boolean => tab.file.isSafe || givenUp.get(tab) === tab.document.revision;
    let tab = this.texts[0];
    for (;;) {
      if (tab) {
        if (!(await tab.file.mayClose())) return false;
        if (!tab.file.isSafe) givenUp.set(tab, tab.document.revision);
      } else if (last) {
        await last();
        last = undefined;
      } else return true;
      // What was started in the shown document meanwhile counts as a change to it.
      await this.endInput();
      // Again if one was written in while another was saved.
      tab = this.texts.find((t) => !isDone(t));
    }
  }

  /**
   * `focuses`: the page gets the focus afterwards. `isBrief`: it never waits for the user, so
   * a command given meanwhile runs after it. Without that a key would be lost: the file of a
   * double click already shows while its second click is still under way. `endsInput`: what is
   * being typed counts first. `clears`: a message about what went wrong before goes.
   */
  private async command(run: () => Promise<void>, { focuses = true, isBrief = false, endsInput = true, clears = true } = {}): Promise<void> {
    if (this.brief) {
      if (this.waiting) return;
      this.waiting = true;
      // Another brief one may have come first.
      while (this.brief) await this.brief;
      this.waiting = false;
    }
    if (this.busy) return;
    this.busy = true;
    let done = (): void => {};
    this.ended = new Promise((resolve) => (done = resolve));
    if (isBrief) this.brief = this.ended;
    const shown = this.active;
    const view = shown && this.viewOf(shown);
    try {
      if (clears && this.message !== null) {
        this.message = null;
        this.emit();
      }
      if (endsInput) await this.endInput();
      await run();
    } catch (error) {
      this.message = reason(error);
      this.emit();
    } finally {
      this.busy = false;
      this.brief = null;
      done();
      // Another document is there to be written in. Otherwise the find bar may keep it.
      if (focuses) {
        const now = this.active && this.viewOf(this.active);
        if (now) this.focusView(this.half, this.active !== shown || now !== view);
        else if (this.active === shown && now === view) shown?.text?.document.returnFocus();
        else this.active?.text?.document.focus();
      }
      if (this.lookAfter) void this.look(this.appeared);
    }
  }

  private emit(): void {
    this.closeEmptyHalf();
    // A file may have gone into the Compendium or out of it.
    for (const half of [0, 1] as const) {
      const document = this.pageOf(this.shown[half]);
      if (document !== this.paged[half]) this.setPage(half, document, false);
    }
    // Or into the project.
    this.restyle();
    const states = new Map(
      this.inOrder().map((t): [Tab<D>, TabState] => [
        t,
        {
          id: t.id,
          half: t.half,
          view: this.viewOf(t),
          notes: t.view !== "cards" && t.text.notes && this.hasProfile(t.text),
          folder: t.view === "cards" ? t.folder : null,
          file: t.text?.state ?? NO_FILE,
          temporary: t.temporary,
        },
      ]),
    );
    const halfState = (half: Half): HalfState => {
      const shown = this.shown[half];
      return { tabs: [...states.values()].filter((t) => t.half === half), active: (shown && states.get(shown)) ?? null };
    };
    const halves = [halfState(0), halfState(1)] as const;
    this.onState({
      tabs: [...states.values()],
      active: halves[this.half].active,
      halves,
      half: this.half,
      picking: this.picking || this.texts.some((t) => t.state.picking),
      message: this.message,
    });
  }
}
