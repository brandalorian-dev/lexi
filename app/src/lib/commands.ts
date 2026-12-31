// The command table (M2_PLAN section 3.1): every command once, with its label, its
// keys and what it does. Shortcuts, the toolbar and the right-click menu read it, so a
// command behaves the same from every place.

import type { PaneName, ZoomChange } from "./settings";
import type { Align, BlockKind, Coverage, MarkName, SelectionState } from "./engine";
import type { Possible } from "./project";

/** What the commands need from the editor view. */
export interface CommandView {
  /** An input method is writing: no command runs until it is done. */
  readonly composing: boolean;
  /** Ends what an input method is writing and applies it, for a command chosen with the mouse. */
  finishComposition(): Promise<void>;
  /** Puts the focus back in the page, with the selection it had. */
  focus(): void;
  undo(): void;
  redo(): void;
  toggleMark(mark: MarkName): void;
  setBlockKind(kind: BlockKind, level: number): void;
  setAlign(align: Align): void;
  insertSceneBreak(): void;
  selectAll(): void;
  /** Whether the caret or the selection is in a link. */
  readonly isInLink: boolean;
  /** Whether it is in an underlined word of the Compendium. */
  readonly isInMention: boolean;
  followLink(): void;
  /** Shows what the link leads to. */
  showLink(): void;
  /** Takes the links in the selection away. Their words stay. */
  removeLinks(): void;
  /** Whether there is something to copy or cut. */
  readonly canCopy: boolean;
  copy(): void;
  cut(): void;
  /** The editable element. */
  readonly element: HTMLElement;
}

/** What the commands need from the open project. */
export interface CommandProjects {
  readonly isOpen: boolean;
  /** Asks for the name and place of a new project. */
  create(): void;
  /** Asks which project to open. */
  pick(): Promise<void>;
  close(): Promise<void>;
}

/** What the commands need from the Explorer: they are about the selected items. */
export interface CommandExplorer {
  readonly possible: Possible;
  /** Shows the file in the half of the window that is not used now. */
  openAcross(): Promise<void>;
  newFolder(): void;
  rename(): void;
  /** Asks for the folder. */
  moveTo(): void;
  moveUp(): Promise<void>;
  moveDown(): Promise<void>;
  archive(): Promise<void>;
  restore(): Promise<void>;
  /** Asks, and puts them in the recycle bin. */
  remove(): Promise<void>;
  sort(): Promise<void>;
  readonly canShowCards: boolean;
  /** Shows the selected folder as cards, or from there the text of the selected card. */
  showCards(): Promise<void>;
  readonly canEditAbstract: boolean;
  /** Lets the user write the abstract of the selected card. */
  editAbstract(): void;
  /** Whether there is an operation to undo. */
  readonly canUndo: boolean;
  undo(): Promise<void>;
  /** Takes the notice about the operation away, and with it the way to undo it. */
  dismiss(): void;
  /** Whether links name files that another program has renamed or moved. */
  readonly hasLinksLeft: boolean;
  /** Lets them follow. */
  updateLinks(): Promise<void>;
  leaveLinks(): void;
}

/** What the commands need from the tabs with the open files. */
export interface CommandFile {
  newFile(): Promise<void>;
  open(): Promise<void>;
  save(): Promise<void>;
  saveAs(): Promise<void>;
  closeTab(): Promise<void>;
  nextTab(): Promise<void>;
  previousTab(): Promise<void>;
  /** Whether the shown tab can go to the other half of the window. */
  readonly canMoveAcross: boolean;
  moveAcross(): Promise<void>;
  /** Shows the details of the shown file in a tab of their own; from there, its text. */
  showDetails(across?: boolean): Promise<void>;
}

/** What the commands need from a document of which something else than the text shows. */
export interface CommandViewed {
  /** Cards have one only while a file is selected. */
  readonly hasDocument: boolean;
  readonly canUndo: boolean;
  readonly canRedo: boolean;
  /** Both leave the focus in the view, unless the text shows then. */
  undo(): void;
  redo(): void;
  focus(): void;
}

/** What the commands need from the layout of the window. */
export interface CommandLayout {
  /** Only the page shows, over the whole screen. */
  readonly focusMode: boolean;
  toggleFocusMode(): void;
  readonly findBarShown: boolean;
  isPaneShown(pane: PaneName): boolean;
  togglePane(pane: PaneName): void;
  /** Puts the focus in the next pane that shows (1), or the one before (-1). */
  goToPane(by: 1 | -1): void;
}

