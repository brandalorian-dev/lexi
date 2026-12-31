// An open document as a file: reading, Save, Save As, autosave, and the questions that
// keep text from being lost (M2_PLAN section 3.2). Each tab has its own (tabs.ts).
//
// Nothing here knows Tauri or Svelte: the disk, the dialogs and the page come in
// through interfaces, so the rules are tested without them (files.test.ts).

import { placeIn } from "./project";
import type { Copy } from "./recovery";

/** The version of a file's contents, as the backend names it. */
export type Version = string;

/** What a write expects on disk; anything else is refused. */
export type Expect = { kind: "any" } | { kind: "same"; version: Version } | { kind: "new" };

export type FileErrorKind =
  | "notText"
  | "changed"
  | "missing"
  | "exists"
  | "readOnly"
  // About a folder that is to be opened as a project.
  | "notAProject"
  | "newer"
  | "inUse"
  // About a name for the Compendium.
  | "badName"
  // About an item to delete.
  | "noRecycleBin"
  | "other";

export class FileError extends Error {
  constructor(
    readonly kind: FileErrorKind,
    message: string,
  ) {
    super(message);
  }
}

/** The disk and the system's file dialogs. File operations throw `FileError`. */
export interface FileBackend {
  read(path: string): Promise<{ text: string; version: Version }>;
  write(path: string, text: string, expect: Expect): Promise<Version>;
  /** Throws if the file is no longer `version`. */
  check(path: string, version: Version): Promise<void>;
  /** Those of the files that have the contents of that version. */
  findSame(paths: readonly string[], version: Version): Promise<string[]>;
  /** A name for the file that is the same whatever path leads to it, also if it is not there. */
  identity(path: string): Promise<string>;
  /** The file the user picked, or null. */
  pickOpen(): Promise<string | null>;
  pickSave(suggested: string): Promise<string | null>;
}

/** What is needed from the editor view. */
export interface DocumentView {
  /** Increases with every change. */
  readonly revision: number;
  /** An input method is writing text that is not in `markdown()` yet. */
  readonly composing: boolean;
  /** Ends that, so that the text counts. */
  finishComposition(): Promise<void>;
  /** Applies a value still being typed in a field outside the page, so that it counts. */
  commitField(): void;
  markdown(): string;
  load(markdown: string): void;
  /** Loads another version of the same text: the place in it stays, and the focus where it is. */
  reload(markdown: string): void;
  // What Lexi has changed in the file on disk. The document takes it over with its undo history.
  /** A title, changed from the text `before` to `after`. */
  followTitle(before: string, after: string): void;
  /** Links to files with another name or place, also those that only an undo would bring back. */
  followLinks(links: LinkChanges): void;
  /**
   * Other words of links or links that have gone, together with `links`. `header` has the texts
   * of the file before and after, if the names or fields of the entry have changed too.
   */
  followRework(rework: Rework, links: LinkChanges, header: readonly [before: string, after: string] | null): void;
  /** Whether the document says the same as this text, which Lexi has written. It is written so from now on. */
  adopt(text: string): boolean;
  /** The files that links name, also those that only an undo would bring back. */
  linkNames(): string[];
  /** Whether that is all there is between the texts `before` and `after`, however it is written. */
  explains(before: string, after: string, links: LinkChanges): boolean;
  /**
   * If only the title and what links name differ between these texts, takes the links over one
   * by one, and returns true. For links that were alike and no longer are.
   */
  takeLinks(before: string, after: string): boolean;
  /** The same as for links, for a moment that has another name. */
  followMoment(names: MomentNames): void;
  explainsMoment(before: string, after: string, names: MomentNames): boolean;
  focus(): void;
  /** The same, unless a part of the window that keeps the focus has it (the find bar). */
  returnFocus(): void;
}

/** What links to some files said, and what they say now. */
export type LinkChanges = ReadonlyArray<readonly [string, string]>;

/** What has happened to the links to some entries (`WorkData` in app/src-tauri). */
export interface Rework {
  readonly links: ReadonlyArray<{
    /** What the links name. */
    readonly targets: readonly string[];
    /** The words that they showed, and what they show now; null if the links went. */
    readonly words: LinkChanges | null;
  }>;
  /** It takes back what was done last. */
  readonly back: boolean;
}

/** What has happened along with an operation to a file besides the targets of its links. */
export interface Along {
  /** Null if nothing has happened to its links. */
  readonly rework: Rework | null;
  /** Its header has got other names or fields. */
  readonly hasHeader: boolean;
  /** The version of it that Lexi has written, if it has. */
  readonly written: Version | null;
  /** Lexi has left it as it is on purpose, although links like its own changed elsewhere. */
  readonly stays?: boolean;
}

