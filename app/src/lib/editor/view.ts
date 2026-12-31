// The editor view (ADR-0011): the page, which shows one open document (document.ts) at a
// time.
//
// One editable host element holds the blocks as page elements; the webview does
// line breaking, arrow keys and mouse selection. Input becomes engine commands; the
// view then redraws the blocks that changed and sets the selection from the engine.
// The engine is the only source of truth.
//
// This file wires the parts together and holds what the interface calls:
//   input.ts        beforeinput and caret keys
//   composition.ts  input methods and dead keys
//   clipboard.ts    copy, cut, paste; html.ts has the formatted form
//   selection.ts    the webview's selection and the engine's
//   page.ts         the block elements
//   caret.ts        the drawn caret

import {
  fileStyle,
  linkAt,
  selectedLink,
  selection,
  selectionState,
  setSelection,
  words,
  type Align,
  type BlockKind,
  type Editor,
  type FindQuery,
  type MarkName,
  type MetadataData,
  type Position,
  type SelectionData,
  type SelectionState,
  type ParagraphSetting,
  type StyleData,
  type StyleSetting,
  type TextLink,
  type WordCount,
} from "../engine";
import { atomicMouseDown, rightMouseDown, selectAll, touchesAtomic } from "./atomic";
import { Caret } from "./caret";
import { canCopy, copy, paste, type Pasted } from "./clipboard";
import { Composition } from "./composition";
import type { ViewCore } from "./core";
import { OpenDocument, type DocumentPage, type Place } from "./document";
import { Finder, type Direction, type FindState } from "./find";
import { beforeInput, keyDown } from "./input";
import { Linking, type Box, type LinkSpot, type PageLinks } from "./linking";
import { MarkingLayer, type Span } from "./marking";
import { Mentions, type PageKeywords } from "./mentions";
import { Page } from "./page";
import { blockId, fontName, isAtomic, isLowSurrogate, type LinkTroubles } from "./render";
import { readDomSelection, samePosition, syncDomSelection } from "./selection";
import type { CaretPlace } from "./timing";

export interface ViewStats {
  blocks: number;
  /** From `beforeinput` to the end of layout in the next frame, in ms. */
  lastInputMs: number | null;
  /** From the text in memory to the document drawn with a usable caret, in ms. */
  openMs: number | null;
  /** What is on at the selection, and whether undo and redo are available. */
  selection: SelectionState | null;
  /** The style of the file (ADR-0012). */
  style: StyleData | null;
  /** What the file says about itself (ADR-0018). */
  metadata: MetadataData | null;
  words: WordCount | null;
  /** The matches of what is being looked for, or null if nothing is. */
  find: FindState | null;
  /** Increases with every change, so listeners know to refresh. */
  revision: number;
}

/** The statistics before a document is open. */
export const NO_STATS: ViewStats = {
  blocks: 0,
  lastInputMs: null,
  openMs: null,
  selection: null,
  style: null,
  metadata: null,
  words: null,
  find: null,
  revision: 0,
};

/** The element that scrolls `el`. */
function scrollPane(el: HTMLElement): HTMLElement | null {
  let pane = el.parentElement;
  while (pane && !/auto|scroll/.test(getComputedStyle(pane).overflowY)) pane = pane.parentElement;
  return pane;
}

/** The find bar and the field for a new name, which keep the focus while the page changes. */
const KEEPS_FOCUS = "[data-keeps-focus]";
/** The parts of the Information pane that change the file. */
const FILE_PANEL = "[data-file-panel]";
/** Fields whose value counts without leaving them, so that the user can go on typing there. */
const TYPES_ON = "[data-types-on]";

function typesOn(element: Element | null): boolean {
  const isField = element instanceof HTMLInputElement || element instanceof HTMLTextAreaElement;
  return isField && element.closest(TYPES_ON) !== null;
}

function focusIsKept(): boolean {
  return document.activeElement?.closest(KEEPS_FOCUS) != null;
}

/** Whether an element is the page of one of the halves. */
function isPage(element: Element | null): boolean {
  return element instanceof HTMLElement && element.isContentEditable;
}

export class EditorView implements DocumentPage {
  /** The document it shows. */
  private document: OpenDocument | undefined;
  private readonly page: Page;
  private readonly caret: Caret;
  private readonly composition: Composition;
  private readonly core: ViewCore;
  private readonly finder: Finder;
  private readonly mentions: Mentions;
  private readonly marking: MarkingLayer;
  private readonly linking: Linking;
  /** The page gets the focus from here, not from the keyboard or the mouse. */
  private takingFocus = false;
  private loads = 0;
  private lastInputMs: number | null = null;
  private openMs: number | null = null;
  private selected: SelectionState | null = null;
  private found: FindState | null = null;
  private counted: WordCount | null = null;
  /** Where the reader was after the last scroll or change; undefined if that is not known. */
  private lastPlace: Place | null | undefined;
  /** The right button was pressed in the page, and the menu for it has not opened yet. */
  private rightPressed = false;
  /** A command from outside the page runs that must not move the focus to it. */
  private leavesFocus = false;
  /** What was pasted last, for the debug panel. */
  lastPasted: Pasted | null = null;
  /** Whether quotes, dashes and ellipses are improved as they are typed. */
  typingAids = true;
  /** The last Enter was pressed in the page, not before it got the focus. */
  private enterStartedHere = false;
  private readonly cleanup: Array<() => void> = [];