export interface CommandContext {
  /** The editor view, while it shows a document. */
  readonly view: CommandView | undefined;
  /** The document of the view that shows in place of a page, if one does. */
  readonly viewed?: CommandViewed | undefined;
  /** What is on at the selection, once the engine has loaded. */
  readonly selection: SelectionState | null;
  /** The tabs, once the engine has loaded. */
  readonly file: CommandFile | undefined;
  readonly projects: CommandProjects | undefined;
  /** The Explorer, while a project is open. */
  readonly explorer: CommandExplorer | undefined;
  readonly layout: CommandLayout;
  /** Asks what the selected words are to lead to, or a new link at the caret. */
  linkTo(): void;
  /** Pastes what is on the clipboard, without its formatting if `plain`. */
  paste(plain: boolean): void;
  zoom(change: ZoomChange): void;
  /** Opens the find bar, with the row for replacing if `replace`. */
  find(replace: boolean): void;
  /** Goes to a match. Without anything to look for it opens the find bar. */
  findNext(direction: "next" | "previous"): void;
  /** Whether quotes, dashes and ellipses are improved as they are typed. */
  readonly typingAids: boolean;
  /** Whether the words of the Compendium are underlined. */
  readonly mentionsShown: boolean;
  toggleMentions(): void;
  toggleTypingAids(): void;
  focusToolbar(): void;
  toggleDebugPanel(): void;
  showAbout(): void;
  showSettings(): void;
}

export interface Command {
  readonly name: string;
  readonly label: string;
  /** Keys as shown to the user, for example "Ctrl+Shift+Z". The first is the main one; there may be none. */
  readonly keys: readonly string[];
  /**
   * Where the keys work: only with the focus in the page, only in the Explorer's tree,
   * anywhere but in a field with something typed in it (which has its own undo), or
   * anywhere in the window.
   */
  readonly scope: "page" | "explorer" | "document" | "window";
  /** The command puts the focus where it belongs itself, not back in the page. */
  readonly movesFocus?: true;
  /** The webview acts on the keys and sends an event that the view handles. */
  readonly webviewKeys?: true;
  /** The keys are only the command's when it can run and nothing else has used them. */
  readonly leavesKeys?: true;
  /** Holding the keys down runs it only once. */
  readonly once?: boolean;
  run(context: CommandContext): void;
  /** Whether the command can run now. Left out when it always can. */
  isAvailable?(context: CommandContext): boolean;
  /** Whether what the command sets is on in all, some or none of the selection. */
  coverage?(context: CommandContext): Coverage;
}

function mark(name: MarkName, label: string, key: string): Command {
  return {
    name,
    label,
    keys: [key],
    scope: "page",
    run: ({ view }) => view?.toggleMark(name),
    isAvailable: ({ view }) => view !== undefined,
    coverage: ({ selection }) => selection?.[name] ?? "none",
  };
}

/** "all" if `wanted` is the only one of the values, "some" if it is one of several. */
function among<T>(values: readonly T[] | undefined, wanted: (value: T) => boolean): Coverage {
  if (!values?.some(wanted)) return "none";
  return values.length === 1 ? "all" : "some";
}

/** Whether the selection touches text: a scene break has no style or alignment to set. */
function hasText({ selection }: CommandContext): boolean {
  return (selection?.kinds.length ?? 0) > 0;
}

function style(name: string, label: string, key: string, kind: BlockKind, level = 0): Command {
  return {
    name,
    label,
    keys: [key],
    scope: "page",
    run: ({ view }) => view?.setBlockKind(kind, level),
    isAvailable: hasText,
    coverage: ({ selection }) => among(selection?.kinds, (k) => k.kind === kind && k.level === level),
  };
}

function align(name: string, label: string, key: string, value: Align): Command {
  return {
    name,
    label,
    keys: [key],
    scope: "page",
    run: ({ view }) => view?.setAlign(value),
    isAvailable: hasText,
    coverage: ({ selection }) => among(selection?.aligns, (a) => a === value),
  };
}

/** `needsFile`: it is about the document that is shown. */
function fileCommand(name: Exclude<keyof CommandFile, "canMoveAcross" | "moveAcross" | "showDetails">, label: string, key: string, needsFile = true): Command {
  return {
    name,
    label,
    keys: [key],
    scope: "window",
    once: name !== "nextTab" && name !== "previousTab",
    run: ({ file }) => void file?.[name](),
    isAvailable: ({ file, view, viewed }) =>
      file !== undefined && (!needsFile || view !== undefined || (viewed !== undefined && (name === "closeTab" || viewed.hasDocument))),
  };
}