/** The name that a moment had, and the one it has now. */
export type MomentNames = readonly [from: string, to: string];

export interface Question<Id extends string = string> {
  title: string;
  text: string;
  /** The first is the main one. */
  choices: ReadonlyArray<{ id: Id; label: string }>;
  /** Enter presses Cancel, not the main choice: set when that would replace text. */
  careful?: boolean;
}

/** Asks the user; null when cancelled. */
export type Ask = <Id extends string>(question: Question<Id>) => Promise<Id | null>;

/** Another program changed or removed the file; autosave has stopped. */
export type Conflict = "changed" | "missing";

/** What another program did to the file, if Lexi went along with it, or that its text comes from before a crash. */
export type News = "readAgain" | "followed" | "restored";

export interface FileState {
  path: string | null;
  /** The file's name, or "Untitled". */
  name: string;
  /** There are changes that are not on disk. */
  dirty: boolean;
  conflict: Conflict | null;
  /** One of the system's file dialogs is open. */
  picking: boolean;
  /** The last failure, until something succeeds or the user closes it. */
  message: string | null;
  /** Until the text changes. */
  news: News | null;
  /** From choosing the file to the document drawn, in ms. */
  openMs: number | null;
  /** From the save command to the file replaced on disk, in ms. */
  saveMs: number | null;
}

export const NO_FILE: FileState = {
  path: null,
  name: "Untitled",
  dirty: false,
  conflict: null,
  picking: false,
  message: null,
  news: null,
  openMs: null,
  saveMs: null,
};

/** Autosave runs this long after the last change… */
export const AUTOSAVE_IDLE_MS = 3_000;
/** …and at the latest this long after the first, when typing does not stop. Also the
 *  wait before trying again after a failure. */
export const AUTOSAVE_LATEST_MS = 30_000;

/** Unsaved text is copied this long after the first change that is not in the copy (recovery.ts). */
export const COPY_AFTER_MS = 4_000;

export function fileName(path: string): string {
  return path.split(/[\\/]/).pop() || path;
}

/** Adds `.md` to a name typed without a text file's ending. */
export function withExtension(path: string): string {
  return /\.(md|markdown|txt)$/i.test(path) ? path : `${path}.md`;
}

/** The window title: the names of the file and the project, with a dot in front while it has unsaved changes. */
export function windowTitle(state: Pick<FileState, "name" | "dirty"> | null, project: string | null = null): string {
  const parts = [state && `${state.dirty ? "● " : ""}${state.name}`, project, "Lexi"];
  return parts.filter((part) => part !== null).join(" – ");
}

/**
 * The path with its names spelled as in the file's identity, from the end up to where they
 * are others: another program may have changed upper and lower case.
 */
function respelled(path: string, identity: string): string {
  const parts = path.split(/([\\/])/);
  const real = identity.split(/[\\/]/);
  for (let i = parts.length - 1; i >= 0; i -= 2) {
    const name = real.pop();
    if (!name || name.toLowerCase() !== parts[i]?.toLowerCase()) break;
    parts[i] = name;
  }
  return parts.join("");
}

function conflictOf(error: unknown): Conflict | null {
  if (!(error instanceof FileError)) return null;
  return error.kind === "changed" || error.kind === "missing" ? error.kind : null;
}

export function reason(error: unknown): string {
  if (!(error instanceof FileError)) return String(error);
  switch (error.kind) {
    case "notText":
      return "it is not a UTF-8 text file.";
    case "missing":
      return "it does not exist.";
    case "readOnly":
      return "it is read-only.";
    default:
      return error.message;
  }
}

export class DocumentFile {
  private state: FileState;
  /** The file's identity, once it has one. */
  private identity: string | null = null;
  private version: Version | null = null;
  /** The document's Markdown when it was last the same as on disk. */
  private savedText: string;
  private savedRevision: number;
  private seenRevision: number;
  private timer: ReturnType<typeof setTimeout> | undefined;
  /** When the first change since the last save was made. */
  private dirtySince: number | null = null;
  /** An autosave in progress. */
  private autosaving: Promise<void> | null = null;
  /** A command is running, perhaps waiting for an answer. Others are ignored. */
  private busy = false;
  /** The text on disk while the file is held, if it is the one that was read or saved last. */
  private heldText: string | null = null;
  /** The running command has put another document in the page. */
  private replaced = false;
  private destroyed = false;
  /** The user chose not to save the text. Nothing may write it, unless the document stays open after all. */
  private givenUp = false;
  /** The revision of text that was restored after a crash: autosave leaves the disk alone until it changes. */
  private restored: number | null = null;
  /** What has changed in the document comes from the disk (`takeOver`). */
  private taking = false;
  /** What the copy for a crash is of; null without one. */
  private copied: { revision: number; path: string | null; version: Version | null } | null = null;
  private copyTimer: ReturnType<typeof setTimeout> | undefined;
  /** The writing and removing of copies, one after the other. */
  private copying: Promise<void> = Promise.resolve();
  /** `undisturbed` runs: the text is not the user's. */
  private paused = false;