  constructor(
    private readonly host: HTMLElement,
    caret: HTMLElement,
    private readonly onStats: (stats: ViewStats) => void,
  ) {
    this.page = new Page(host);
    this.caret = new Caret(host, caret, this.page);
    const core = this.makeCore();
    this.core = core;
    this.composition = new Composition(core);
    this.finder = new Finder(core);
    this.mentions = new Mentions(core);
    this.marking = new MarkingLayer(this.page, () => this.shownPart());
    this.linking = new Linking(core, this.mentions, () => this.composing, (spot, to, words) => this.putLink(spot, to, words));

    this.listen(host, "beforeinput", (e) => beforeInput(core, this.composition, e as InputEvent));
    this.listen(host, "keydown", (e) => {
      if (this.linking.keyDown(e as KeyboardEvent)) {
        e.preventDefault();
        // Its repeats would add paragraphs behind the link.
        this.enterStartedHere = false;
      } else if (this.isStrayEnter(e as KeyboardEvent)) e.preventDefault();
      else keyDown(core, this.composition, e as KeyboardEvent);
    });
    this.listen(host, "mousedown", (e) => {
      if (this.linking.mouseDown(e as MouseEvent)) {
        // The caret stays where it is.
        e.preventDefault();
        if (document.activeElement !== host) this.focus();
        return;
      }
      this.caret.hint = { pointerY: (e as MouseEvent).clientY };
      this.caret.column = null;
      this.rightPressed = (e as MouseEvent).button === 2;
      if (this.rightPressed) {
        if (!this.composing) rightMouseDown(core, e as MouseEvent);
        return;
      }
      if (!this.composing && atomicMouseDown(core, e as MouseEvent)) return;
      this.page.pressed = true;
    });
    this.listen(host, "click", (e) => this.linking.click(e as MouseEvent));
    this.listen(host, "mousemove", (e) => this.linking.mouseMove(e as MouseEvent));
    this.listen(host, "mouseleave", () => this.linking.leave());
    this.listen(window, "keyup", (e) => {
      if ((e as KeyboardEvent).key === "Control") this.linking.showFollowing(false);
    });
    this.listen(window, "blur", () => this.linking.showFollowing(false));
    this.listen(document, "mouseup", () => this.onMouseUp());
    // On the document: where two scene breaks or raw blocks meet, Chromium sees no caret
    // and sends these to the body.
    const onClipboard = (type: string, handler: (e: ClipboardEvent) => void): void =>
      this.listen(document, type, (e) => {
        if (document.activeElement === host) handler(e as ClipboardEvent);
      });
    // Without this the webview may not copy, cut or paste at a caret on a block.
    for (const type of ["beforecopy", "beforecut", "beforepaste"]) {
      onClipboard(type, (e) => {
        if (this.editor && touchesAtomic(core, this.editor)) e.preventDefault();
      });
    }
    this.listen(host, "compositionstart", () => this.composition.start());
    this.listen(host, "compositionend", (e) => this.composition.end(e as CompositionEvent));
    onClipboard("paste", (e) => {
      e.preventDefault();
      const from = (type: string): string => e.clipboardData?.getData(type) ?? "";
      this.paste({ html: from("text/html"), text: from("text/plain") });
    });
    onClipboard("copy", (e) => copy(core, e, false));
    onClipboard("cut", (e) => copy(core, e, true));
    this.listen(host, "drop", (e) => e.preventDefault());
    this.listen(host, "dragstart", (e) => e.preventDefault());
    this.listen(host, "focus", () => {
      // The webview has one selection for the window. It may have been elsewhere meanwhile, and
      // the engine's may have moved. Not with the mouse, which sets its own, nor for
      // `takeFocus`: WebKitGTK would scroll to what is selected here.
      const isByKeyboard = !this.page.pressed && !this.takingFocus;
      if (this.editor && !this.composing && isByKeyboard) syncDomSelection(this.editor, this.page);
      this.updateCaret();
    });
    this.listen(host, "blur", () => {
      this.enterStartedHere = false;
      // The press is over; the next focus may come from the keyboard.
      this.page.pressed = false;
      this.updateCaret();
    });
    this.listen(document, "selectionchange", () => this.onSelectionChange());
    this.listen(window, "resize", () => {
      // Other lines, so another place would show.
      if (this.lastPlace?.block.isConnected) this.goTo(this.lastPlace);
      this.updateCaret();
      this.marking.refresh();
    });
    const onScroll = (): void => {
      this.marking.refresh();
      this.linking.leave();
      // The list goes along with the text.
      this.linking.update();
      this.lastPlace = this.placeNow();
    };
    document.addEventListener("scroll", onScroll, { capture: true, passive: true });
    this.cleanup.push(() => document.removeEventListener("scroll", onScroll, { capture: true }));
    // A font that was still loading moves the text.
    if (document.fonts) this.listen(document.fonts, "loadingdone", () => this.updateCaret());
  }

