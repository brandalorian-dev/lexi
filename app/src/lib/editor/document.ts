// An open document (M3_PLAN section 3.3): the engine's editor with its undo history and
// selection, and what the page needs to show it again as it was. It lives as long as its
// tab; the page (view.ts) shows one document at a time.

import { Editor, takeChanges, type StyleData } from "../engine";
import type { DocumentView } from "../files";
import type { Drawing } from "./page";

/** What a document needs from the page that shows it. */
export interface DocumentPage extends Pick<
  DocumentView,
  "composing" | "finishComposition" | "commitField" | "focus" | "returnFocus"
> {
  /** The document has another text since `t0`: draws it. */
  loaded(t0: number): void;
}

/** Where the reader is: the block at the top of the window and how much of it is above. */
export interface Place {
  block: HTMLElement;
  part: number;
  /** From the top of the window down to the block, if none of it is above. */
  gap: number;
}

/** Counted for all documents together, so that a revision also tells them apart. */
let revisions = 0;

export class OpenDocument implements DocumentView {
  editor: Editor | undefined;
  /** Increases with every change; no other document has the same number. */
  revision = 0;
  /** The page that shows it. */
  page: DocumentPage | null = null;
  /** Called after a change made in the page, not after `load`. */
  onChange: (() => void) | null = null;
  /** The style of the file, once it was drawn. */
  style: StyleData | null = null;
  /** The page elements and the place while the document is not shown. */
  drawing: Drawing | null = null;
  place: Place | null = null;
  /** How long the engine took to read the text, until it is shown. */
  loadMs = 0;

  constructor(markdown = "") {
    this.load(markdown);
  }

  /** Opens another text. If the engine throws, the document stays as it was. */
  load(markdown: string): void {
    const t0 = performance.now();
    const next = Editor.fromMarkdown(markdown);
    takeChanges(next);
    this.free();
    this.editor = next;
    this.style = null;
    this.drawing = null;
    this.place = null;
    this.changed();
    this.loadMs = performance.now() - t0;
    this.page?.loaded(t0);
  }

  /** The document as Markdown, as saving would write it. */
  markdown(): string {
    return this.editor?.markdown() ?? "";
  }

  changed(): void {
    this.revision = ++revisions;
  }

  get composing(): boolean {
    return this.page?.composing ?? false;
  }

  async finishComposition(): Promise<void> {
    await this.page?.finishComposition();
  }

  commitField(): void {
    this.page?.commitField();
  }

  focus(): void {
    this.page?.focus();
  }

  returnFocus(): void {
    this.page?.returnFocus();
  }

  destroy(): void {
    this.onChange = null;
    this.drawing = null;
    this.free();
  }

  private free(): void {
    const old = this.editor;
    this.editor = undefined;
    try {
      old?.free();
    } catch (error) {
      // After a crash the engine still holds the document. Leave it behind: another
      // one must be able to open.
      console.error("lexi: the document could not be freed", error);
    }
  }
}