  constructor(
    private readonly view: DocumentView,
    private readonly backend: FileBackend,
    private readonly ask: Ask,
    private readonly onState: (state: FileState) => void,
    /** What the text is called without a file. */
    name = NO_FILE.name,
    /** Whether another tab has the file with this identity. */
    private readonly isOpenElsewhere: (identity: string) => boolean = () => false,
    /** Keeps a copy of the text for after a crash; null removes it. */
    private readonly copy: (copy: Copy | null) => Promise<void> = async () => {},
    /** Whether the user is in the text, and not in a view of it with the text next to it. */
    private readonly isUsed: () => boolean = () => true,
  ) {
    this.state = { ...NO_FILE, name };
    this.savedText = view.markdown();
    this.savedRevision = this.seenRevision = view.revision;
  }

  destroy(): void {
    this.destroyed = true;
    clearTimeout(this.timer);
    clearTimeout(this.copyTimer);
  }

  // For after a crash

  /** To call after every change of the text, of what is on disk, and of whether they are the same. */
  private copySoon(): void {
    if (!this.state.dirty && !this.state.conflict) {
      clearTimeout(this.copyTimer);
      this.copyTimer = undefined;
      if (this.copied) void this.dropCopy();
      return;
    }
    const { copied } = this;
    const isCopied =
      copied?.revision === this.view.revision && copied.path === this.state.path && copied.version === this.version;
    if (isCopied || this.copyTimer !== undefined || this.destroyed) return;
    this.copyTimer = setTimeout(() => {
      this.copyTimer = undefined;
      if (this.paused) this.copySoon();
      else void this.copyNow();
    }, COPY_AFTER_MS);
  }

  /** Whether it worked. If not, the next change tries again. */
  private async copyNow(): Promise<boolean> {
    const { version } = this;
    const { path, name } = this.state;
    let text: string;
    try {
      text = this.view.markdown();
    } catch (error) {
      // The engine crashed. The copy from before is the best there is.
      console.error("lexi: the text could not be copied", error);
      return false;
    }
    this.copied = { revision: this.view.revision, path, version };
    let worked = true;
    this.copying = this.copying
      .then(() => this.copy({ path, name, version, text }))
      .catch((error: unknown) => {
        worked = false;
        console.error("lexi: the text could not be copied", error);
      });
    await this.copying;
    return worked;
  }

  /** The text is on disk, or the user does not want it. */
  dropCopy(): Promise<void> {
    clearTimeout(this.copyTimer);
    this.copyTimer = undefined;
    if (this.copied) {
      this.copied = null;
      this.copying = this.copying
        .then(() => this.copy(null))
        .catch((error: unknown) => console.error("lexi: the copy could not be removed", error));
    }
    return this.copying;
  }

  /**
   * Puts text from before a crash in the document, in place of what is on disk. It counts as
   * unsaved, and nothing writes it to the file until the user changes or saves it. `show`
   * puts the document in the page. Returns whether the text is kept for another crash.
   */
  async restore({ path, version, text }: Copy, show: () => Promise<void>): Promise<boolean> {
    let conflict: Conflict | null = null;
    let onDisk = "";
    if (path !== null) {
      this.identity = await this.backend.identity(path);
      try {
        const now = await this.backend.read(path);
        onDisk = now.text;
        if (now.version !== version) conflict = "changed";
      } catch {
        conflict = "missing";
      }
      this.set({ path, name: fileName(path) });
    }
    this.view.load(onDisk);
    this.version = version;
    this.markSaved(this.view.markdown(), this.view.revision);
    this.view.load(text);
    this.restored = this.seenRevision = this.view.revision;
    const dirty = this.hasUnsaved();
    this.set({ dirty, conflict, message: null, news: dirty || conflict ? "restored" : null });
    await show();
    return dirty || conflict ? this.copyNow() : true;
  }

  // Commands. Each does nothing while another one is running.