  private get editor(): Editor | undefined {
    return this.document?.editor;
  }

  /** The view as its parts see it. */
  private makeCore(): ViewCore {
    const view = this;
    return {
      host: this.host,
      page: this.page,
      caret: this.caret,
      heldEnd: null,
      get editor() {
        return view.editor;
      },
      takeFocus: () => this.takeFocus(),
      run: (t0, command) => this.run(t0, command),
      type: (text, t0) => {
        // The name of a file is looked for as it is typed.
        if (this.typingAids && !this.linking.isOpen) this.editor?.typeText(text, t0);
        else this.editor?.insertText(text, t0);
        this.linking.typed(text);
      },
      updateCaret: () => this.updateCaret(),
    };
  }

  /**
   * Shows a document as it was left, with its caret and place, or none. An input method
   * must have ended (`finishComposition`), or its text could be lost. Without `focuses` the
   * focus stays where it is: in the other half, or in the Explorer.
   */
  show(next: OpenDocument | null, focuses = true): void {
    const old = this.document;
    if (next === (old ?? null)) return;
    const t0 = performance.now();
    this.linking.leave();
    this.linking.close();
    if (old) {
      try {
        if (this.composing) this.composition.finish();
      } catch (error) {
        console.error("lexi: the composition could not be applied", error);
      }
      this.composition.reset();
      old.place = this.placeNow();
      old.drawing = this.page.detach();
      old.page = null;
    }
    this.core.heldEnd = null;
    this.caret.hint = null;
    this.caret.column = null;
    this.document = next ?? undefined;
    this.loads++;
    this.lastPlace = undefined;
    this.host.hidden = !next;
    if (!next) {
      this.searchAll();
      this.updateCaret();
      return;
    }
    next.page = this;
    const started = t0 - next.loadMs;
    next.loadMs = 0;
    // After a crash of the engine its text must still show, to be copied.
    try {
      if (next.drawing) this.page.attach(next.drawing);
      else if (next.editor) this.page.renderAll(next.editor);
      next.drawing = null;
      this.comeBack(next);
      this.showStyle(next);
      this.goTo(next.place);
      this.searchAll();
      if (focuses) this.focus();
      else {
        this.dropSelection();
        this.keepFocus();
        this.updateCaret();
      }
    } catch (error) {
      console.error("lexi: the document could not be shown", error);
    }
    this.afterFrame(started, (ms) => (this.openMs = ms));
  }

  /**
   * Takes the webview's selection out of a page without the focus. In Chromium it stays there
   * when the focus goes, and moves to the start as another text comes in: that would be read
   * as the caret of the text. The focus brings the selection back.
   */
  private dropSelection(): void {
    const sel = document.getSelection();
    if (document.activeElement !== this.host && sel && this.host.contains(sel.anchorNode)) sel.removeAllRanges();
  }

  /** A page that has the focus already keeps it, and needs the selection of its new text. */
  private keepFocus(): void {
    if (document.activeElement === this.host && this.editor) syncDomSelection(this.editor, this.page);
  }

  /** Puts the caret and the place where a document was left before Lexi was closed. */
  private comeBack(doc: OpenDocument): void {
    const spot = doc.comingBack;
    doc.comingBack = null;
    if (!spot || !doc.editor) return;
    // The text may have changed since, so both can be out of it.
    const elements = this.page.blockElements();
    const at = (block: number): HTMLElement | undefined => elements[Math.min(block, elements.length - 1)];
    const top = spot.top && at(spot.top.block);
    if (spot.top && top) doc.place = { block: top, part: Math.min(spot.top.part, 1), gap: spot.top.gap };
    const caret = at(spot.caret.block);
    if (!caret) return;
    const end = this.page.endOf(blockId(caret));
    let offset = Math.min(spot.caret.offset, end.offset);
    const text = this.page.block(end.block)?.text ?? "";
    if (isLowSurrogate(text, offset)) offset--;
    const head = { block: end.block, offset };
    setSelection(doc.editor, { anchor: head, head });
  }

  /** The blocks as they show, in order. */
  blockElements(): HTMLElement[] {
    return this.page.blockElements();
  }

  /** Scrolls to where the document was left, once more after `show` if things above the page changed. */
  returnToPlace(): void {
    if (!this.document) return;
    this.goTo(this.document.place);
    this.updateCaret();
  }

  /**
   * Opens Markdown in the document that is shown and measures how long until it is
   * usable. If the engine throws, the document stays as it was.
   */
  load(markdown: string): void {
    if (this.document) this.document.load(markdown);
    else this.show(new OpenDocument(markdown));
  }

  /** Draws the document after it has loaded another text. */
  loaded(t0: number): void {
    const doc = this.document;
    if (!doc?.editor) return;
    doc.loadMs = 0;
    this.composition.reset();
    this.page.renderAll(doc.editor);
    this.searchAll();
    this.showStyle(doc);
    this.loads++;
    this.takeFocus(false);
    syncDomSelection(doc.editor, this.page);
    this.updateCaret();
    this.afterFrame(t0, (ms) => (this.openMs = ms));
  }

