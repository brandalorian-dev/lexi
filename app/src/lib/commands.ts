// The command table (M2_PLAN section 3.1): every command once, with its label, its
// keys and what it does. Shortcuts read it now; the toolbar and the menus will, so
// a command behaves the same from every place.

import type { MarkName } from "./engine";

/** What the commands need from the editor view. */
export interface CommandView {
  /** An input method is writing: no command runs until it is done. */
  readonly composing: boolean;
  readonly canUndo: boolean;
  readonly canRedo: boolean;
  undo(): void;
  redo(): void;
  toggleMark(mark: MarkName): void;
}

export interface CommandContext {
  /** The editor view, once the engine has loaded. */
  readonly view: CommandView | undefined;
  toggleDebugPanel(): void;
}

export interface Command {
  readonly name: string;
  readonly label: string;
  /** Keys as shown to the user, for example "Ctrl+Shift+Z". The first is the main one. */
  readonly keys: readonly string[];
  /** Where the keys work: only with the focus in the page, or anywhere in the window. */
  readonly scope: "page" | "window";
  run(context: CommandContext): void;
  /** Whether the command can run now. Left out when it always can. */
  isAvailable?(context: CommandContext): boolean;
  /** Whether the command is on at the selection, for a toolbar button (step 4). */
  isActive?(context: CommandContext): boolean;
}

function mark(name: MarkName, label: string, key: string): Command {
  return {
    name,
    label,
    keys: [key],
    scope: "page",
    run: ({ view }) => view?.toggleMark(name),
    isAvailable: ({ view }) => view !== undefined,
  };
}

export const COMMANDS: readonly Command[] = [
  {
    name: "undo",
    label: "Undo",
    keys: ["Ctrl+Z"],
    scope: "page",
    run: ({ view }) => view?.undo(),
    isAvailable: ({ view }) => view?.canUndo ?? false,
  },
  {
    name: "redo",
    label: "Redo",
    keys: ["Ctrl+Y", "Ctrl+Shift+Z"],
    scope: "page",
    run: ({ view }) => view?.redo(),
    isAvailable: ({ view }) => view?.canRedo ?? false,
  },
  mark("bold", "Bold", "Ctrl+B"),
  mark("italic", "Italic", "Ctrl+I"),
  mark("underline", "Underline", "Ctrl+U"),
  {
    name: "debugPanel",
    label: "Debug panel",
    keys: ["Ctrl+Shift+D"],
    scope: "window",
    run: (context) => context.toggleDebugPanel(),
  },
];