  /**
   * Reads a file into a document that has just been made. `show` puts it in the page.
   * Throws a `FileError` if it cannot be read.
   */
  async read(path: string, show: () => Promise<void>): Promise<void> {
    const t0 = performance.now();
    this.identity = await this.backend.identity(path);
    await this.load(path);
    await show();
    this.set({ openMs: performance.now() - t0 });
  }

  /** Belongs to a file from now on that `read` will read later. */
  expect(path: string, identity: string): void {
    this.identity = identity;
    this.set({ path, name: fileName(path) });
  }

  /** Whether this is the file with that identity. */
  has(identity: string): boolean {
    return this.identity === identity;
  }

  save(): Promise<void> {
    return this.command(async () => {
      await this.saveNow();
    });
  }

  saveAs(): Promise<void> {
    return this.command(async () => {
      await this.saveToNewPath();
    });
  }

  /** Answers a conflict that autosave found. */
  resolve(): Promise<void> {
    return this.command(async () => {
      if (this.state.conflict) await this.resolveConflict(this.state.conflict);
    });
  }

  dismissMessage(): void {
    this.set({ message: null });
  }

  /**
   * Whether the text may go. Saves or asks first; false while a command runs. Does not give
   * the page the focus back: it may not be the page that the user is in.
   */
  async mayClose(): Promise<boolean> {
    let may = false;
    await this.command(async () => {
      do {
        await this.view.finishComposition();
        may = await this.settle();
        // Something may have been started during the write.
      } while (may && this.view.composing);
    }, false);
    return may;
  }

  /** Whether everything in the document is on disk, or there is nothing to keep. */
  get isSafe(): boolean {
    try {
      return !this.view.composing && !this.hasUnsaved() && !this.state.conflict;
    } catch {
      return false;
    }
  }

  /** Autosave goes on after `mayClose`, as the document stays open after all. */
  resume(): void {
    this.givenUp = false;
    if (this.state.dirty) this.schedule();
  }

  /** Replaces text that has no file, without asking (the debug panel's samples). */
  openText(text: string): Promise<void> {
    return this.command(async () => {
      if (this.state.path !== null) return;
      this.view.load(text);
      this.replaced = true;
      this.version = null;
      this.set({ conflict: null, message: null });
      this.markSaved(this.view.markdown(), this.view.revision);
    });
  }

  /**
   * Runs `work` with autosave and the commands off (the timing harness, which types
   * into the document and puts it back afterwards).
   */
  undisturbed(work: () => Promise<void>): Promise<void> {
    return this.command(async () => {
      this.paused = true;
      try {
        await work();
      } finally {
        this.paused = false;
        this.copySoon();
      }
    });
  }

  // While an operation renames, moves or deletes the file

  /**
   * Saves or asks as before closing, and then keeps autosave and all commands off until
   * `release`. The focus stays where it is, perhaps in the Explorer. False if the user
   * cancelled, or while a command runs.
   */
  async hold(): Promise<boolean> {
    if (this.busy || !(await this.mayClose())) return false;
    this.busy = true;
    this.heldText = null;
    return true;
  }

  /**
   * The same for a file that stays where it is, but whose links can change. Never asks: text
   * that cannot be saved stays unsaved. False while a command runs.
   */
  async holdForLinks(): Promise<boolean> {
    if (this.busy) return false;
    this.busy = true;
    this.heldText = null;
    await this.writeQuietly();
    return true;
  }

  /** Saves what can be saved without asking. */
  async saveQuietly(): Promise<void> {
    if (this.busy || this.isSafe) return;
    this.busy = true;
    await this.writeQuietly();
    this.release();
  }

  private async writeQuietly(): Promise<void> {
    try {
      if (this.autosaving) await this.autosaving;
      await this.view.finishComposition();
      const { path, conflict } = this.state;
      const isRestored = this.restored === this.view.revision;
      if (path !== null && !conflict && !isRestored && this.hasUnsaved()) await this.write(path, this.expectSame());
    } catch (error) {
      this.saveFailed(error);
    }
  }

  /**
   * Reads the text that the held file has before the operation, for `followed`. To be
   * called right after `hold`, which does not wait for it: files are saved one after the
   * other, but can be read at the same time. It never fails.
   */
  async readHeld(): Promise<void> {
    const { path, conflict } = this.state;
    if (path === null || conflict || this.version === null) return;
    const now = await this.backend.read(path).catch(() => null);
    if (now?.version === this.version) this.heldText = now.text;
  }

  /** The files that links in the document or its undo history name. */
  get linkNames(): string[] {
    try {
      return this.view.linkNames();
    } catch {
      return [];
    }
  }

