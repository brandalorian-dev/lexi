// An open document (M3_PLAN section 3.3): the engine's editor with its undo history and
// selection, and what the page needs to show it again as it was. It lives as long as its
// tab; the page (view.ts) shows one document at a time.

import {
  blocks,
  Editor,
  fileMetadata,
  LinkRework,
  selection,
  setDefaults,
  takeChanges,
  type MetadataData,
  type StyleData,
  type StyleValues,
} from "../engine";
import { bondTexts, type Bond, type LinkChange } from "../details";
import type { DocumentView, LinkChanges, MomentNames, Rework } from "../files";
import { followSpot, type Spot } from "../session";
import type { Drawing } from "./page";
import { BLOCK_ATTR, blockId } from "./render";

/** What a document needs from the page that shows it. */
export interface DocumentPage extends Pick<
  DocumentView,
  "composing" | "finishComposition" | "commitField" | "focus" | "returnFocus"
> {
  /** The document has another text since `t0`: draws it. */
  loaded(t0: number): void;
  /** The same for another version of its text: goes to `comingBack`, and leaves the focus alone. */
  reloaded(t0: number): void;
  /** The document follows another style: draws it in that. */
  restyled(): void;
  /** Links in it lead elsewhere: draws them. */
  relinked(): void;
  /** Changes what the file says about itself. Returns why that was not possible, if so. */
  changeMetadata(run: (editor: Editor, now: number) => void): string | null;
  /** The blocks as they show, in order, and where the reader is. */
  blockElements(): HTMLElement[];
  placeNow(): Place | null;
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

/** What is in each block, to compare them. */
function contents(editor: Editor): string[] {
  return blocks(editor).map((block) => JSON.stringify({ ...block, id: 0 }));
}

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
  /** What the file says about itself, once somebody has asked. */
  private about: MetadataData | null = null;
  /** The style for what the file does not set. */
  private defaults: StyleValues = {};
  /** The page elements and the place while the document is not shown. */
  drawing: Drawing | null = null;
  place: Place | null = null;
  /** Where to go when it is drawn for the first time. */
  comingBack: Spot | null = null;
  /** How long the engine took to read the text, until it is shown. */
  loadMs = 0;

  constructor(markdown = "") {
    this.load(markdown);
  }

  /** Opens another text. If the engine throws, the document stays as it was. */
  load(markdown: string): void {
    const t0 = this.replace(markdown);
    this.page?.loaded(t0);
  }

  reload(markdown: string): void {
    const { spot, editor } = this;
    const before = editor ? contents(editor) : [];
    const t0 = this.replace(markdown);
    this.comingBack = spot && this.editor ? followSpot(spot, before, contents(this.editor)) : spot;
    this.page?.reloaded(t0);
  }

  /** Returns when it began. */
  private replace(markdown: string): number {
    const t0 = performance.now();
    const next = Editor.fromMarkdown(markdown);
    takeChanges(next);
    setDefaults(next, this.defaults);
    this.free();
    this.editor = next;
    this.style = null;
    this.about = null;
    this.drawing = null;
    this.place = null;
    this.changed();
    this.loadMs = performance.now() - t0;
    return t0;
  }

  setDefaults(values: StyleValues): void {
    const names = Object.keys({ ...this.defaults, ...values }) as Array<keyof StyleValues>;
    // Called often, and mostly nothing has changed.
    if (names.every((name) => this.defaults[name] === values[name])) return;
    this.defaults = values;
    if (!this.editor) return;
    try {
      setDefaults(this.editor, values);
      this.style = null;
      this.page?.restyled();
    } catch (error) {
      console.error("lexi: the style could not be shown", error);
    }
  }

  /** The document as Markdown, as saving would write it. */
  markdown(): string {
    return this.editor?.markdown() ?? "";
  }

  followTitle(before: string, after: string): void {
    this.editor?.followTitle(before, after);
  }

  followLinks(links: LinkChanges): void {
    this.relink((editor) => {
      editor.followLinks(
        links.map(([old]) => old),
        links.map(([, now]) => now),
      );
      return true;
    });
  }

  followRework({ links: entries, back }: Rework, links: LinkChanges, header: readonly [string, string] | null): void {
    const rework = new LinkRework();
    for (const { targets, words } of entries) {
      if (words === null) rework.remove([...targets]);
      else {
        rework.say(
          [...targets],
          words.map(([old]) => old),
          words.map(([, now]) => now),
        );
      }
    }
    try {
      this.relink((editor) => {
        editor.followRework(
          rework,
          header?.[0],
          header?.[1],
          links.map(([old]) => old),
          links.map(([, now]) => now),
          back,
        );
        return true;
      });
    } finally {
      rework.free();
    }
  }

  adopt(text: string): boolean {
    return this.editor?.adopt(text) ?? false;
  }

  followMoment([from, to]: MomentNames): void {
    this.relink((editor) => {
      editor.followMoment(from, to);
      return true;
    });
  }

  explainsMoment(before: string, after: string, [from, to]: MomentNames): boolean {
    return Editor.explainsMoment(before, after, from, to);
  }

  takeLinks(before: string, after: string): boolean {
    return this.relink((editor) => editor.takeLinks(before, after));
  }

  /** Lets links lead elsewhere, and draws them if `change` says that they do. */
  private relink(change: (editor: Editor) => boolean): boolean {
    const { editor } = this;
    if (!editor) return false;
    const spot = this.page ? null : this.spot;
    if (!change(editor)) return false;
    this.about = null;
    this.changed();
    if (this.page) this.page.relinked();
    else if (takeChanges(editor).updated.length > 0 && this.drawing) {
      // It is drawn afresh when it shows.
      this.drawing = null;
      this.place = null;
      this.comingBack = spot;
    }
    return true;
  }

  /** What the file says about itself. */
  get metadata(): MetadataData | null {
    if (!this.about && this.editor) {
      try {
        this.about = fileMetadata(this.editor);
      } catch (error) {
        console.error("lexi: the header could not be shown", error);
      }
    }
    return this.about;
  }

  /** To call after a change of it. */
  metadataChanged(): void {
    this.about = null;
  }

  /**
   * Changes the links of one kind and time in the header that say one of `targets`. Returns why
   * that was not possible, if so.
   */
  changeLinks(targets: readonly string[], bond: Bond, to: LinkChange): string | null {
    return this.changeHeader((editor, now) => {
      if ("note" in to) editor.setNote([...targets], bondTexts(bond), to.note, now);
      else editor.changeLinks([...targets], bondTexts(bond), to.into ? bondTexts(to.into) : undefined, now);
    });
  }

  /** Lets the file take place at one of the moments of the project, or at none. */
  setMoment(moment: string | null, moments: readonly string[]): string | null {
    return this.changeHeader((editor, now) => editor.setMoment(moment ?? undefined, [...moments], now));
  }

  /** That is one undo step, whether a page shows the document or not. */
  private changeHeader(change: (editor: Editor, now: number) => void): string | null {
    if (this.page) return this.page.changeMetadata(change);
    const { editor } = this;
    if (!editor) return null;
    try {
      change(editor, performance.now());
    } catch (error) {
      return error instanceof Error ? error.message : String(error);
    }
    takeChanges(editor);
    this.metadataChanged();
    this.changed();
    this.onChange?.();
    return null;
  }

  linkNames(): string[] {
    return this.editor?.linkNames() ?? [];
  }

  explains(before: string, after: string, links: LinkChanges): boolean {
    return Editor.explains(
      before,
      after,
      links.map(([old]) => old),
      links.map(([, now]) => now),
    );
  }

  comeBackTo(spot: Spot): void {
    this.comingBack = spot;
  }

  /** Where the user is, in a form that can be kept until Lexi starts again. */
  get spot(): Spot | null {
    if (this.comingBack || !this.editor) return this.comingBack;
    try {
      const isBlock = (node: ChildNode): node is HTMLElement => node instanceof HTMLElement && node.hasAttribute(BLOCK_ATTR);
      const elements = this.page?.blockElements() ?? this.drawing?.nodes.filter(isBlock) ?? [];
      const { head } = selection(this.editor);
      const place = this.page ? this.page.placeNow() : this.place;
      const caret = elements.findIndex((el) => blockId(el) === head.block);
      if (caret < 0) return null;
      return {
        caret: { block: caret, offset: head.offset },
        top: place && { block: elements.indexOf(place.block), part: place.part, gap: place.gap },
      };
    } catch (error) {
      // After a crash of the engine the tab is still worth keeping.
      console.error("lexi: the place in the text could not be read", error);
      return null;
    }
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
