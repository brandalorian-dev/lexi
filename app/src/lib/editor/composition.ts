// Composition: input methods and dead keys (ADR-0011).
//
// A composition cannot be cancelled: the webview edits the block freely, and when it
// ends the difference is applied to the engine as one edit and the block is redrawn.
// Nothing here relies on one order of events: some setups send no compositionstart.

import { selection, setSelection } from "../engine";
import type { ViewCore } from "./core";
import { diffText } from "./diff";
import { blockElementOf } from "./positions";
import { BLOCK_ATTR, blockId, domText, isAtomic } from "./render";

export class Composition {
  /** True from the start of a composition until it is applied to the engine. */
  active = false;
  /** The block the composition writes in. */
  private block: number | undefined;
  /** The composition started on a scene break or raw block, which holds no text. */
  private atomic = false;
  /** The text of the last compositionend. */
  private data = "";
  /**
   * When the composition replaced a selection, the time that was: its text is
   * inserted as of then, so that both are one undo step however long it took.
   */
  private replacedAt: number | undefined;
  private finishTimer: ReturnType<typeof setTimeout> | undefined;

  constructor(private readonly core: ViewCore) {}

  /** Forgets a composition in progress (another document was opened). */
  reset(): void {
    clearTimeout(this.finishTimer);
    this.finishTimer = undefined;
    this.active = false;
    this.block = undefined;
    this.replacedAt = undefined;
    this.core.host.classList.remove("composing");
  }

  start(): void {
    const ed = this.core.editor;
    if (!ed) return;

    if (this.finishTimer !== undefined) {
      // The last composition ended but is not applied yet: some input methods
      // (Korean) end one syllable and start the next in the same keystroke. In the
      // same block, one reconcile at the end covers both; elsewhere, apply it now.
      clearTimeout(this.finishTimer);
      this.finishTimer = undefined;
      const here = blockElementOf(this.core.host, document.getSelection()?.focusNode ?? null);
      if (!this.atomic && here && blockId(here) === this.block) return;
      this.finish();
    }

    // Delete a selection through the engine first, so that the composition only
    // writes inside one block instead of deleting across blocks in the DOM.
    const s = selection(ed);
    if (s.anchor.block !== s.head.block || s.anchor.offset !== s.head.offset) {
      const t0 = performance.now();
      this.core.run(t0, () => ed.insertText("", t0));
      this.replacedAt = t0;
    }

    const head = selection(ed).head;
    const el = this.core.page.element(head.block);
    this.active = true;
    this.block = head.block;
    // On a scene break or raw block the text lands outside every block; it is
    // taken from the compositionend event instead.
    this.atomic = !el || isAtomic(el);
    this.data = "";
    this.core.host.classList.add("composing");
    this.core.updateCaret();
  }

  end(e: CompositionEvent): void {
    if (!this.active && this.core.editor) {
      // No compositionstart and no composition input before it: the webview has
      // already written. The block the caret is in is compared with the engine's.
      const here = blockElementOf(this.core.host, document.getSelection()?.focusNode ?? null);
      if (here) {
        this.active = true;
        this.block = blockId(here);
        this.atomic = isAtomic(here);
      }
    }
    this.data = e.data ?? "";
    // Some webviews send the last input after compositionend: let it land first.
    this.finishTimer = setTimeout(() => this.finish(), 0);
  }

  /** Applies a composition to the engine and redraws what the webview changed. */
  finish(): void {
    clearTimeout(this.finishTimer);
    this.finishTimer = undefined;
    const ed = this.core.editor;
    const id = this.block;
    const atomic = this.atomic;
    const data = this.data;
    const replacedAt = this.replacedAt;
    this.replacedAt = undefined;
    this.active = false;
    this.block = undefined;
    this.atomic = false;
    this.data = "";
    this.core.host.classList.remove("composing");
    if (!ed || id === undefined) return;

    const t0 = performance.now();
    const typedAt = replacedAt ?? t0;
    this.core.run(t0, () => {
      const el = this.core.page.element(id);
      const before = this.core.page.block(id);
      const neighbours = el ? [el.previousElementSibling, el.nextElementSibling] : [];
      this.core.page.removeStrayNodes();
      if (atomic || !el || !before || !el.isConnected) {
        // Typing on a scene break adds a paragraph after it, as for any key.
        if (data) ed.insertText(data, typedAt);
      } else {
        const change = diffText(before.text, domText(el));
        if (change) {
          setSelection(ed, {
            anchor: { block: id, offset: change.start },
            head: { block: id, offset: change.endOld },
          });
          if (change.text) ed.insertText(change.text, typedAt);
          else ed.deleteSelection(t0);
        }
        // Redraw the block either way: the webview's DOM edits are discarded.
        this.core.page.redraw(id);
      }
      // A webview may have written next door, for example at the end of the block
      // before a scene break.
      for (const n of neighbours) {
        if (n instanceof HTMLElement && n.hasAttribute(BLOCK_ATTR)) this.core.page.redrawIfChanged(blockId(n));
      }
      this.core.page.checkForLostBlocks();
    });
  }
}
