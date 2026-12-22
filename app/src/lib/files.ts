// The open document as a file: New, Open, Save, Save As, autosave, and the
// questions that keep text from being lost (M2_PLAN section 3.2).
//
// Nothing here knows Tauri or Svelte: the disk, the dialogs and the page come in
// through interfaces, so the rules are tested without them (files.test.ts).

/** The version of a file's contents, as the backend names it. */
export type Version = string;

/** What a write expects on disk; anything else is refused. */
export type Expect = { kind: "any" } | { kind: "same"; version: Version } | { kind: "new" };

export type FileErrorKind = "notText" | "changed" | "missing" | "exists" | "readOnly" | "other";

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
  focus(): void;
  /** The same, unless a part of the window that keeps the focus has it (the find bar). */
  returnFocus(): void;
}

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
  openMs: null,
  saveMs: null,
};

/** Autosave runs this long after the last change… */
export const AUTOSAVE_IDLE_MS = 3_000;
/** …and at the latest this long after the first, when typing does not stop. Also the
 *  wait before trying again after a failure. */
export const AUTOSAVE_LATEST_MS = 30_000;

export function fileName(path: string): string {
  return path.split(/[\\/]/).pop() || path;
}

/** Adds `.md` to a name typed without a text file's ending. */
export function withExtension(path: string): string {
  return /\.(md|markdown|txt)$/i.test(path) ? path : `${path}.md`;
}

/** The window title: the file's name, with a dot in front while it has unsaved changes. */
export function windowTitle(state: Pick<FileState, "name" | "dirty">): string {
  return `${state.dirty ? "● " : ""}${state.name} – Lexi`;
}

function conflictOf(error: unknown): Conflict | null {
  if (!(error instanceof FileError)) return null;
  return error.kind === "changed" || error.kind === "missing" ? error.kind : null;
}

function reason(error: unknown): string {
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
  private state: FileState = NO_FILE;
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
  /** The running command has put another document in the page. */
  private replaced = false;

  constructor(
    private readonly view: DocumentView,
    private readonly backend: FileBackend,
    private readonly ask: Ask,
    private readonly onState: (state: FileState) => void,
  ) {
    this.savedText = view.markdown();
    this.savedRevision = this.seenRevision = view.revision;
  }

  destroy(): void {
    clearTimeout(this.timer);
  }

  // Commands. Each does nothing while another one is running.

  newFile(): Promise<void> {
    return this.command(async () => {
      if (await this.settle()) this.startUntitled("");
    });
  }

  open(): Promise<void> {
    return this.command(async () => {
      const path = await this.pick(() => this.backend.pickOpen());
      if (path !== null) await this.openPath(path);
    });
  }

  /** Opens a file without asking which (the one named on the command line). */
  openNamed(path: string): Promise<void> {
    return this.command(() => this.openPath(path));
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

  /** Whether the window may close. Saves or asks first; false while a command runs. */
  async mayClose(): Promise<boolean> {
    let may = false;
    await this.command(async () => {
      may = await this.settle();
    });
    return may;
  }

  /**
   * Opens text that has no file (the debug panel's samples). Changes to a named file
   * are saved first; untitled text is replaced without asking.
   */
  openText(text: string): Promise<void> {
    return this.command(async () => {
      if (this.state.path === null || (await this.settle())) this.startUntitled(text);
    });
  }

  /**
   * Runs `work` with autosave and the commands off (the timing harness, which types
   * into the document and puts it back afterwards).
   */
  undisturbed(work: () => Promise<void>): Promise<void> {
    return this.command(work);
  }

  /** To call after every change of the view's revision. */
  documentChanged(): void {
    if (this.view.revision === this.seenRevision) return;
    this.seenRevision = this.view.revision;
    if (this.seenRevision === this.savedRevision) return;
    this.set({ dirty: true });
    this.schedule();
  }

  // Autosave

  private schedule(): void {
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
    if (dirty) this.schedule();
  }

  private async write(path: string, expect: Expect): Promise<void> {
    const t0 = performance.now();
    const revision = this.view.revision;
    const text = this.view.markdown();
    this.version = await this.backend.write(path, text, expect);
    this.set({ path, name: fileName(path), conflict: null, message: null, saveMs: performance.now() - t0 });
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
    try {
      // The dialog asked before replacing the picked name, not one completed here.
      await this.write(path, path === picked ? { kind: "any" } : { kind: "new" });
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
    if (answer === null) return false;
    return this.tryWrite(path);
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

  // Replacing the document

  /**
   * Makes sure the open text can be replaced: saves a named file, and asks about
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
      if (answer === "discard") return true;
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

  private async openPath(path: string): Promise<void> {
    let typed = true;
    while (typed) {
      await this.view.finishComposition();
      if (!(await this.settle())) return;
      const revision = this.view.revision;
      typed = false;
      // Something typed while the file is read must be settled first.
      await this.readInto(path, () => {
        this.view.commitField();
        typed = this.view.revision !== revision || this.view.composing;
        return !typed;
      });
    }
  }

  /** Reads a file into the page. False if it failed, with the open text unchanged. */
  private async readInto(path: string, stillWanted = (): boolean => true): Promise<boolean> {
    const t0 = performance.now();
    try {
      const { text, version } = await this.backend.read(path);
      if (!stillWanted()) return false;
      this.view.load(text);
      this.replaced = true;
      this.version = version;
      this.set({ path, name: fileName(path), conflict: null, message: null, openMs: performance.now() - t0 });
      this.markSaved(this.view.markdown(), this.view.revision);
      return true;
    } catch (error) {
      this.set({ message: `${fileName(path)} could not be opened: ${reason(error)}` });
      return false;
    }
  }

  private startUntitled(text: string): void {
    try {
      this.view.load(text);
      this.replaced = true;
    } catch (error) {
      this.set({ message: `The text could not be opened: ${String(error)}` });
      return;
    }
    this.version = null;
    this.set({ path: null, name: NO_FILE.name, conflict: null, message: null });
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

  private async command(run: () => Promise<void>): Promise<void> {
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
      if (this.replaced) this.view.focus();
      else this.view.returnFocus();
    }
  }

  private set(change: Partial<FileState>): void {
    this.state = { ...this.state, ...change };
    this.onState(this.state);
  }
}