  /**
   * The file is at the path `to` now, unless that is null, and `links` or the name of a
   * moment have changed in it.
   * Returns what makes it so here, to be called once all files are known. The operation may
   * have changed the title too. Anything else that is different was another program, and the
   * file is read again.
   */
  async followed(to: string | null, links: LinkChanges, moment: MomentNames | null = null, along: Along | null = null): Promise<() => void> {
    const path = to ?? this.state.path;
    const before = this.heldText;
    const [identity, now] = await Promise.all([
      to === null ? this.identity : this.backend.identity(to),
      before === null || path === null ? null : this.backend.read(path).catch(() => null),
    ]);
    return () => {
      this.identity = identity;
      if (path !== null) this.set({ path, name: fileName(path) });
      const isRestored = this.restored === this.view.revision;
      this.taking = true;
      try {
        this.takeOver(before, now, links, moment, along);
      } catch (error) {
        // The next save finds that the file is another one.
        console.error("lexi: what has changed in the file could not be taken over", error);
      } finally {
        this.taking = false;
        // It is still for the user to say what becomes of it.
        if (isRestored) this.restored = this.view.revision;
      }
    };
  }

  private takeOver(
    before: string | null,
    now: { text: string; version: Version } | null,
    links: LinkChanges,
    moment: MomentNames | null,
    along: Along | null,
  ): void {
    const isSaved = !this.hasUnsaved();
    const isChanged = before !== null && now !== null && now.version !== this.version;
    const own = along?.stays && isSaved && before !== null && now !== null && !isChanged ? this.view.markdown() : null;
    if (isChanged) this.view.followTitle(before, now.text);
    let isBroken = false;
    if (along && (along.rework || along.hasHeader)) {
      const header = along.hasHeader && isChanged ? ([before, now.text] as const) : null;
      try {
        this.view.followRework(along.rework ?? { links: [], back: false }, links, header);
      } catch (error) {
        // The text is read again, without what could be undone.
        console.error("lexi: the document could not follow", error);
        isBroken = true;
      }
    } else if (links.length > 0) this.view.followLinks(links);
    if (moment) this.view.followMoment(moment);
    if (own !== null) {
      // What only an undo would bring back has followed, and the page says what the file does.
      const followed = this.view.markdown();
      if (followed !== own && !this.view.takeLinks(followed, own)) this.view.reload(own);
    }
    if (isChanged) {
      const { version, text } = now;
      const isSame = (): boolean => isSaved && this.view.markdown() === text;
      const isWritten = (): boolean =>
        along !== null && along.written === version && !isBroken && (this.view.adopt(text) || !isSaved);
      const isMoment = (): boolean => moment !== null && this.view.explainsMoment(before, text, moment);
      if (isWritten() || isSame() || this.view.explains(before, text, links) || isMoment() || this.view.takeLinks(before, text)) {
        this.version = version;
        if (isSame()) return this.markSaved(text, this.view.revision);
        // The user has typed meanwhile, or the document writes the same in another way.
        this.savedText = text;
      } else if (isSaved) {
        this.view.reload(text);
        this.version = version;
        this.set({ news: "readAgain" });
        return this.markSaved(this.view.markdown(), this.view.revision);
      }
    }
    this.savedRevision = -1;
    this.seenRevision = this.view.revision;
    this.set({ dirty: this.hasUnsaved() });
    this.copySoon();
  }

  release(): void {
    this.busy = false;
    this.heldText = null;
    this.resume();
  }

  /** Whether the file is in a folder with this identity, and not only a link of the system to it. */
  isReallyIn(folder: string): boolean {
    return this.identity === null || placeIn(folder, this.identity) !== null;
  }

  /** The rest of the file's path if it is `folder` or in it, else null. */
  within(folder: string, identity: string): string | null {
    const rest = (whole: string | null, start: string): string | null =>
      whole === null ? null : whole === start ? "" : placeIn(start, whole);
    // It can have been opened by another path.
    return rest(this.state.path, folder) ?? rest(this.identity, identity);
  }

  /** To call after every change of the view's revision. */
  documentChanged(): void {
    if (this.taking || this.view.revision === this.seenRevision) return;
    this.seenRevision = this.view.revision;
    this.givenUp = false;
    if (this.seenRevision === this.savedRevision) return;
    this.set({ dirty: true, news: null });
    this.copySoon();
    this.schedule();
  }

  // What other programs do