function zoom(change: ZoomChange, name: string, label: string, key: string): Command {
  return { name, label, keys: [key], scope: "window", run: (context) => context.zoom(change) };
}

export const NEW_FILE = fileCommand("newFile", "New", "Ctrl+N", false);

/** The buttons in the window's header. */
export const FILE_COMMANDS: readonly Command[] = [
  NEW_FILE,
  fileCommand("open", "Open…", "Ctrl+O", false),
  fileCommand("save", "Save", "Ctrl+S"),
  fileCommand("saveAs", "Save As…", "Ctrl+Shift+S"),
];

export const CLOSE_TAB = fileCommand("closeTab", "Close tab", "Ctrl+W");

export const MOVE_ACROSS: Command = {
  name: "moveAcross",
  label: "Move to the other half",
  keys: ["F4"],
  scope: "window",
  once: true,
  run: ({ file }) => void file?.moveAcross(),
  isAvailable: ({ file, layout }) => (file?.canMoveAcross ?? false) && !layout.focusMode,
};

/** The button for it is in the Information pane. */
export const DETAILS: Command = {
  name: "details",
  label: "Details in a tab",
  keys: ["Shift+F9"],
  scope: "window",
  once: true,
  run: ({ file }) => void file?.showDetails(),
  isAvailable: ({ file, view, viewed, layout }) => file !== undefined && (view !== undefined || viewed?.hasDocument === true) && !layout.focusMode,
};

export const TAB_COMMANDS: readonly Command[] = [
  CLOSE_TAB,
  MOVE_ACROSS,
  DETAILS,
  fileCommand("nextTab", "Next tab", "Ctrl+Tab", false),
  fileCommand("previousTab", "Previous tab", "Ctrl+Shift+Tab", false),
];

function projectCommand(
  name: string,
  label: string,
  keys: readonly string[],
  run: (projects: CommandProjects) => unknown,
  needsProject = false,
): Command {
  return {
    name,
    label,
    keys,
    scope: "window",
    once: true,
    movesFocus: true,
    run: ({ projects }) => void (projects && run(projects)),
    isAvailable: ({ projects }) => projects !== undefined && (!needsProject || projects.isOpen),
  };
}

export const NEW_PROJECT = projectCommand("newProject", "New project…", ["Ctrl+Shift+N"], (p) => p.create());
export const OPEN_PROJECT = projectCommand("openProject", "Open project…", ["Ctrl+Shift+O"], (p) => p.pick());
export const CLOSE_PROJECT = projectCommand("closeProject", "Close project", [], (p) => p.close(), true);

// The Explorer's right-click menu, besides New, and its keys.

function explorerCommand(
  name: "newFolder" | keyof Possible,
  label: string,
  keys: readonly string[] = [],
  once = true,
): Command {
  return {
    name,
    label,
    keys,
    scope: "explorer",
    once,
    movesFocus: true,
    run: ({ explorer }) => void explorer?.[name](),
    isAvailable: ({ explorer }) => explorer !== undefined && (name === "newFolder" || explorer.possible[name]),
  };
}

export const OPEN_ACROSS = explorerCommand("openAcross", "Open in the other half");
export const NEW_FOLDER = explorerCommand("newFolder", "New folder…");
export const RENAME = explorerCommand("rename", "Rename…", ["F2"]);
export const MOVE_TO = explorerCommand("moveTo", "Move to…");
export const MOVE_UP = explorerCommand("moveUp", "Move up", ["Alt+Up"], false);
export const MOVE_DOWN = explorerCommand("moveDown", "Move down", ["Alt+Down"], false);
export const ARCHIVE = explorerCommand("archive", "Move to Archive");
export const RESTORE = explorerCommand("restore", "Restore from Archive");
export const DELETE = explorerCommand("remove", "Delete…", ["Delete"]);
export const SORT = explorerCommand("sort", "Sort by name");

/** Also a button in the row of a folder. */
export const SHOW_CARDS: Command = {
  name: "showCards",
  label: "Show as cards",
  keys: ["Shift+F8"],
  scope: "window",
  once: true,
  movesFocus: true,
  run: ({ explorer }) => void explorer?.showCards(),
  isAvailable: ({ explorer, layout }) => (explorer?.canShowCards ?? false) && !layout.focusMode,
};

