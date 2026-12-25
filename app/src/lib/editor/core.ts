// What the parts of the editor view share. `view.ts` implements it; input,
// composition, clipboard and selection work through it, so that every change to the
// document takes the same way: a command on the engine, then a redraw.

import type { Editor, Position } from "../engine";
import type { Caret } from "./caret";
import type { Page } from "./page";

export interface ViewCore {
  /** The editable element that holds the blocks. */
  readonly host: HTMLElement;
  /** The engine's open document. */
  readonly editor: Editor | undefined;
  readonly page: Page;
  readonly caret: Caret;
  /**
   * While the mouse drags over a scene break or raw block: the selection's end, which
   * the webview must not move.
   */
  heldEnd: Position | null;
  /** Puts the focus in the page. The webview's selection is the caller's to set. */
  takeFocus(): void;
  /** Runs an engine command, then redraws and measures from `t0`. */
  run(t0: number, command: () => unknown): void;
  /** Types text at the engine's selection, with the typing aids if they are on. Inside `run`. */
  type(text: string, t0: number): void;
  updateCaret(): void;
}