  /**
   * Looks whether another program has changed, moved or removed the file. A changed one is
   * read again, unless there is unsaved text: then it is a conflict, as when saving finds it.
   * One that is gone is followed if exactly one of the files that have `appeared` lately has
   * the same contents. False while a command runs or an input method is writing: then it is to
   * be called again.
   */
  async look(appeared: readonly string[]): Promise<boolean> {
    // Again if the file was saved meanwhile: what was found may have been before that.
    for (let tries = 0; tries < 3; tries++) {
      if (this.autosaving) await this.autosaving;
      if (this.busy || this.givenUp) return false;
      const { version } = this;
      const { path } = this.state;
      if (this.destroyed || path === null || version === null) return true;
      const goAlong = await this.compare(path, version, appeared);
      if (this.destroyed) return true;
      if (this.busy || this.givenUp) return false;
      if (this.autosaving || this.version !== version || this.state.path !== path) continue;
      return goAlong() !== "later";
    }
    return true;
  }

  /** Compares the file with the version on disk. Returns what is to be done about it. */
  private async compare(path: string, version: Version, appeared: readonly string[]): Promise<() => "later" | void> {
    const nothing = (): void => {};
    try {
      await this.backend.check(path, version);
      const identity = await this.backend.identity(path).catch(() => this.identity);
      return () => {
        // On a drive that ignores upper and lower case, the old spelling leads there too.
        if (identity !== null && identity !== this.identity && identity.toLowerCase() === this.identity?.toLowerCase()) {
          this.follow(respelled(path, identity), identity);
        } else if (this.state.conflict) {
          // It is back as it was: autosave goes on.
          this.set({ conflict: null });
          this.resume();
        }
      };
    } catch (error) {
      const found = conflictOf(error);
      // A drive that is away, perhaps. Saving says so.
      if (!found) return nothing;
      if (found === "missing") return this.findAgain(version, appeared);
    }
    try {
      const now = await this.backend.read(path);
      return () => this.readAgain(now);
    } catch (error) {
      const isText = !(error instanceof FileError && error.kind === "notText");
      return isText ? nothing : () => this.set({ conflict: "changed" });
    }
  }

  private async findAgain(version: Version, appeared: readonly string[]): Promise<() => void> {
    const missing = (): void => this.set({ conflict: "missing" });
    // Empty files are all the same.
    if (appeared.length === 0 || this.savedText === "") return missing;
    try {
      const [path, another] = await this.backend.findSame(appeared, version);
      if (path === undefined || another !== undefined) return missing;
      const identity = await this.backend.identity(path);
      return () => {
        if (this.isOpenElsewhere(identity)) return missing();
        this.follow(path, identity);
      };
    } catch {
      return missing;
    }
  }

  /** The file is there now, with the same contents. */
  private follow(path: string, identity: string): void {
    this.identity = identity;
    this.set({ path, name: fileName(path), conflict: null, news: "followed" });
    this.resume();
  }

  private readAgain({ text, version }: { text: string; version: Version }): "later" | void {
    if (this.view.composing) return "later";
    try {
      if (this.hasUnsaved()) {
        this.set({ conflict: "changed" });
        return;
      }
      this.view.reload(text);
    } catch (error) {
      console.error("lexi: the changed file could not be loaded", error);
      this.set({ conflict: "changed" });
      return;
    }
    this.version = version;
    this.set({ conflict: null, message: null, news: "readAgain" });
    this.markSaved(this.view.markdown(), this.view.revision);
  }

  // Autosave