/** On the cards only. */
export const EDIT_ABSTRACT: Command = {
  name: "editAbstract",
  label: "Write the abstract",
  keys: ["Shift+F2"],
  scope: "explorer",
  once: true,
  movesFocus: true,
  run: ({ explorer }) => explorer?.editAbstract(),
  isAvailable: ({ explorer }) => explorer?.canEditAbstract ?? false,
};

/** In the status bar after an operation. Ctrl+Z is for the text. */
export const UNDO_OPERATION: Command = {
  name: "undoOperation",
  label: "Undo",
  keys: [],
  scope: "explorer",
  movesFocus: true,
  run: ({ explorer }) => void explorer?.undo(),
  isAvailable: ({ explorer }) => explorer?.canUndo ?? false,
};

/** In the status bar after another program has renamed or moved a file that links lead to. */
export const UPDATE_LINKS: Command = {
  name: "updateLinks",
  label: "Update Links",
  keys: [],
  scope: "explorer",
  movesFocus: true,
  run: ({ explorer }) => void explorer?.updateLinks(),
  isAvailable: ({ explorer }) => explorer?.hasLinksLeft ?? false,
};

/** Next to it: the links are to stay as they are. */
export const LEAVE_LINKS: Command = {
  name: "leaveLinks",
  label: "Dismiss",
  keys: [],
  scope: "explorer",
  movesFocus: true,
  run: ({ explorer }) => explorer?.leaveLinks(),
  isAvailable: ({ explorer }) => explorer?.hasLinksLeft ?? false,
};

/** Next to UNDO_OPERATION: the operation is as it should be. */
export const DISMISS_OPERATION: Command = {
  name: "dismissOperation",
  label: "Dismiss",
  keys: [],
  scope: "explorer",
  movesFocus: true,
  run: ({ explorer }) => explorer?.dismiss(),
  isAvailable: ({ explorer }) => explorer?.canUndo ?? false,
};

// The parts of the toolbar above the page, in order.

export const HISTORY_COMMANDS: readonly Command[] = [
  {
    name: "undo",
    label: "Undo",
    keys: ["Ctrl+Z"],
    scope: "document",
    run: ({ view, viewed }) => (view ?? viewed)?.undo(),
    isAvailable: ({ selection, viewed }) => (selection ?? viewed)?.canUndo ?? false,
  },
  {
    name: "redo",
    label: "Redo",
    keys: ["Ctrl+Y", "Ctrl+Shift+Z"],
    scope: "document",
    run: ({ view, viewed }) => (view ?? viewed)?.redo(),
    isAvailable: ({ selection, viewed }) => (selection ?? viewed)?.canRedo ?? false,
  },
];

/** The entries of the style list. */
export const STYLE_COMMANDS: readonly Command[] = [
  style("paragraph", "Paragraph", "Ctrl+Alt+0", "paragraph"),
  ...[1, 2, 3, 4, 5, 6].map((n) => style(`heading${n}`, `Heading ${n}`, `Ctrl+Alt+${n}`, "heading", n)),
  style("quote", "Block quote", "Ctrl+Shift+Q", "quote"),
];

export const MARK_COMMANDS: readonly Command[] = [
  mark("bold", "Bold", "Ctrl+B"),
  mark("italic", "Italic", "Ctrl+I"),
  mark("underline", "Underline", "Ctrl+U"),
  mark("strikethrough", "Strikethrough", "Ctrl+Shift+X"),
];

export const ALIGN_COMMANDS: readonly Command[] = [
  align("alignLeft", "Align left", "Ctrl+L", "left"),
  align("alignCenter", "Centre", "Ctrl+E", "center"),
  align("alignRight", "Align right", "Ctrl+R", "right"),
  align("justify", "Justify", "Ctrl+J", "justify"),
];

export const INSERT_COMMANDS: readonly Command[] = [
  {
    name: "sceneBreak",
    label: "Scene break",
    keys: ["Ctrl+Enter"],
    scope: "page",
    run: ({ view }) => view?.insertSceneBreak(),
    isAvailable: ({ view }) => view !== undefined,
  },
];

