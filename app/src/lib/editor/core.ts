// What the parts of the editor view share. `view.ts` implements it; input,
// composition, clipboard and selection work through it, so that every change to the
// document takes the same way: a command on the engine, then a redraw.

import type { Editor } from "../engine";
import type { Caret } from "./caret";
import type { Page } from "./page";

export interface ViewCore {
  /** The editable element that holds the blocks. */
  readonly host: HTMLElement;
  /** The engine's open document. */
  readonly editor: Editor | undefined;
  readonly page: Page;
  readonly caret: Caret;
  /** Runs an engine command, then redraws and measures from `t0`. */
  run(t0: number, command: () => unknown): void;
  updateCaret(): void;
}