  /** Draws another version of the document's text where the reader was, wherever the focus is. */
  reloaded(t0: number): void {
    const doc = this.document;
    if (!doc?.editor) return;
    doc.loadMs = 0;
    this.composition.reset();
    this.core.heldEnd = null;
    this.caret.hint = null;
    this.caret.column = null;
    this.page.renderAll(doc.editor);
    this.comeBack(doc);
    this.showStyle(doc);
    this.goTo(doc.place);
    this.searchAll();
    this.loads++;
    // Setting the selection would move the focus to the page.
    if (document.activeElement === this.host) syncDomSelection(doc.editor, this.page);
    this.updateCaret();
    this.afterFrame(t0, (ms) => (this.openMs = ms));
  }

  /** Draws the document after the style that it follows has changed. */
  restyled(): void {
    const doc = this.document;
    if (doc?.editor) this.keepPlace(() => this.showStyle(doc));
  }

  /** Draws the links that lead elsewhere since a file was renamed or moved. */
  relinked(): void {
    const ed = this.document?.editor;
    if (!ed) return;
    this.keepPlace(() => {
      const changes = this.page.applyChanges(ed);
      this.finder.update(changes);
      this.mentions.update(changes);
    });
    if (document.activeElement === this.host) syncDomSelection(ed, this.page);
    this.updateCaret();
  }

  /** The document as Markdown, as saving would write it. */
  markdown(): string {
    return this.document?.markdown() ?? "";
  }

  /** Increases with every change to the document; no other document has the same. */
  get revision(): number {
    return this.document?.revision ?? 0;
  }

  /** Which document is open: another number after each `show` and `load`. */
  get opened(): number {
    return this.loads;
  }

  /**
   * Puts the focus in the page, with the engine's selection. Never throws: files are
   * closed and replaced through here, which must work after the engine has crashed.
   */
  focus(): void {
    this.takeFocus();
    if (!this.editor || this.composing) return;
    try {
      syncDomSelection(this.editor, this.page);
      this.updateCaret();
    } catch (error) {
      console.error("lexi: the selection could not be shown", error);
    }
  }

  /** `preventScroll`: Chromium would scroll to where it puts its own caret first. */
  private takeFocus(preventScroll = true): void {
    this.takingFocus = true;
    this.host.focus({ preventScroll });
    this.takingFocus = false;
  }

  /** Gives the focus back to the page after a command, unless the find bar has it. */
  returnFocus(): void {
    if (!focusIsKept() && !typesOn(document.activeElement)) this.focus();
  }

  /** The editable element. */
  get element(): HTMLElement {
    return this.host;
  }

  // Commands (commands.ts)

  /** Whether an input method is writing; commands wait until it is done. */
  get composing(): boolean {
    return this.composition.active;
  }

  /** Ends a composition and applies its text, before the document is saved or replaced. */
  async finishComposition(): Promise<void> {
    if (!this.composing) return;
    // Losing the focus makes the webview commit; the text is applied a task later.
    this.host.blur();
    for (let i = 0; i < 10 && this.composing; i++) await new Promise((r) => setTimeout(r, 20));
    // Some setups send nothing: take what the page shows.
    if (this.composing) this.composition.finish();
  }

  /**
   * Applies a value still being typed in a field outside the page (the Information pane),
   * before the document is saved or replaced. A field gives its value when it loses
   * the focus, which would otherwise be after the next document has opened.
   */
  commitField(): void {
    const field = document.activeElement;
    const isField = field instanceof HTMLInputElement || field instanceof HTMLTextAreaElement;
    if (!isField || focusIsKept()) return;
    // Text of an input method counts only once the field is left.
    if (typesOn(field) && !field.closest("[data-composing]")) field.dispatchEvent(new Event("change", { bubbles: true }));
    else field.blur();
  }

  // Find and replace

  /** The selected text, if it is a part of one paragraph that could be looked for. */
  get findable(): string {
    const text = this.editor?.selectedText() ?? "";
    const s = this.editor && selection(this.editor);
    return s && s.anchor.block === s.head.block && !this.page.isAtomicAt(s.head) && !text.includes("\n") ? text : "";
  }

  /**
   * Marks all matches of a text and selects the first one from the start of the selection
   * on; null ends it. With `select` false nothing is selected.
   */
  find(query: FindQuery | null, select = true): void {
    this.finder.search(query);
    this.marking.set("find", this.finder.active ? this.finder.inBlock : null);
    this.marking.set("find-current", this.finder.active ? this.currentMatch : null);
    const found = select ? this.finder.find("next", true) : null;
    if (found) this.showSelection(found);
    else this.updateCaret();
  }

  /** Another text shows: forgets what was found in the last one. */
  private searchAll(): void {
    this.finder.searchAll();
    this.mentions.clear();
  }

  private readonly currentMatch = (block: number): readonly Span[] => {
    const current = this.finder.current();
    return current?.block === block ? [current.span] : [];
  };

  /** Selects the next or previous match. */
  findNext(direction: Direction): void {
    const found = this.finder.find(direction);
    if (found) this.showSelection(found);
  }