function linkCommand(name: "followLink" | "showLink" | "removeLinks", label: string, keys: readonly string[]): Command {
  return {
    name,
    label,
    keys,
    scope: "page",
    once: true,
    // Another page may show, or the focus is there already.
    movesFocus: true,
    run: ({ view }) => view?.[name](),
    isAvailable: ({ view }) => view !== undefined && (view.isInLink || (name !== "removeLinks" && view.isInMention)),
  };
}

export const LINK_TO: Command = {
  name: "linkTo",
  label: "Link to…",
  keys: ["Ctrl+K"],
  scope: "page",
  once: true,
  movesFocus: true,
  run: (context) => context.linkTo(),
  isAvailable: hasText,
};

/** In the right-click menu of the page. */
export const LINK_COMMANDS: readonly Command[] = [
  LINK_TO,
  linkCommand("followLink", "Follow link", ["Alt+Enter"]),
  linkCommand("showLink", "About this link", ["Ctrl+Shift+K"]),
  linkCommand("removeLinks", "Remove link", []),
];

export const FIND: Command = {
  name: "find",
  label: "Find",
  keys: ["Ctrl+F"],
  scope: "window",
  movesFocus: true,
  run: (context) => context.find(false),
  isAvailable: ({ view }) => view !== undefined,
};

export const REPLACE: Command = {
  name: "replace",
  label: "Find and replace",
  keys: ["Ctrl+H"],
  scope: "window",
  movesFocus: true,
  run: (context) => context.find(true),
  isAvailable: ({ view }) => view !== undefined,
};

export const FIND_NEXT: Command = {
  name: "findNext",
  label: "Next match",
  keys: ["F3"],
  scope: "window",
  movesFocus: true,
  run: (context) => context.findNext("next"),
  isAvailable: ({ view }) => view !== undefined,
};

export const FIND_PREVIOUS: Command = {
  name: "findPrevious",
  label: "Previous match",
  keys: ["Shift+F3"],
  scope: "window",
  movesFocus: true,
  run: (context) => context.findNext("previous"),
  isAvailable: ({ view }) => view !== undefined,
};

export const ZOOM_OUT = zoom("out", "zoomOut", "Zoom out", "Ctrl+Minus");
export const ZOOM_RESET = zoom("reset", "zoomReset", "Actual size", "Ctrl+0");
export const ZOOM_IN = zoom("in", "zoomIn", "Zoom in", "Ctrl+Plus");

export const TYPING_AIDS: Command = {
  name: "typingAids",
  label: "Smart punctuation: curly quotes, dashes and ellipses as you type",
  keys: [],
  scope: "window",
  run: (context) => context.toggleTypingAids(),
  coverage: ({ typingAids }) => (typingAids ? "all" : "none"),
};

/** Without a button; the settings have it too. */
const MENTIONS: Command = {
  name: "mentions",
  label: "Underline the names and keywords of the Compendium",
  keys: ["Alt+U"],
  scope: "window",
  once: true,
  run: (context) => context.toggleMentions(),
  isAvailable: ({ layout }) => !layout.focusMode,
  coverage: ({ mentionsShown }) => (mentionsShown ? "all" : "none"),
};

function paneCommand(pane: PaneName, name: string, label: string, key: string): Command {
  return {
    name,
    label,
    keys: [key],
    scope: "window",
    once: true,
    run: ({ layout }) => layout.togglePane(pane),
    isAvailable: ({ layout }) => !layout.focusMode,
    coverage: ({ layout }) => (layout.isPaneShown(pane) ? "all" : "none"),
  };
}

export const FOCUS_MODE: Command = {
  name: "focusMode",
  label: "Focus mode: only the page, over the whole screen",
  keys: ["F11"],
  scope: "window",
  once: true,
  run: ({ layout }) => layout.toggleFocusMode(),
  isAvailable: ({ layout, view }) => layout.focusMode || view !== undefined,
};

/** The buttons for the layout in the window's header. */
export const LAYOUT_COMMANDS: readonly Command[] = [
  paneCommand("explorer", "explorerPane", "Show the Project Explorer", "F8"),
  paneCommand("information", "informationPane", "Show the information pane", "F9"),
  FOCUS_MODE,
];

/** Escape is for the find bar first, which also closes from the page. */
const LEAVE_FOCUS_MODE: Command = {
  name: "leaveFocusMode",
  label: "Leave focus mode",
  keys: ["Escape"],
  scope: "window",
  leavesKeys: true,
  once: true,
  run: ({ layout }) => layout.toggleFocusMode(),
  isAvailable: ({ layout }) => layout.focusMode && !layout.findBarShown,
};

