// Links in the page (M4_PLAN section 3.7): the list that `[[` opens, following a link, and
// the card over one. The page only says what happens; `links.ts` and its components
// know the project.
//
// The brackets and what is typed after them are ordinary text in the document until
// something is chosen, so that nothing here depends on how the text gets there: by keys, by
// an input method or by an emoji picker (ADR-0011).

import { isInputMethodKey } from "../details";
import { linkAt, selectedLink, selection, type Position, type TextLink } from "../engine";
import type { ViewCore } from "./core";
import type { Mention, Mentions } from "./mentions";
import { blockElementOf, toEnginePosition } from "./positions";

/** A place on the screen, for what shows next to it. */
export type Box = Readonly<Pick<DOMRect, "left" | "top" | "right" | "bottom">>;

/** What is typed after `[[`. */
export interface LinkQuery {
  /** What to look for. */
  readonly name: string;
  /** From a `#` on: a heading in the file. */
  readonly place: string;
  /** Behind a `|`: what the link is to show, if not its name. */
  readonly words: string | null;
  /** Where the brackets are. */
  readonly box: Box;
}

/** What the interface does about links. */
export interface PageLinks {
  /** The file is in a project, so there are files to choose from. */
  readonly hasFiles: boolean;
  /** What is typed after `[[` is this now; null once that is over, and the list goes. */
  queried(query: LinkQuery | null): void;
  /** A key was pressed while the list shows. Returns whether it was for the list. */
  key(key: string): boolean;
  follow(link: TextLink, box: Box): void;
  /** The mouse rests on a link, or the user wants to know about the one at the caret. */
  hovered(link: TextLink, box: Box): void;
  /** The same two for an underlined word of the Compendium. */
  followMention(mention: Mention, word: string, box: Box): void;
  hoveredMention(mention: Mention, word: string, box: Box): void;
  left(): void;
}

/** A part of the text that a link takes the place of. */
export interface LinkSpot {
  readonly block: number;
  readonly start: number;
  readonly end: number;
  /** What is there. */
  readonly text: string;
}

/** How long the mouse rests on a link before the card shows. */
export const HOVER_MS = 500;

/** `name#place|words`, as in the brackets of a link. */
export function partsOf(typed: string): Pick<LinkQuery, "name" | "place" | "words"> {
  const bar = typed.indexOf("|");
  const target = bar < 0 ? typed : typed.slice(0, bar);
  const hash = target.indexOf("#");
  return {
    name: (hash < 0 ? target : target.slice(0, hash)).trim(),
    place: hash < 0 ? "" : target.slice(hash).trim(),
    words: bar < 0 ? null : typed.slice(bar + 1).trim(),
  };
}

/** Whether a link to a file can say this (`link_target_is_writable` in lexi-core). */
export function isWritable(target: string): boolean {
  return target !== "" && target.trim() === target && !/[[\]|\\\n\r]/.test(target);
}

export class Linking {
  links: PageLinks | null = null;
  /** Where the brackets are that the list is open for. */
  private open: Position | null = null;
  /** So many characters were typed just now. */
  private typedLast = 0;
  private hoverTimer: ReturnType<typeof setTimeout> | undefined;
  private over: Element | Mention | null = null;
  /** Pressed with Ctrl on a link or an underlined word, which a click there follows. */
  private pressed: TextLink | Mention | null = null;

  constructor(
    private readonly core: ViewCore,
    private readonly mentions: Mentions,
    private readonly isComposing: () => boolean,
    /** Puts the link in the place of what was typed. */
    private readonly put: (spot: LinkSpot, to: string, words: string) => void,
  ) {}

  /** Whether the list is open, so that what is typed belongs to it. */
  get isOpen(): boolean {
    return this.open !== null;
  }

  /** To call when text is typed, before `update`. */
  typed(text: string): void {
    this.typedLast = text.length;
  }