  private schedule(): void {
    if (this.restored === this.view.revision) return;
    const now = Date.now();
    this.dirtySince ??= now;
    const latest = this.dirtySince + AUTOSAVE_LATEST_MS - now;
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.autosave(), Math.max(0, Math.min(AUTOSAVE_IDLE_MS, latest)));
  }

  private autosave(): void {
    this.dirtySince = null;
    // A file dialog can stay open for long, so autosave goes on behind it.
    if ((this.busy && !this.state.picking) || this.autosaving) {
      this.schedule();
      return;
    }
    this.autosaving = this.autosaveNow().finally(() => (this.autosaving = null));
  }

  /** Saves as autosave does, without waiting for a pause: others are to see what has changed. */
  saveSoon(): void {
    // Text restored after a crash stays off the disk until the user has changed it.
    if (this.restored === this.view.revision) return;
    clearTimeout(this.timer);
    this.autosave();
  }

  private async autosaveNow(): Promise<void> {
    try {
      // Undone back to what is on disk: nothing to write.
      if (!this.hasUnsaved()) return;
      if (this.state.path === null || this.state.conflict) return;
      await this.write(this.state.path, this.expectSame());
    } catch (error) {
      this.saveFailed(error);
      // The cause may pass (a full disk, a lost network drive), also without typing.
      if (this.state.conflict) return;
      clearTimeout(this.timer);
      this.timer = setTimeout(() => this.autosave(), AUTOSAVE_LATEST_MS);
    }
  }

  // Saving

  private expectSame(): Expect {
    return this.version === null ? { kind: "new" } : { kind: "same", version: this.version };
  }

  /** Compares the document with what was last on disk; an equal one is not dirty. */
  private hasUnsaved(): boolean {
    if (this.view.revision === this.savedRevision) return false;
    if (this.view.markdown() !== this.savedText) return true;
    this.markSaved(this.savedText, this.view.revision);
    return false;
  }

  private markSaved(text: string, revision: number): void {
    this.savedText = text;
    this.savedRevision = revision;
    this.seenRevision = this.view.revision;
    this.dirtySince = null;
    clearTimeout(this.timer);
    const dirty = this.view.revision !== revision;
    this.set({ dirty });
    this.copySoon();
    if (dirty) this.schedule();
  }

  private async write(path: string, expect: Expect): Promise<void> {
    const t0 = performance.now();
    const revision = this.view.revision;
    const text = this.view.markdown();
    this.version = await this.backend.write(path, text, expect);
    this.set({ path, name: fileName(path), conflict: null, message: null, news: null, saveMs: performance.now() - t0 });
    this.markSaved(text, revision);
  }

  private saveFailed(error: unknown): void {
    const conflict = conflictOf(error);
    if (conflict) this.set({ conflict });
    else this.set({ message: `${this.state.name} could not be saved: ${reason(error)}` });
  }

  /** Saves, asking what is needed. Returns whether the text is safe. */
  private async saveNow(): Promise<boolean> {
    const { path, conflict } = this.state;
    if (path === null) return this.saveToNewPath();
    if (conflict) return this.resolveConflict(conflict);
    try {
      // Unchanged text is not written, but the file must still be there.
      if (!this.hasUnsaved() && this.version !== null) await this.backend.check(path, this.version);
      else await this.write(path, this.expectSame());
      return true;
    } catch (error) {
      this.saveFailed(error);
      const found = conflictOf(error);
      return found ? this.resolveConflict(found) : false;
    }
  }

  private async saveToNewPath(): Promise<boolean> {
    const suggested = this.state.path ?? `${this.state.name}.md`;
    const picked = await this.pick(() => this.backend.pickSave(suggested));
    if (picked === null) return false;
    const path = picked === this.state.path ? picked : withExtension(picked);
    const identity = await this.backend.identity(path);
    if (this.isOpenElsewhere(identity)) {
      // Two tabs would write over each other.
      this.set({ message: `${fileName(path)} is open in another tab. Close that tab first, or choose another name.` });
      return false;
    }
    try {
      // The dialog asked before replacing the picked name, not one completed here.
      await this.write(path, path === picked ? { kind: "any" } : { kind: "new" });
      this.identity = identity;
      return true;
    } catch (error) {
      if (!(error instanceof FileError && error.kind === "exists")) {
        this.set({ message: `${fileName(path)} could not be saved: ${reason(error)}` });
        return false;
      }
    }
    const answer = await this.ask({
      title: `Replace ${fileName(path)}?`,
      text: "A file with this name already exists. Its text will be lost.",
      choices: [{ id: "replace", label: "Replace" }],
      careful: true,
    });
    if (answer === null || !(await this.tryWrite(path))) return false;
    this.identity = identity;
    return true;
  }

  /** Writes whatever is on disk. */
  private async tryWrite(path: string): Promise<boolean> {
    try {
      await this.write(path, { kind: "any" });
      return true;
    } catch (error) {
      this.set({ message: `${fileName(path)} could not be saved: ${reason(error)}` });
      return false;
    }
  }

  private async resolveConflict(conflict: Conflict): Promise<boolean> {
    const { path, name } = this.state;
    if (path === null) return false;
    const answer =
      conflict === "changed"
        ? await this.ask({
            title: `${name} was changed by another program`,
            text: "Which version do you want to keep? The other one will be lost, unless you save yours as another file.",
            choices: [
              { id: "mine", label: "Keep mine" },
              { id: "disk", label: "Use the one on disk" },
              { id: "other", label: "Save mine as another file…" },
            ],
            careful: true,
          })
        : await this.ask({
            title: `${name} is no longer there`,
            text: "Another program moved or deleted the file. The text is still open in Lexi.",
            choices: [
              { id: "mine", label: "Save it again" },
              { id: "other", label: "Save as another file…" },
            ],
          });
    switch (answer) {
      case "mine":
        return conflict === "missing" ? this.writeAgain(path) : this.tryWrite(path);
      case "disk":
        return this.readInto(path);
      case "other":
        return this.saveToNewPath();
      default:
        return false;
    }
  }

  /** Writes a file that was gone. If it is back by now, asks which version to keep. */
  private async writeAgain(path: string): Promise<boolean> {
    try {
      await this.write(path, { kind: "new" });
      return true;
    } catch (error) {
      if (error instanceof FileError && error.kind === "exists") {
        this.set({ conflict: "changed" });
        return this.resolveConflict("changed");
      }
      this.set({ message: `${fileName(path)} could not be saved: ${reason(error)}` });
      return false;
    }
  }

  // Letting the text go

  /**
   * Makes sure the text can be let go: saves a named file, and asks about
   * text that has no file or could not be saved. False if the user cancelled.
   */
  private async settle(): Promise<boolean> {
    for (;;) {
      this.view.commitField();
      try {
        // In a conflict the text is not on disk, even if nothing was typed since.
        if (!this.hasUnsaved() && !this.state.conflict) return true;
      } catch (error) {
        return this.giveUp(error);
      }
      const { path, name, conflict } = this.state;
      if (path !== null && !conflict) {
        try {
          await this.write(path, this.expectSame());
          // Around again: something may have been typed during the write.
          continue;
        } catch (error) {
          this.saveFailed(error);
        }
      }
      const answer = await this.ask({
        title: this.state.conflict ? `Save your version of ${name}?` : `Save the changes to ${name}?`,
        text:
          this.state.conflict === "changed"
            ? "Another program changed the file. Your version will be lost if you don't save it."
            : this.state.conflict === "missing"
              ? "The file is no longer there. Its text will be lost if you don't save it."
              : (this.state.message ?? "Your changes will be lost if you don't save them."),
        choices: [
          { id: "save", label: "Save" },
          { id: "discard", label: "Don't save" },
        ],
      });
      if (answer === null) return false;
      if (answer === "discard") {
        // Not by autosave either, while other documents are asked about.
        this.givenUp = true;
        clearTimeout(this.timer);
        return true;
      }
      if (!(await this.saveNow())) return false;
    }
  }

  /** The engine failed and cannot give the text: the user must still be able to leave. */
  private async giveUp(error: unknown): Promise<boolean> {
    console.error("lexi: the text cannot be read", error);
    const answer = await this.ask({
      title: `The text of ${this.state.name} cannot be saved`,
      text: "Something went wrong inside Lexi, and changes since the last save cannot be read. Copy what you still see before you go on.",
      choices: [{ id: "discard", label: "Go on without saving" }],
      careful: true,
    });
    return answer !== null;
  }

  /** Reads the file again. False if it failed, with the open text unchanged. */
  private async readInto(path: string): Promise<boolean> {
    try {
      await this.load(path);
      this.replaced = true;
      return true;
    } catch (error) {
      this.set({ message: `${fileName(path)} could not be opened: ${reason(error)}` });
      return false;
    }
  }

  private async load(path: string): Promise<void> {
    const { text, version } = await this.backend.read(path);
    this.view.load(text);
    this.version = version;
    this.set({ path, name: fileName(path), conflict: null, message: null, news: null });
    this.markSaved(this.view.markdown(), this.view.revision);
  }

  /** Waits for one of the system's file dialogs. */
  private async pick(dialog: () => Promise<string | null>): Promise<string | null> {
    this.set({ picking: true });
    try {
      return await dialog();
    } finally {
      this.set({ picking: false });
      if (this.autosaving) await this.autosaving;
    }
  }

  /** `focuses`: the page gets the focus afterwards. */
  private async command(run: () => Promise<void>, focuses = true): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    this.replaced = false;
    try {
      this.view.commitField();
      await this.view.finishComposition();
      if (this.autosaving) await this.autosaving;
      await run();
    } catch (error) {
      this.set({ message: reason(error) });
    } finally {
      this.busy = false;
      // Another document is there to be written in. After saving, though, the next keys are
      // for where the last ones went: from the find bar they would replace the match.
      if (focuses && this.isUsed()) {
        if (this.replaced) this.view.focus();
        else this.view.returnFocus();
      }
    }
  }

  private set(change: Partial<FileState>): void {
    const keys = Object.keys(change) as Array<keyof FileState>;
    // Called at every key press.
    if (keys.every((key) => this.state[key] === change[key])) return;
    this.state = { ...this.state, ...change };
    this.onState(this.state);
    this.copySoon();
  }
}