function goToPane(name: string, label: string, key: string, by: 1 | -1): Command {
  return {
    name,
    label,
    keys: [key],
    scope: "window",
    movesFocus: true,
    run: ({ layout }) => layout.goToPane(by),
    isAvailable: ({ layout }) => !layout.focusMode,
  };
}

/** The first part of the right-click menu. */
export const CLIPBOARD_COMMANDS: readonly Command[] = [
  {
    name: "cut",
    label: "Cut",
    keys: ["Ctrl+X"],
    scope: "page",
    webviewKeys: true,
    run: ({ view }) => view?.cut(),
    isAvailable: ({ view }) => view?.canCopy ?? false,
  },
  {
    name: "copy",
    label: "Copy",
    keys: ["Ctrl+C"],
    scope: "page",
    webviewKeys: true,
    run: ({ view }) => view?.copy(),
    isAvailable: ({ view }) => view?.canCopy ?? false,
  },
  {
    name: "paste",
    label: "Paste",
    keys: ["Ctrl+V"],
    scope: "page",
    webviewKeys: true,
    run: (context) => context.paste(false),
    isAvailable: ({ view }) => view !== undefined,
  },
  {
    name: "pastePlain",
    label: "Paste as plain text",
    keys: ["Ctrl+Shift+V"],
    scope: "page",
    run: (context) => context.paste(true),
    isAvailable: ({ view }) => view !== undefined,
  },
];

/** Lexi's own: WebKitGTK selects nothing if the text ends in a block without a caret. */
export const SELECT_ALL: Command = {
  name: "selectAll",
  label: "Select all",
  keys: ["Ctrl+A"],
  scope: "page",
  run: ({ view }) => view?.selectAll(),
  isAvailable: ({ view }) => view !== undefined,
};

export const SETTINGS: Command = {
  name: "settings",
  label: "Settings…",
  keys: ["Ctrl+,"],
  scope: "window",
  movesFocus: true,
  once: true,
  run: (context) => context.showSettings(),
};

export const ABOUT: Command = {
  name: "about",
  label: "About Lexi",
  keys: [],
  scope: "window",
  movesFocus: true,
  run: (context) => context.showAbout(),
};

export const COMMANDS: readonly Command[] = [
  NEW_PROJECT,
  OPEN_PROJECT,
  CLOSE_PROJECT,
  OPEN_ACROSS,
  NEW_FOLDER,
  RENAME,
  MOVE_TO,
  MOVE_UP,
  MOVE_DOWN,
  ARCHIVE,
  RESTORE,
  DELETE,
  SORT,
  SHOW_CARDS,
  EDIT_ABSTRACT,
  UNDO_OPERATION,
  DISMISS_OPERATION,
  UPDATE_LINKS,
  LEAVE_LINKS,
  ABOUT,
  SETTINGS,
  ...FILE_COMMANDS,
  ...TAB_COMMANDS,
  ...HISTORY_COMMANDS,
  ...STYLE_COMMANDS,
  ...MARK_COMMANDS,
  ...ALIGN_COMMANDS,
  ...INSERT_COMMANDS,
  ...LINK_COMMANDS,
  ...CLIPBOARD_COMMANDS,
  SELECT_ALL,
  FIND,
  REPLACE,
  FIND_NEXT,
  FIND_PREVIOUS,
  ZOOM_OUT,
  ZOOM_RESET,
  ZOOM_IN,
  TYPING_AIDS,
  MENTIONS,
  ...LAYOUT_COMMANDS,
  LEAVE_FOCUS_MODE,
  goToPane("nextPane", "Next pane", "F6", 1),
  goToPane("previousPane", "Previous pane", "Shift+F6", -1),
  {
    // Tab does nothing in the page, so the keyboard needs another way to the toolbar.
    name: "toolbar",
    label: "Go to the toolbar",
    keys: ["F10"],
    scope: "window",
    run: (context) => context.focusToolbar(),
    isAvailable: ({ layout }) => !layout.focusMode,
  },
  {
    name: "debugPanel",
    label: "Debug panel",
    keys: ["Ctrl+Shift+D"],
    scope: "window",
    run: (context) => context.toggleDebugPanel(),
  },
];

/** Whether the command can run now. */
export function isAvailable(command: Command, context: CommandContext): boolean {
  return command.isAvailable?.(context) ?? true;
}
