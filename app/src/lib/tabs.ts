// The tabs above the page (M3_PLAN section 3.3): which documents are open and which one
// the page shows. New, Open and the commands for the shown file go through here, one at a
// time. Each tab has its own document and file (files.ts).
//
// Nothing here knows Tauri, Svelte or the engine, so the rules are tested without them
// (tabs.test.ts).

import {
  DocumentFile,
  FileError,
  fileName,
  NO_FILE,
  reason,
  type Ask,
  type DocumentView,
  type FileBackend,
  type FileState,
} from "./files";
import { fullPath } from "./project";
import { NO_COPIES, type Copy, type CopyStore } from "./recovery";
import type { StyleValues } from "./engine";
import type { Spot, TabRecord, TabRecords } from "./session";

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

/** The page, which shows one document or none, and puts the focus in it. */
export interface TabPage<D> {
  show(document: D | null): void;
}

export interface TabState {
  readonly id: number;
  readonly file: FileState;
  /** The next file clicked in the Explorer replaces it. */
  readonly temporary: boolean;
}

export interface TabsState {
  readonly tabs: readonly TabState[];
  /** The tab the page shows. */
  readonly active: TabState | null;
  /** One of the system's file dialogs is open. */
  readonly picking: boolean;
  /** Why a file could not be opened, until the next command. */
  readonly message: string | null;
}

/** How soon a file is looked at again if an input method was writing in it. */
export const LOOK_AGAIN_MS = 1_000;

export const NO_TABS: TabsState = { tabs: [], active: null, picking: false, message: null };

/** Where the files and folders of an operation are now; null if one is gone. */
export type Moves = ReadonlyMap<string, string | null>;

interface Tab<D> {
  readonly id: number;
  readonly document: D;
  readonly file: DocumentFile;
  state: FileState;
  temporary: boolean;
  /** Its file is read when it shows for the first time. This is how it was left. */
  asleep: { spot: Spot | null } | null;
}

export class Tabs<D extends TabDocument> {
  private tabs: Array<Tab<D>> = [];
  private active: Tab<D> | null = null;
  private lastId = 0;
  private picking = false;
  private message: string | null = null;
  /** A command is running, perhaps waiting for an answer. Others are ignored. */
  private busy = false;
  /** The open files are being compared with those on disk. */
  private looking = false;
  /** That is to be done again. */
  private lookAfter = false;
  /** The files that other programs have made lately, for the next or the running look. */
  private appeared: readonly string[] = [];
  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor(
    private readonly page: TabPage<D>,
    /** Makes an empty document. */
    private readonly create: () => D,
    private readonly backend: FileBackend,
    private readonly ask: Ask,
    private readonly onState: (state: TabsState) => void,
    /** For after a crash. */
    private readonly copies: CopyStore = NO_COPIES,
    /** The style that a file follows, or a text without one. */
    private readonly defaultsFor: (path: string | null) => StyleValues = () => ({}),
  ) {}

  destroy(): void {
    clearTimeout(this.timer);
    // Not `discard`: nobody has decided about the text.
    for (const tab of this.tabs) this.release(tab);
    this.tabs = [];
    this.active = null;
  }

  // Commands. Each does nothing while another one is running.