  /** Looks at the text before the caret, after each change and move of the caret. */
  update(): void {
    // What an input method writes counts once it is done.
    if (this.isComposing()) return;
    const typed = this.typedLast;
    this.typedLast = 0;
    if (!this.links?.hasFiles || (!this.open && typed === 0)) return;
    const text = this.before();
    if (text === null) {
      this.close();
      return;
    }
    const { head, before } = text;
    if (this.open && (this.open.block !== head.block || !before.startsWith("[[", this.open.offset))) this.close();
    if (!this.open) {
      const start = before.search(/\[\[[^[\]\n]*$/);
      // Only brackets that were typed now, not those that the caret came to.
      if (start < 0 || start + 1 < before.length - typed) return;
      this.open = { block: head.block, offset: start };
    }
    const start = this.open.offset;
    const inside = before.slice(start + 2);
    const box = this.core.page.range(head.block, [start, start + 2])?.getBoundingClientRect();
    if (/^[^[\]\n]*\]\]$/.test(inside) && typed > 0) this.closed(start, inside.slice(0, -2), before);
    // One bracket: the second one is about to come.
    else if (/^[^[\]\n]*\]$/.test(inside)) this.links.queried(null);
    else if (!/^[^[\]\n]*$/.test(inside) || !box) this.close();
    else this.links.queried({ ...partsOf(inside), box });
  }

  /** The text of the block up to the caret, or null if there is no caret in a text. */
  private before(): { head: Position; before: string } | null {
    const ed = this.core.editor;
    if (!ed || document.activeElement !== this.core.host) return null;
    const { anchor, head } = selection(ed);
    if (anchor.block !== head.block || anchor.offset !== head.offset || this.core.page.isAtomicAt(head)) return null;
    return { head, before: this.core.page.block(head.block)?.text.slice(0, head.offset) ?? "" };
  }

  /** The user has typed both ends: `[[Mara Voss]]`. */
  private closed(start: number, inside: string, before: string): void {
    const block = this.open?.block ?? 0;
    this.close();
    const { name, place, words } = partsOf(inside);
    const to = name + place;
    if (!isWritable(to)) return;
    const spot = { block, start, end: before.length, text: before.slice(start) };
    // After the change that this is a part of.
    queueMicrotask(() => this.put(spot, to, words || to));
  }

  /** The brackets with what is typed after them, for a link to take their place. */
  get spot(): LinkSpot | null {
    const text = this.open && this.before();
    if (!this.open || !text) return null;
    const { block, offset } = this.open;
    return { block, start: offset, end: text.before.length, text: text.before.slice(offset) };
  }

  /** Takes the list away. What was typed stays as it is. */
  close(): void {
    if (!this.open) return;
    this.open = null;
    this.links?.queried(null);
  }

  /** Whether a key press was for the list. */
  keyDown(e: KeyboardEvent): boolean {
    this.leave();
    if (e.key === "Control") this.showFollowing(true);
    if (!this.open || this.isComposing() || isInputMethodKey(e)) return false;
    if (e.ctrlKey || e.altKey || e.metaKey || e.shiftKey || !this.links?.key(e.key)) return false;
    // Escape ends it, and with Enter or Tab the user has chosen: what is typed next is not
    // for the list, even if the link takes a moment to come.
    if (!e.key.startsWith("Arrow")) this.close();
    return true;
  }

  // Following

  /** Links look as if they can be clicked while Ctrl is held. */
  showFollowing(on: boolean): void {
    this.core.host.classList.toggle("following", on && this.links !== null);
  }

  /** The link that something on the page is in. */
  private linkOf(target: EventTarget | null): { el: Element; link: TextLink } | null {
    const ed = this.core.editor;
    const el = target instanceof Element ? target.closest(".link") : null;
    if (!ed || !el || !this.core.host.contains(el) || !blockElementOf(this.core.host, el)) return null;
    const at = toEnginePosition(this.core.host, el, 0);
    const link = at && linkAt(ed, at);
    return link && { el, link };
  }

  /** The underlined word under the mouse. It is no element, so this goes by the place. */
  private mentionUnder({ clientX: x, clientY: y }: MouseEvent): Mention | null {
    if (!this.mentions.active || !this.links) return null;
    const { host, page } = this.core;
    const point = document.caretRangeFromPoint(x, y);
    if (!point || !blockElementOf(host, point.startContainer)) return null;
    const at = toEnginePosition(host, point.startContainer, point.startOffset);
    const mention = at && !page.isAtomicAt(at) ? this.mentions.at(at) : null;
    // Next to a line the nearest place in it is given.
    const boxes = mention ? Array.from(page.range(mention.block, [mention.start, mention.end])?.getClientRects() ?? []) : [];
    return boxes.some((b) => b.left <= x && x <= b.right && b.top <= y && y <= b.bottom) ? mention : null;
  }

  /** The link at the caret, or the first one in the selection. */
  get here(): TextLink | null {
    const ed = this.core.editor;
    return ed ? selectedLink(ed) : null;
  }

  /** The underlined word that the caret or the whole selection is in. */
  get mentionHere(): Mention | null {
    const ed = this.core.editor;
    if (!ed || !this.mentions.active) return null;
    const { anchor, head } = selection(ed);
    const mention = this.mentions.at(head);
    return mention && anchor.block === head.block && mention.start <= anchor.offset && anchor.offset <= mention.end ? mention : null;
  }

  private wordOf({ block, start, end }: Mention): string {
    return this.core.page.block(block)?.text.slice(start, end) ?? "";
  }

  /** Returns whether a press of the mouse is for a link, and not for the caret. */
  mouseDown(e: MouseEvent): boolean {
    this.leave();
    const isMeant = e.button === 0 && (e.ctrlKey || e.metaKey) && !this.isComposing();
    this.pressed = isMeant && this.links ? (this.linkOf(e.target)?.link ?? this.mentionUnder(e)) : null;
    return this.pressed !== null;
  }

  click(e: MouseEvent): void {
    const { pressed } = this;
    this.pressed = null;
    if (pressed && "entries" in pressed) {
      const box = this.boxOf(pressed);
      if (box && this.mentionUnder(e) === pressed) this.links?.followMention(pressed, this.wordOf(pressed), box);
      return;
    }
    const found = pressed && this.linkOf(e.target);
    if (!found || found.link.block !== pressed.block || found.link.start !== pressed.start) return;
    this.links?.follow(found.link, found.el.getBoundingClientRect());
  }

  // The card

  mouseMove(e: MouseEvent): void {
    this.showFollowing(e.ctrlKey || e.metaKey);
    const el = e.target instanceof Element && e.buttons === 0 ? e.target.closest(".link") : null;
    const over = el ?? (e.buttons === 0 ? this.mentionUnder(e) : null);
    if (over === this.over) return;
    this.leave();
    this.over = over;
    const mention = over && "entries" in over ? over : null;
    this.core.host.classList.toggle("over-mention", mention !== null);
    if (!over || !this.links) return;
    this.hoverTimer = setTimeout(() => {
      if (mention) {
        const box = this.boxOf(mention);
        const isThere = this.mentions.at({ block: mention.block, offset: mention.start }) === mention;
        if (box && isThere && !this.isComposing()) this.links?.hoveredMention(mention, this.wordOf(mention), box);
        return;
      }
      const found = !el || this.isComposing() || !el.isConnected ? null : this.linkOf(el);
      if (!found) return;
      this.links?.hovered(found.link, found.el.getBoundingClientRect());
    }, HOVER_MS);
  }

  followHere(): void {
    const link = this.here;
    const mention = link ? null : this.mentionHere;
    const box = this.boxOf(link ?? mention);
    if (!box) return;
    if (link) this.links?.follow(link, box);
    else if (mention) this.links?.followMention(mention, this.wordOf(mention), box);
  }

  private boxOf(at: TextLink | Mention | null): Box | undefined {
    if (!at) return undefined;
    const { block, start, end } = at;
    return this.core.page.range(block, [start, end])?.getBoundingClientRect();
  }

  /** Shows the card of the link or the underlined word at the caret. */
  showHere(): void {
    const link = this.here;
    const mention = link ? null : this.mentionHere;
    const box = this.boxOf(link ?? mention);
    if (!box) return;
    this.leave();
    if (link) this.links?.hovered(link, box);
    else if (mention) this.links?.hoveredMention(mention, this.wordOf(mention), box);
  }

  /** The card goes, or does not come. */
  leave(): void {
    clearTimeout(this.hoverTimer);
    this.over = null;
    this.core.host.classList.remove("over-mention");
    this.links?.left();
  }

  destroy(): void {
    clearTimeout(this.hoverTimer);
    this.links = null;
  }
}