  /** Replaces the selected match and goes to the next; without one it only goes there. */
  replace(text: string): void {
    const current = this.finder.current();
    if (current) {
      const [start, end] = current.span;
      this.command((ed, t0) => ed.replaceMatch(current.block, start, end, text, this.typingAids, t0));
    }
    this.findNext("next");
  }

  /** Replaces every match, as one undo step. Returns how many changed. */
  replaceAll(query: FindQuery, text: string): number {
    let count = 0;
    this.command((ed, t0) => {
      count = ed.replaceAll(query.text, query.matchCase, query.wholeWords, text, this.typingAids, t0);
    });
    return count;
  }

  /** Selects something and shows it, without taking the focus from the find bar. */
  private showSelection(sel: SelectionData): void {
    const ed = this.editor;
    if (!ed) return;
    setSelection(ed, sel);
    this.caret.hint = null;
    if (document.activeElement === this.host) syncDomSelection(ed, this.page);
    this.updateCaret();
    const pane = scrollPane(this.host);
    // An empty range has no box in every webview.
    const shown = samePosition(sel.anchor, sel.head)
      ? this.page.element(sel.head.block)
      : this.page.range(sel.head.block, [sel.anchor.offset, sel.head.offset]);
    const box = shown?.getBoundingClientRect();
    if (!pane || !box) return;
    const { top, bottom } = this.shownPart();
    // Not at the very edge, so that what is around it can be read.
    const edge = Math.min(48, (bottom - top) / 4);
    if (box.top < top + edge || box.bottom > bottom - edge) pane.scrollTop += box.top - (top + (bottom - top) / 3);
  }

  /** The part of the window the page shows in. */
  private shownPart(): { top: number; bottom: number } {
    const pane = scrollPane(this.host);
    if (!pane) return { top: 0, bottom: window.innerHeight };
    const { top, bottom } = pane.getBoundingClientRect();
    return { top, bottom };
  }

  undo(): void {
    this.step((ed) => ed.undo());
  }

  redo(): void {
    this.step((ed) => ed.redo());
  }

  /** From the Information pane, the focus stays there: what is typed next is for its field. */
  private step(run: (ed: Editor) => unknown): void {
    if (document.activeElement?.closest(FILE_PANEL)) this.fromPanel(() => this.command(run));
    else this.command(run);
  }

  /** Makes a change from the Information pane, without moving the focus or the reader's place. */
  private fromPanel(change: () => void): void {
    this.leavesFocus = true;
    try {
      this.keepPlace(change);
    } finally {
      this.leavesFocus = false;
    }
  }

  toggleMark(mark: MarkName): void {
    this.command((ed, t0) => ed.toggleMark(mark, t0));
  }

  setBlockKind(kind: BlockKind, level: number): void {
    this.command((ed, t0) => ed.setBlockKind(kind, level, t0));
  }

  setAlign(align: Align): void {
    this.command((ed, t0) => ed.setAlign(align, t0));
  }

  selectAll(): void {
    selectAll(this.core);
  }

  /** Whether there is something to copy or cut. */
  get canCopy(): boolean {
    return canCopy(this.core);
  }

  /** Copy and Cut from a menu. The webview sends the same event as for its keys. */
  copy(): void {
    document.execCommand("copy");
  }

  cut(): void {
    document.execCommand("cut");
  }

  /** Pastes over the selection. Without `html`, the text has no formatting. */
  paste(pasted: Pasted): void {
    if (this.composing) return;
    this.lastPasted = pasted;
    paste(this.core, pasted);
  }

  /**
   * Where the right-click menu opens: at the mouse, or at the caret if the menu key
   * opened it.
   */
  menuPlace(e: MouseEvent): { x: number; y: number } {
    const byMouse = this.rightPressed;
    this.rightPressed = false;
    // WebKitGTK selects the word under the mouse before it asks for the menu.
    if (this.editor) syncDomSelection(this.editor, this.page);
    if (byMouse) return { x: e.clientX, y: e.clientY };
    const head = this.editor && selection(this.editor).head.block;
    const shown = this.caret.hidden && head !== undefined ? this.page.element(head) : this.caret.element;
    const box = (shown ?? this.host).getBoundingClientRect();
    return { x: box.left, y: Math.min(box.bottom, window.innerHeight) };
  }

  // Links (linking.ts)

  /** What the interface does about them. */
  set links(links: PageLinks | null) {
    this.linking.links = links;
  }

  /** The brackets with what is typed after them, while the list for them is open. */
  get linkSpot(): LinkSpot | null {
    return this.linking.spot;
  }

  /** Whether the caret or the selection is in a link. */
  get isInLink(): boolean {
    return this.linking.here !== null;
  }

  /** Whether it is in an underlined word of the Compendium. */
  get isInMention(): boolean {
    return this.linking.mentionHere !== null;
  }

  /** Underlines the words of the Compendium, or none. */
  underline(keywords: PageKeywords | null): void {
    this.mentions.look(keywords);
    this.marking.set("mention", keywords && this.mentions.inBlock);
  }