  newFile(): Promise<void> {
    return this.command(() => this.addUntitled());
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
   * tab it stays only until the next one is opened there.
   */
  openNamed(path: string, temporary = false): Promise<void> {
    return this.command(() => this.openPath(path, temporary));
  }

  /**
   * Opens the tabs of a project as they were left. Only the file that shows is read; the
   * others are when they show.
   */
  restore({ tabs, active }: TabRecords): Promise<void> {
    return this.command(async () => {
      const identities = await Promise.all(tabs.map((t) => this.backend.identity(t.path)));
      const made = tabs.map((record, i) => {
        const identity = identities[i] ?? record.path;
        if (this.tabs.some((t) => t.file.has(identity))) return undefined;
        const tab = this.make();
        tab.file.expect(record.path, identity);
        tab.asleep = { spot: record.spot };
        tab.temporary = record.temporary;
        this.tabs.push(tab);
        return tab;
      });
      this.emit();
      const first = made[active] ?? this.tabs[0];
      if (first) await this.showNear(this.tabs.indexOf(first));
    });
  }

  /** The tabs with a file, to restore them later. */
  records(): TabRecords {
    const named = this.tabs.filter((t) => t.state.path !== null);
    const record = (tab: Tab<D>): TabRecord => ({
      path: tab.state.path ?? "",
      temporary: tab.temporary,
      spot: tab.asleep ? tab.asleep.spot : tab.document.spot,
    });
    return { tabs: named.map(record), active: named.indexOf(this.active as Tab<D>) };
  }

  /** Opens text that has no file, in place of the shown text if that has none either. */
  openText(text: string): Promise<void> {
    return this.command(async () => {
      if (this.active?.state.path !== null) await this.addUntitled();
      await this.active?.file.openText(text);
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
      const open = identity === null ? undefined : this.tabs.find((t) => t.file.has(identity));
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
        await this.activate(tab);
      });
    });
    return isKept;
  }

  show(id: number): Promise<void> {
    return this.command(async () => {
      const tab = this.find(id);
      if (tab) await this.activate(tab);
    });
  }

  nextTab(): Promise<void> {
    return this.step(1);
  }

  previousTab(): Promise<void> {
    return this.step(-1);
  }

  /** Closes a tab, or the one that is shown. Saves or asks first. */
  closeTab(id = this.active?.id): Promise<void> {
    return this.command(async () => {
      const tab = this.find(id);
      if (!tab || !(await tab.file.mayClose())) return;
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
      const { tabs } = this;
      this.tabs = [];
      this.display(null);
      for (const tab of tabs) this.discard(tab);
    });
    return closed;
  }

  save(): Promise<void> {
    return this.command(async () => this.active?.file.save());
  }

  saveAs(): Promise<void> {
    return this.command(async () => {
      const path = this.active?.state.path;
      await this.active?.file.saveAs();
      if (this.active && this.active.state.path !== path) this.keep(this.active.id);
    });
  }

  /** Answers a conflict of the shown file that autosave found. */
  resolve(): Promise<void> {
    return this.command(async () => this.active?.file.resolve());
  }

  /** Runs `work` with autosave of the shown document and all commands off. */
  undisturbed(work: () => Promise<void>): Promise<void> {
    return this.command(async () => this.active?.file.undisturbed(work));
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
      if (may) await Promise.all(this.tabs.map((t) => t.file.dropCopy()));
    });
    return may;
  }

  /**
   * Runs an operation that renames, moves or deletes the files and folders at `paths`. The
   * open files among them are saved first, or asked about, and autosave waits. Then their
   * tabs follow them, or close if the file is gone. `settled` is called right before that.
   * The focus stays where the page leaves it.
   *
   * False if the user cancelled, or while another command runs: `run` was not called.
   * Throws what `run` throws.
   */
  async relocate(paths: readonly string[], run: () => Promise<Moves>, settled: () => void): Promise<boolean> {
    let ran = false;
    let failure: { error: unknown } | undefined;
    await this.command(async () => {
      const identities = await Promise.all(paths.map((p) => this.identityOfItem(p)));
      const placeOf = (tab: Tab<D>): { at: string; rest: string } | null => {
        for (const [i, at] of paths.entries()) {
          const rest = tab.file.within(at, identities[i] ?? at);
          if (rest !== null) return { at, rest };
        }
        return null;
      };
      const held: Array<{ tab: Tab<D>; at: string; rest: string }> = [];
      try {
        for (const tab of this.tabs) {
          if (!placeOf(tab)) continue;
          if (!(await tab.file.hold())) return;
          // Asked again: the user may have saved the text as another file.
          const place = placeOf(tab);
          if (place) held.push({ tab, ...place });
          else tab.file.release();
        }
        ran = true;
        const moves = await run();
        const gone = new Set<Tab<D>>();
        const follow: Array<() => void> = [];
        for (const { tab, at, rest } of held) {
          const to = moves.get(at);
          if (to === null) gone.add(tab);
          else if (to !== undefined) follow.push(await tab.file.moved(rest === "" ? to : fullPath(to, rest)));
        }
        settled();
        for (const move of follow) move();
        if (gone.size > 0) await this.removeAll(gone);
      } catch (error) {
        failure = { error };
      } finally {
        for (const { tab } of held) if (this.tabs.includes(tab)) tab.file.release();
      }
    }, false);
    if (failure) throw failure.error;
    return ran;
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
        for (const tab of this.tabs.filter((t) => !t.asleep)) {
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

  // These need no waiting.

  /** Makes a temporary tab one that stays. */
  keep(id: number): void {
    const tab = this.find(id);
    if (!tab?.temporary) return;
    tab.temporary = false;
    this.emit();
  }

  /** Moves a tab to another place in the row. */
  move(id: number, index: number): void {
    const from = this.tabs.findIndex((t) => t.id === id);
    if (from < 0 || from === index) return;
    this.tabs.splice(index, 0, ...this.tabs.splice(from, 1));
    this.emit();
  }

  /** To call when the style that the files follow may have changed. */
  restyle(): void {
    for (const tab of this.tabs) this.setDefaults(tab);
  }

  private setDefaults({ document, state }: Tab<D>): void {
    document.setDefaults(this.defaultsFor(state.path));
  }

  dismissMessage(): void {
    if (this.message !== null) {
      this.message = null;
      this.emit();
    } else this.active?.file.dismissMessage();
  }

  // Opening

  private async addUntitled(): Promise<void> {
    await this.add(this.make(this.freeName(NO_FILE.name)));
  }

  /** The name, with a number if a tab has it already. */
  private freeName(name: string): string {
    const names = new Set(this.tabs.map((t) => t.state.name));
    let free = name;
    for (let n = 2; names.has(free); n++) free = `${name} ${n}`;
    return free;
  }

  private async openPath(path: string, temporary: boolean): Promise<void> {
    const identity = await this.backend.identity(path);
    const open = this.tabs.find((t) => t.file.has(identity));
    if (open) {
      if (!temporary) this.keep(open.id);
      await this.activate(open);
      return;
    }
    const tab = this.make();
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

  private make(name?: string): Tab<D> {
    const document = this.create();
    const file = new DocumentFile(
      document,
      this.backend,
      async (question) => {
        // The user must see the text that the question is about.
        await this.activate(tab);
        return this.ask(question);
      },
      (state) => {
        tab.state = state;
        // What was written in stays. So does text that is no longer on disk.
        if (state.dirty || state.conflict) tab.temporary = false;
        this.emit();
      },
      name,
      (identity) => this.tabs.some((t) => t !== tab && t.file.has(identity)),
      (copy) => (copy ? this.copies.keep(tab.id, copy) : this.copies.drop(tab.id)),
    );
    const state = { ...NO_FILE, ...(name !== undefined && { name }) };
    const tab: Tab<D> = { id: ++this.lastId, document, file, state, temporary: false, asleep: null };
    document.onChange = () => file.documentChanged();
    return tab;
  }

  /**
   * Puts a new tab behind the shown one and shows it. It takes the place of a temporary
   * tab if it is one itself, and of an untitled one that nobody has written in.
   */
  private async add(tab: Tab<D>): Promise<void> {
    await this.endInput();
    const { active } = this;
    // Asked only now: it may have been written in while the file was read.
    const old = tab.temporary ? this.tabs.find((t) => t.temporary) : undefined;
    const unused = active && tab.state.path !== null && this.isUnused(active) ? active : undefined;
    const replaced = old ?? unused;
    const beside = replaced ?? active ?? this.tabs.at(-1);
    const index = this.tabs.indexOf(beside as Tab<D>);
    this.tabs.splice(replaced ? index : index + 1, replaced ? 1 : 0, tab);
    this.display(tab);
    if (replaced) this.discard(replaced);
  }

  private isUnused(tab: Tab<D>): boolean {
    return tab.state.path === null && tab.file.isSafe && tab.document.markdown() === "";
  }

  // Showing

  private find(id: number | undefined): Tab<D> | undefined {
    return this.tabs.find((t) => t.id === id);
  }

  private step(by: number): Promise<void> {
    return this.command(async () => {
      const count = this.tabs.length;
      // Without a shown one, the next is the first and the previous the last.
      const at = this.active ? this.tabs.indexOf(this.active) : by > 0 ? -1 : count;
      const tab = this.tabs[(at + by + count) % count];
      if (tab) await this.activate(tab);
    });
  }

  /** Shows a tab. False if its file had to be read and could not be. */
  private async activate(tab: Tab<D>): Promise<boolean> {
    if (tab === this.active) return true;
    if (tab.asleep) return this.wake(tab, tab.asleep.spot);
    await this.endInput();
    this.display(tab);
    return true;
  }

  private async wake(tab: Tab<D>, spot: Spot | null): Promise<boolean> {
    const path = tab.state.path ?? "";
    try {
      await tab.file.read(path, async () => {
        if (spot) tab.document.comeBackTo(spot);
        await this.endInput();
        tab.asleep = null;
        this.display(tab);
      });
      return true;
    } catch (error) {
      if (!tab.asleep) throw error;
      this.message = `${fileName(path)} could not be opened: ${reason(error)}`;
      // A drive that is away may come back; a deleted file does not.
      if (error instanceof FileError && error.kind === "missing") {
        this.tabs = this.tabs.filter((t) => t !== tab);
        this.discard(tab);
      }
      this.emit();
      return false;
    }
  }

  /** Shows the tab at a place in the row, or the nearest one whose file can be read. */
  private async showNear(index: number): Promise<void> {
    for (const tab of [...this.tabs.slice(index), ...this.tabs.slice(0, index).reverse()]) {
      if (!tab.asleep) return this.display(tab);
      // Nothing may be typed into the old document while the file is read.
      this.display(null);
      if (await this.activate(tab)) return;
    }
    this.display(null);
  }

  private display(tab: Tab<D> | null): void {
    this.active = tab;
    if (tab) this.setDefaults(tab);
    this.page.show(tab?.document ?? null);
    this.emit();
  }

  /** Text that is still being written belongs to the document that is shown now. */
  private async endInput(): Promise<void> {
    await this.active?.document.finishComposition();
    this.active?.document.commitField();
  }

  // Closing

  private async remove(tab: Tab<D>): Promise<void> {
    const index = this.tabs.indexOf(tab);
    this.tabs.splice(index, 1);
    if (tab === this.active) await this.showNear(index);
    else this.emit();
    this.discard(tab);
  }

  /** Closes tabs whose files are gone, without asking. */
  private async removeAll(gone: ReadonlySet<Tab<D>>): Promise<void> {
    const { active } = this;
    const index = this.tabs.slice(0, active ? this.tabs.indexOf(active) : 0).filter((t) => !gone.has(t)).length;
    this.tabs = this.tabs.filter((t) => !gone.has(t));
    if (active && gone.has(active)) await this.showNear(index);
    else this.emit();
    for (const tab of gone) this.discard(tab);
  }

  private discard(tab: Tab<D>): void {
    void tab.file.dropCopy();
    this.release(tab);
  }

  private release(tab: Tab<D>): void {
    tab.file.destroy();
    tab.document.destroy();
  }

  private async settleOrResume(last?: () => Promise<void>): Promise<boolean> {
    const may = await this.settleAll(last);
    if (!may) for (const tab of this.tabs) tab.file.resume();
    return may;
  }

  private async settleAll(last?: () => Promise<void>): Promise<boolean> {
    /** The user gave these up, as they were then. */
    const givenUp = new Map<Tab<D>, number>();
    const isDone = (tab: Tab<D>): boolean => tab.file.isSafe || givenUp.get(tab) === tab.document.revision;
    let tab = this.tabs[0];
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
      tab = this.tabs.find((t) => !isDone(t));
    }
  }

  /** `focuses`: the page gets the focus afterwards. */
  private async command(run: () => Promise<void>, focuses = true): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    const shown = this.active;
    try {
      if (this.message !== null) {
        this.message = null;
        this.emit();
      }
      await this.endInput();
      await run();
    } catch (error) {
      this.message = reason(error);
      this.emit();
    } finally {
      this.busy = false;
      // Another document is there to be written in. Otherwise the find bar may keep it.
      if (focuses) {
        if (this.active === shown) shown?.document.returnFocus();
        else this.active?.document.focus();
      }
      if (this.lookAfter) void this.look(this.appeared);
    }
  }

  private emit(): void {
    // A file may have gone into the project or out of it.
    this.restyle();
    const states = new Map(this.tabs.map((t) => [t, { id: t.id, file: t.state, temporary: t.temporary }]));
    this.onState({
      tabs: [...states.values()],
      active: (this.active && states.get(this.active)) ?? null,
      picking: this.picking || this.tabs.some((t) => t.state.picking),
      message: this.message,
    });
  }
}