  /** The selected text, if it is in one line and could be the name of a file. */
  get selectedName(): string {
    const text = this.editor?.selectedText() ?? "";
    return /^[^#|[\]\\\n]{1,80}$/.test(text) ? text.trim() : "";
  }

  /** Follows the link or underlined word at the caret, as a click with Ctrl does. */
  followLink(): void {
    this.linking.followHere();
  }

  /** Shows the card of the link at the caret. */
  showLink(): void {
    this.linking.showHere();
  }

  /**
   * Puts a link in the place of a part of the text, if that is still there. `to` is what it
   * says in its brackets, or a web address. If the user has gone on writing, the caret stays
   * where it is in the text.
   */
  putLink({ block, start, end, text }: LinkSpot, to: string, words: string): void {
    if (this.page.block(block)?.text.slice(start, end) !== text) return;
    this.linking.close();
    this.command((ed, t0) => {
      const before = selection(ed);
      ed.insertLink(block, start, end, to, words, t0);
      const by = selection(ed).head.offset - end;
      const now = (p: Position): Position => (p.block === block && p.offset >= end ? { block, offset: p.offset + by } : p);
      const isInside = (p: Position): boolean => p.block === block && p.offset > start && p.offset < end;
      if (isInside(before.anchor) || isInside(before.head)) return;
      setSelection(ed, { anchor: now(before.anchor), head: now(before.head) });
    });
  }

  /**
   * Lets the selected text be a link, or the link at the caret lead there. If there is
   * neither, a link that shows `words` comes to the caret.
   */
  linkTo(to: string, words: string): void {
    this.command((ed, t0) => {
      const { anchor, head } = selection(ed);
      const link = samePosition(anchor, head) ? selectedLink(ed) : null;
      if (link) this.relink(ed, link, to, t0);
      else if (samePosition(anchor, head)) ed.insertLink(head.block, head.offset, head.offset, to, words, t0);
      else ed.linkSelection(to, t0);
    });
  }

  /** Lets a link say something else in its brackets, if it is still there. */
  setLinkTarget(link: TextLink, to: string): void {
    this.command((ed, t0) => {
      const now = linkAt(ed, { block: link.block, offset: link.start });
      if (now?.start === link.start && now.link === link.link) this.relink(ed, now, to, t0);
    });
  }

  private relink(ed: Editor, { block, start, end }: TextLink, to: string, t0: number): void {
    const before = selection(ed);
    setSelection(ed, { anchor: { block, offset: start }, head: { block, offset: end } });
    ed.linkSelection(to, t0);
    setSelection(ed, before);
  }

  /** Takes links away. Their words stay. */
  removeLinks(): void {
    this.command((ed, t0) => ed.removeLinks(t0));
  }

  /** What the links to files in the page say. */
  linkTargets(): string[] {
    return this.page.linkTargets();
  }

  /** Lets the links show which of them lead nowhere. */
  setLinkTroubles(troubles: LinkTroubles): void {
    this.page.setTroubles(troubles);
  }

  /** Goes to a heading, such as `#Youth`. Returns whether there is one. */
  showHeading(place: string): boolean {
    const wanted = (place.split("#").at(-1) ?? "").trim().toLowerCase();
    const heading = this.page.blockElements().map((el) => this.page.block(blockId(el)));
    const found = heading.find((b) => b?.kind === "heading" && b.text.trim().toLowerCase() === wanted);
    if (!found || wanted === "") return false;
    const at = { block: found.id, offset: 0 };
    this.showSelection({ anchor: at, head: at });
    return true;
  }

  /** Where something about the selection can show. */
  get selectionBox(): Box {
    const ed = this.editor;
    const s = ed && selection(ed);
    const [from, to] = s ? this.page.inOrder(s.anchor, s.head) : [];
    const end = from && to ? { block: from.block, offset: from.block === to.block ? to.offset : this.page.endOf(from.block).offset } : from;
    const range = from && end && !samePosition(from, end) ? this.page.range(from.block, [from.offset, end.offset]) : null;
    const shown = this.caret.hidden && from ? this.page.element(from.block) : this.caret.element;
    return (range ?? shown ?? this.host).getBoundingClientRect();
  }

  insertSceneBreak(): void {
    this.command((ed, t0) => ed.insertSceneBreak(t0));
  }

  /**
   * Sets a setting of the file's style, or its default without a value. Returns a
   * message if Lexi cannot use the value or change the file's header.
   */
  setStyle(setting: StyleSetting, value: string | null): string | null {
    return this.styleCommand((ed, t0) => ed.setStyle(setting, value ?? undefined, t0));
  }

  /** Sets the whole style to the defaults. */
  resetStyle(): string | null {
    return this.styleCommand((ed, t0) => ed.resetStyle(t0));
  }

  /**
   * Sets a setting of the selected paragraphs, as for `setStyle`. The focus stays in the
   * style panel.
   */
  setParagraphs(setting: ParagraphSetting, value: string): string | null {
    return this.panelCommand((ed, t0) => ed.setParagraphs(setting, value, t0));
  }

  /** Puts the selected paragraphs back to the file's style. */
  resetParagraphs(): string | null {
    return this.panelCommand((ed, t0) => ed.resetParagraphs(t0));
  }

  private panelCommand(run: (ed: Editor, t0: number) => void): string | null {
    let message: string | null = null;
    this.fromPanel(() => (message = this.styleCommand(run)));
    return message;
  }

  changeMetadata(run: (ed: Editor, t0: number) => void): string | null {
    return this.panelCommand(run);
  }

  /** Whether the page lacks one of these headings, each with its level. */
  lacksHeadings(headings: ReadonlyArray<readonly [number, string]>): boolean {
    if (headings.length === 0) return false;
    try {
      return this.editor?.lacksHeadings(Uint8Array.from(headings, ([l]) => l), headings.map(([, t]) => t)) ?? false;
    } catch (error) {
      console.error("lexi: the headings could not be read", error);
      return false;
    }
  }

  /** Adds those that it lacks at its end. Returns why that was not possible, if so. */
  addHeadings(headings: ReadonlyArray<readonly [number, string]>): string | null {
    return this.panelCommand((ed, t0) => ed.addHeadings(Uint8Array.from(headings, ([l]) => l), headings.map(([, t]) => t), t0));
  }

  /** The files that the links in the text name. */
  textLinks(): string[] {
    try {
      return this.editor?.textLinks() ?? [];
    } catch (error) {
      console.error("lexi: the links could not be read", error);
      return [];
    }
  }

  private styleCommand(run: (ed: Editor, t0: number) => void): string | null {
    let message: string | null = null;
    this.command((ed, t0) => {
      try {
        run(ed, t0);
      } catch (error) {
        message = error instanceof Error ? error.message : String(error);
      }
    });
    return message;
  }

  /** Enlarges the page on screen; 1 is its real size. The file does not change. */
  setZoom(zoom: number): void {
    this.keepPlace(() => this.host.style.setProperty("--zoom", String(zoom)));
  }

  /**
   * Makes a change that moves all the text, and scrolls so that the reader stays where
   * they were: at the caret if it is in view, or else at the text at the top.
   */
  keepPlace(change: () => void): void {
    const pane = scrollPane(this.host);
    if (!pane) {
      change();
      this.updateCaret();
      return;
    }
    const { top, bottom } = pane.getBoundingClientRect();
    const caretBox = (): DOMRect | null => (this.caret.hidden ? null : this.caret.element.getBoundingClientRect());
    const inView = (box: DOMRect | null): box is DOMRect => box !== null && box.top >= top && box.bottom <= bottom;

    const atStart = pane.scrollTop === 0;
    const caret = caretBox();
    const place = this.placeNow();
    change();
    this.updateCaret();
    const caretNow = caretBox();
    if (inView(caret) && caretNow !== null) {
      // From the very start, the top of the page stays in view as long as the caret does.
      if (!atStart || !inView(caretNow)) pane.scrollTop += caretNow.top - caret.top;
    } else if (place) this.goTo(place);
    this.lastPlace = this.placeNow();
  }

  /** Where the reader is, or null at the very start. */
  placeNow(): Place | null {
    const pane = scrollPane(this.host);
    if (!pane || pane.scrollTop === 0) return null;
    const { top } = pane.getBoundingClientRect();
    const block = this.page.blockAt(top);
    if (!block) return null;
    const box = block.getBoundingClientRect();
    return { block, part: box.height > 0 ? Math.max(0, (top - box.top) / box.height) : 0, gap: box.top - top };
  }

  private goTo(place: Place | null): void {
    const pane = scrollPane(this.host);
    if (!pane) return;
    if (!place) {
      pane.scrollTop = 0;
      return;
    }
    // The change may have drawn the block anew.
    const block = place.block.isConnected ? place.block : this.page.element(blockId(place.block));
    if (!block) return;
    const box = block.getBoundingClientRect();
    const above = place.part > 0 ? -place.part * box.height : place.gap;
    pane.scrollTop += box.top - (pane.getBoundingClientRect().top + above);
  }

  private command(run: (ed: Editor, t0: number) => unknown): void {
    const ed = this.editor;
    if (!ed) return;
    const t0 = performance.now();
    this.run(t0, () => run(ed, t0));
  }

  // For the debug panel

  /** The engine's selection and the composition state, for the input event log. */
  debugState(): string {
    const ed = this.editor;
    if (!ed) return "no document";
    const s = selection(ed);
    const at = (p: Position): string => `${p.block}:${p.offset}`;
    const sel = at(s.anchor) === at(s.head) ? at(s.head) : `${at(s.anchor)}–${at(s.head)}`;
    const text = s.head.block >= 0 ? JSON.stringify(this.page.block(s.head.block)?.text.slice(0, 24) ?? "") : "";
    return `engine ${sel} block ${text}${this.composing ? " composing" : ""}${this.caret.hidden ? " caret hidden" : ""}`;
  }

  /** Marks the matches at once instead of in the next frame (for the timing harness). */
  paintMarks(): void {
    this.marking.paint();
  }

  /**
   * Puts the caret at the start of the first text block, in the middle of the
   * middle one, or at the end of the last one (for the timing harness).
   */
  placeCaret(where: CaretPlace): void {
    const ed = this.editor;
    if (!ed) return;
    const order = this.page
      .blockElements()
      .filter((el) => !isAtomic(el))
      .map(blockId);
    if (order.length === 0) return;
    const index = where === "start" ? 0 : where === "end" ? order.length - 1 : Math.floor(order.length / 2);
    const block = order[index] as number;
    const text = this.page.block(block)?.text ?? "";
    let offset = where === "start" ? 0 : where === "end" ? text.length : Math.floor(text.length / 2);
    if (isLowSurrogate(text, offset)) offset--;
    const pos = { block, offset };
    setSelection(ed, { anchor: pos, head: pos });
    this.caret.hint = null;
    this.takeFocus(false);
    syncDomSelection(ed, this.page);
    this.updateCaret();
    this.page.element(block)?.scrollIntoView({ block: "center" });
  }

  destroy(): void {
    for (const stop of this.cleanup) stop();
    this.caret.destroy();
    this.marking.destroy();
    this.linking.destroy();
    this.composition.reset();
    this.document?.destroy();
  }

  // Applying changes

  /** Runs an engine command, then redraws and measures. */
  private run(t0: number, command: () => unknown): void {
    try {
      command();
    } catch (error) {
      console.error("lexi: command failed", error);
    }
    const doc = this.document;
    const ed = doc?.editor;
    if (doc && ed) {
      const changes = this.page.applyChanges(ed);
      this.finder.update(changes);
      this.mentions.update(changes);
      if (changes.metadata) doc.metadataChanged();
      if (changes.style) {
        doc.style = null;
        this.keepPlace(() => this.showStyle(doc));
      }
      doc.changed();
      // Setting the selection moves the focus to the page. A change of style
      // must not take it from the style panel, and no change from the page of the other half:
      // the text of an input method comes after the click that went there.
      const redrawn = changes.updated.length > 0 || changes.removed.length > 0 || changes.order !== null;
      const isAway = this.leavesFocus || focusIsKept() || isPage(document.activeElement);
      if (document.activeElement === this.host || (redrawn && !isAway)) syncDomSelection(ed, this.page);
    }
    this.updateCaret();
    doc?.onChange?.();
    this.afterFrame(t0, (ms) => (this.lastInputMs = ms));
  }

  /**
   * Whether this is Enter still held down from a toolbar button or a dialog that gave
   * the page the focus, or from the list of links: its repeats would replace the selection.
   */
  private isStrayEnter(e: KeyboardEvent): boolean {
    if (e.key !== "Enter") return false;
    if (!e.repeat) this.enterStartedHere = true;
    return !this.enterStartedHere;
  }

  /** Draws the page in the file's style. Editor.svelte has the rules that use it. */
  private showStyle(doc: OpenDocument): void {
    if (!doc.editor) return;
    const style = (doc.style ??= fileStyle(doc.editor));
    const set = (name: string, value: string): void => this.host.style.setProperty(name, value);
    set("--font", fontName(style.font));
    set("--size", `${style.size}pt`);
    set("--indent", `${style.indent.points}pt`);
    set("--line-spacing", String(style.lineSpacing));
    set("--paragraph-spacing", `${style.paragraphSpacing}pt`);
  }

  private onSelectionChange(): void {
    const ed = this.editor;
    if (!ed || this.composing) return;
    if (this.core.heldEnd) {
      syncDomSelection(ed, this.page);
      return;
    }
    if (readDomSelection(ed, this.page)) this.updateCaret();
  }

  /** A drag that ended inside a raw block has selected all of it: show that. */
  private onMouseUp(): void {
    const ed = this.editor;
    if (!ed || this.composing || document.activeElement !== this.host) return;
    // A quick click is over before the webview reports the new selection.
    if (!this.core.heldEnd) readDomSelection(ed, this.page);
    if (touchesAtomic(this.core, ed)) syncDomSelection(ed, this.page);
  }

  private updateCaret(): void {
    this.caret.update(this.editor, this.composing);
    this.selected = this.editor ? selectionState(this.editor) : null;
    this.found = this.editor ? this.finder.state() : null;
    this.counted = this.editor ? words(this.editor) : null;
    this.linking.update();
    // The page may have been drawn anew, or another match selected.
    this.marking.refresh();
    this.emitStats();
  }

  // Statistics

  private afterFrame(t0: number, record: (ms: number) => void): void {
    requestAnimationFrame(() => {
      // Reading layout here forces it, so the time includes it.
      void this.host.offsetHeight;
      record(performance.now() - t0);
      // What changed may have another height now.
      this.lastPlace = this.placeNow();
      this.emitStats();
    });
  }

  private emitStats(): void {
    this.onStats({
      blocks: this.page.size,
      lastInputMs: this.lastInputMs,
      openMs: this.openMs,
      selection: this.selected,
      style: this.document?.style ?? null,
      metadata: this.document?.metadata ?? null,
      words: this.counted,
      find: this.found,
      revision: this.revision,
    });
  }

  private listen(target: EventTarget, type: string, handler: (e: Event) => void): void {
    target.addEventListener(type, handler);
    this.cleanup.push(() => target.removeEventListener(type, handler));
  }
}
