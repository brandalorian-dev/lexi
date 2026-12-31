// @vitest-environment happy-dom
import { describe, expect, it, vi } from "vitest";
import { NOTHING_POSSIBLE } from "./project";
import { COMMANDS, FOCUS_MODE, isAvailable, type CommandContext, type CommandView } from "./commands";
import type { SelectionState } from "./engine";
import { handleKey, isWebviewKey, keepsContextMenu, keepsMiddlePaste, matchesShortcut, placeOf, type KeyPlace, type KeyPress } from "./shortcuts";

/** A key press written like a shortcut, with "AltGr" as a modifier too. */
function press(keys: string, more: Partial<KeyPress> = {}): KeyPress {
  const parts = keys === "Ctrl++" ? ["Ctrl", "+"] : keys.split("+");
  const key = parts.pop() ?? "";
  return {
    key,
    code: "",
    keyCode: 0,
    ctrlKey: parts.includes("Ctrl"),
    metaKey: false,
    shiftKey: parts.includes("Shift"),
    altKey: parts.includes("Alt"),
    repeat: false,
    isComposing: false,
    defaultPrevented: false,
    getModifierState: (name: string) => name === "AltGraph" && parts.includes("AltGr"),
    ...more,
  };
}

const PLAIN: SelectionState = {
  bold: "none",
  italic: "none",
  underline: "none",
  strikethrough: "none",
  kinds: [{ kind: "paragraph", level: 0 }],
  aligns: ["left"],
  paragraphs: [{ settings: {}, startsFlush: true }],
  canUndo: true,
  canRedo: true,
};

function setup(view: Partial<CommandView> = {}, selection: Partial<SelectionState> = {}) {
  const calls = {
    undo: vi.fn(),
    redo: vi.fn(),
    toggleMark: vi.fn(),
    setBlockKind: vi.fn(),
    setAlign: vi.fn(),
    insertSceneBreak: vi.fn(),
    selectAll: vi.fn(),
    followLink: vi.fn(),
    showLink: vi.fn(),
    removeLinks: vi.fn(),
    copy: vi.fn(),
    cut: vi.fn(),
  };
  const file = {
    newFile: vi.fn(),
    open: vi.fn(),
    save: vi.fn(),
    saveAs: vi.fn(),
    closeTab: vi.fn(),
    nextTab: vi.fn(),
    previousTab: vi.fn(),
    canMoveAcross: true,
    moveAcross: vi.fn(), showDetails: vi.fn(),
  };
  const toggleDebugPanel = vi.fn();
  const focusToolbar = vi.fn();
  const zoom = vi.fn();
  const paste = vi.fn();
  const layout = {
    focusMode: false,
    toggleFocusMode: vi.fn(),
    findBarShown: false,
    isPaneShown: () => false,
    togglePane: vi.fn(),
    goToPane: vi.fn(),
  };
  const context: CommandContext = {
    layout,
    view: { composing: false, finishComposition: vi.fn(), focus: vi.fn(), canCopy: false, isInLink: false, isInMention: false, element: document.createElement("div"), ...calls, ...view },
    file,
    projects: { isOpen: true, create: vi.fn(), pick: vi.fn(), close: vi.fn() },
    explorer: undefined,
    selection: { ...PLAIN, ...selection },
    focusToolbar,
    paste,
    zoom,
    linkTo: vi.fn(),
    find: vi.fn(),
    findNext: vi.fn(),
    typingAids: false,
    toggleTypingAids: vi.fn(),
    mentionsShown: false,
    toggleMentions: vi.fn(),
    toggleDebugPanel,
    showAbout: vi.fn(),
    showSettings: vi.fn(),
  };
  const send = (e: KeyPress, place: KeyPlace | boolean = "page"): boolean =>
    handleKey(e, COMMANDS, context, place === true ? "page" : place === false ? "elsewhere" : place);
  return { ...calls, layout, file, toggleDebugPanel, focusToolbar, zoom, paste, context, send };
}

describe("the keys for tabs", () => {
  it("close one tab and open one text, however long they are held", () => {
    const { file, send, context } = setup();
    for (const keys of ["Ctrl+w", "Ctrl+n"]) {
      send(press(keys));
      // Still not for the webview, which would close its window.
      expect(send(press(keys, { repeat: true }))).toBe(true);
    }
    expect(file.closeTab).toHaveBeenCalledTimes(1);
    expect(file.newFile).toHaveBeenCalledTimes(1);
    send(press("Ctrl+Tab"));
    send(press("Ctrl+Tab", { repeat: true }));
    expect(file.nextTab).toHaveBeenCalledTimes(2);
    // Also when no tab shows, as after a file that could not be read.
    handleKey(press("Ctrl+Tab"), COMMANDS, { ...context, view: undefined }, "elsewhere");
    expect(file.nextTab).toHaveBeenCalledTimes(3);
  });

  it("move a tab to the other half, if that is possible", () => {
    const { file, send, layout } = setup();
    send(press("F4"));
    file.canMoveAcross = false;
    expect(send(press("F4"))).toBe(true);
    file.canMoveAcross = true;
    layout.focusMode = true;
    send(press("F4"));
    expect(file.moveAcross).toHaveBeenCalledOnce();
  });

  it("work as WebKitGTK sends them", () => {
    const t = setup();
    expect(t.send(press("Ctrl+Shift+Unidentified", { code: "Tab" }))).toBe(true);
    expect(t.file.previousTab).toHaveBeenCalledOnce();
    expect(t.send(press("Ctrl+Tab", { code: "Tab" }), "field")).toBe(true);
    expect(t.file.nextTab).toHaveBeenCalledOnce();
    expect(t.send(press("Tab", { code: "Tab" }))).toBe(false);
  });

  it("leave New, Open and the way to other tabs when none shows", () => {
    const t = setup();
    const context = { ...t.context, view: undefined };
    const usable = COMMANDS.filter((c) => c.scope === "window" && isAvailable(c, context)).map((c) => c.name);
    expect(usable).toEqual(expect.arrayContaining(["newFile", "open", "nextTab"]));
    for (const name of ["save", "saveAs", "closeTab", "find"]) expect(usable).not.toContain(name);
  });
});

describe("the keys for the layout", () => {
  it("show and hide the panes and go between them", () => {
    const t = setup();
    for (const keys of ["F8", "F9", "F6", "Shift+F6"]) expect(t.send(press(keys), false)).toBe(true);
    expect(t.layout.togglePane.mock.calls).toEqual([["explorer"], ["information"]]);
    expect(t.layout.goToPane.mock.calls).toEqual([[1], [-1]]);
  });

  it("start focus mode, which needs a text and has neither panes nor a toolbar", () => {
    const t = setup();
    expect(isAvailable(FOCUS_MODE, { ...t.context, view: undefined })).toBe(false);
    t.send(press("F11"));
    expect(t.layout.toggleFocusMode).toHaveBeenCalledOnce();
    t.layout.focusMode = true;
    for (const keys of ["F8", "F9", "F6", "F10"]) expect(t.send(press(keys))).toBe(true);
    expect(t.layout.togglePane).not.toHaveBeenCalled();
    expect(t.layout.goToPane).not.toHaveBeenCalled();
    expect(t.focusToolbar).not.toHaveBeenCalled();
    t.send(press("Ctrl+b"));
    expect(t.toggleMark).toHaveBeenCalledOnce();
    // It can end even if no text shows any more.
    expect(isAvailable(FOCUS_MODE, { ...t.context, view: undefined })).toBe(true);
  });

  it("leave focus mode with Escape, once nothing else wants that", () => {
    const t = setup();
    expect(t.send(press("Escape"))).toBe(false);
    t.layout.focusMode = true;
    t.layout.findBarShown = true;
    expect(t.send(press("Escape"))).toBe(false);
    t.layout.findBarShown = false;
    expect(t.send(press("Escape", { defaultPrevented: true }))).toBe(false);
    expect(t.send(press("Escape", { isComposing: true }))).toBe(false);
    // Still held down from closing the find bar.
    t.send(press("Escape", { repeat: true }));
    expect(t.layout.toggleFocusMode).not.toHaveBeenCalled();
    expect(t.send(press("Escape"))).toBe(true);
    expect(t.layout.toggleFocusMode).toHaveBeenCalledOnce();
  });
});

describe("the keys of the Explorer", () => {
  it("work only in its tree, and only if they can do something", () => {
    const t = setup();
    const explorer = {
      possible: { ...NOTHING_POSSIBLE, rename: true, moveUp: true, archive: true, remove: true },
      openAcross: vi.fn(),
      newFolder: vi.fn(),
      rename: vi.fn(),
      archive: vi.fn(),
      restore: vi.fn(),
      remove: vi.fn(),
      moveTo: vi.fn(),
      moveUp: vi.fn(),
      moveDown: vi.fn(),
      sort: vi.fn(),
      canShowCards: true,
      showCards: vi.fn(),
      canEditAbstract: false,
      editAbstract: vi.fn(),
      canUndo: false,
      undo: vi.fn(),
      dismiss: vi.fn(),
      hasLinksLeft: false,
      updateLinks: vi.fn(),
      leaveLinks: vi.fn(),
    };
    const send = (keys: string, place: KeyPlace, context = { ...t.context, explorer }): boolean =>
      handleKey(press(keys), COMMANDS, context, place);
    for (const place of ["page", "field", "elsewhere"] as const) {
      expect(send("Delete", place)).toBe(false);
      expect(send("F2", place)).toBe(false);
    }
    expect(send("Delete", "explorer")).toBe(true);
    expect(send("F2", "explorer")).toBe(true);
    expect(explorer.remove).toHaveBeenCalledOnce();
    expect(explorer.rename).toHaveBeenCalledOnce();
    const possible = { ...explorer.possible, remove: false };
    send("Delete", "explorer", { ...t.context, explorer: { ...explorer, possible } });
    expect(explorer.remove).toHaveBeenCalledOnce();
    expect(send("Alt+ArrowUp", "page")).toBe(false);
    expect(send("Alt+ArrowUp", "explorer")).toBe(true);
    // At the end of the folder the keys still do nothing else.
    expect(send("Alt+ArrowDown", "explorer")).toBe(true);
    expect(explorer.moveUp).toHaveBeenCalledOnce();
    expect(explorer.moveDown).not.toHaveBeenCalled();
    // The keys for the page do nothing there.
    send("Ctrl+b", "explorer");
    expect(t.toggleMark).not.toHaveBeenCalled();
  });

  it("are not for the field with a name in it", () => {
    document.body.innerHTML = `<div data-explorer><p id="row"></p><input id="name" /></div><p id="other"></p>`;
    const at = (id: string) => placeOf(document.getElementById(id), undefined);
    expect([at("row"), at("name"), at("other")]).toEqual(["explorer", "field", "elsewhere"]);
  });
});

describe("the command table", () => {
  it("gives every command its own name and keys", () => {
    const names = COMMANDS.map((c) => c.name);
    const keys = COMMANDS.flatMap((c) => c.keys);
    expect(new Set(names).size).toBe(names.length);
    expect(new Set(keys).size).toBe(keys.length);
  });

  /** The commands that are on, and those on in part of the selection. */
  function on(selection: Partial<SelectionState>) {
    const { context } = setup({}, selection);
    const names = (wanted: string): string[] =>
      COMMANDS.filter((c) => c.coverage?.(context) === wanted).map((c) => c.name);
    return { all: names("all"), some: names("some") };
  }

  it("tells what is on at the selection", () => {
    expect(on({})).toEqual({ all: ["paragraph", "alignLeft"], some: [] });
    expect(on({ bold: "all", italic: "some", kinds: [{ kind: "heading", level: 2 }], aligns: ["center"] })).toEqual({
      all: ["heading2", "bold", "alignCenter"],
      some: ["italic"],
    });
    const several: Partial<SelectionState> = {
      kinds: [
        { kind: "paragraph", level: 0 },
        { kind: "quote", level: 0 },
      ],
      aligns: ["left", "justify"],
    };
    expect(on(several)).toEqual({ all: [], some: ["paragraph", "quote", "alignLeft", "justify"] });
  });

  it("has no style or alignment to set on a scene break", () => {
    const { context } = setup({}, { kinds: [], aligns: [], canUndo: false, canRedo: false });
    const off = COMMANDS.filter((c) => !["window", "explorer"].includes(c.scope) && !isAvailable(c, context)).map((c) => c.name);
    const headings = [1, 2, 3, 4, 5, 6].map((n) => `heading${n}`);
    const aligns = ["alignLeft", "alignCenter", "alignRight", "justify"];
    const links = ["linkTo", "followLink", "showLink", "removeLinks"];
    expect(off).toEqual(["undo", "redo", "paragraph", ...headings, "quote", ...aligns, ...links, "cut", "copy"]);
  });

  it("is about a link only in one", () => {
    const outside = setup();
    expect(outside.send(press("Alt+Enter"))).toBe(true);
    expect(outside.followLink).not.toHaveBeenCalled();
    const { send, followLink, showLink, context } = setup({ isInLink: true });
    send(press("Alt+Enter"));
    send(press("Ctrl+Shift+K"));
    expect([followLink, showLink].map((f) => f.mock.calls.length)).toEqual([1, 1]);
    send(press("Ctrl+k"));
    expect(context.linkTo).toHaveBeenCalledOnce();
    // An underlined word leads somewhere too.
    const word = setup({ isInMention: true });
    word.send(press("Alt+Enter"));
    expect(word.followLink).toHaveBeenCalledOnce();
  });
});

describe("shortcuts", () => {
  it("need exactly their modifiers, in either letter case", () => {
    expect(matchesShortcut(press("Ctrl+z"), "Ctrl+Z")).toBe(true);
    // Caps Lock
    expect(matchesShortcut(press("Ctrl+Z"), "Ctrl+Z")).toBe(true);
    expect(matchesShortcut(press("Ctrl+Shift+Z"), "Ctrl+Z")).toBe(false);
    expect(matchesShortcut(press("Ctrl+Alt+z"), "Ctrl+Z")).toBe(false);
    expect(matchesShortcut(press("z"), "Ctrl+Z")).toBe(false);
  });

  it("run their command and keep the key from the webview", () => {
    const t = setup();
    expect(t.send(press("Ctrl+z"))).toBe(true);
    expect(t.undo).toHaveBeenCalledOnce();
    expect(t.send(press("Ctrl+y"))).toBe(true);
    expect(t.send(press("Ctrl+Shift+Z"))).toBe(true);
    expect(t.redo).toHaveBeenCalledTimes(2);
    expect(t.send(press("Ctrl+b"))).toBe(true);
    expect(t.toggleMark).toHaveBeenCalledWith("bold");
  });

  it("set styles and alignment, and insert a scene break", () => {
    const t = setup();
    t.send(press("Ctrl+Alt+0"));
    t.send(press("Ctrl+Alt+6"));
    t.send(press("Ctrl+Shift+Q"));
    expect(t.setBlockKind.mock.calls).toEqual([
      ["paragraph", 0],
      ["heading", 6],
      ["quote", 0],
    ]);
    for (const key of ["l", "e", "r", "j"]) t.send(press(`Ctrl+${key}`));
    expect(t.setAlign.mock.calls.flat()).toEqual(["left", "center", "right", "justify"]);
    t.send(press("Ctrl+Shift+X"));
    expect(t.toggleMark).toHaveBeenCalledWith("strikethrough");
    t.send(press("Enter"));
    expect(t.insertSceneBreak).not.toHaveBeenCalled();
    t.send(press("Ctrl+Enter"));
    expect(t.insertSceneBreak).toHaveBeenCalledOnce();
  });

  it("undo from everywhere but a field being typed in", () => {
    const t = setup();
    expect(t.send(press("Ctrl+Z"), "elsewhere")).toBe(true);
    expect(t.undo).toHaveBeenCalledTimes(1);
    expect(t.send(press("Ctrl+Z"), "field")).toBe(false);
    expect(t.undo).toHaveBeenCalledTimes(1);
  });

  it("tell a field being typed in from the rest", () => {
    document.body.innerHTML =
      '<div id="page"><p></p></div><input id="text"><input id="done" type="number"><input id="typing" type="number" data-typing><select></select>';
    const at = (selector: string): KeyPlace =>
      placeOf(document.querySelector(selector), document.querySelector("#page") ?? undefined);
    expect(["p", "#text", "#done", "#typing", "select"].map(at)).toEqual([
      "page",
      "field",
      "elsewhere",
      "field",
      "elsewhere",
    ]);
  });

  it("zoom with the plus and minus keys, with or without Shift", () => {
    const t = setup();
    for (const key of ["Ctrl++", "Ctrl+=", "Ctrl+-", "Ctrl+0"]) expect(t.send(press(key), false)).toBe(true);
    t.send(press("Ctrl++", { shiftKey: true }));
    expect(t.zoom.mock.calls.flat()).toEqual(["in", "in", "out", "reset", "in"]);
    expect(t.send(press("="))).toBe(false);
  });

  it("find digits by their place too, for layouts that need Shift for them", () => {
    const t = setup();
    // The 1 key of a French keyboard.
    expect(t.send(press("Ctrl+Alt+&", { code: "Digit1" }))).toBe(true);
    expect(t.setBlockKind).toHaveBeenCalledWith("heading", 1);
    expect(t.send(press("&", { code: "Digit1" }))).toBe(false);
  });

  it("do nothing when the command is not available", () => {
    const t = setup({}, { canUndo: false });
    expect(t.send(press("Ctrl+z"))).toBe(true);
    expect(t.undo).not.toHaveBeenCalled();
  });

  it("for the page work only with the focus in it", () => {
    const t = setup();
    expect(t.send(press("Ctrl+b"), false)).toBe(false);
    expect(t.toggleMark).not.toHaveBeenCalled();
    expect(t.send(press("Ctrl+Shift+D"), false)).toBe(true);
    expect(t.toggleDebugPanel).toHaveBeenCalledOnce();
    expect(t.send(press("F10"), false)).toBe(true);
    expect(t.focusToolbar).toHaveBeenCalledOnce();
  });

  it("for files work from anywhere in the window", () => {
    const t = setup();
    expect(t.send(press("Ctrl+s"), false)).toBe(true);
    expect(t.file.save).toHaveBeenCalledOnce();
    expect(t.send(press("Ctrl+Shift+S"))).toBe(true);
    expect(t.file.saveAs).toHaveBeenCalledOnce();
    expect(t.file.save).toHaveBeenCalledOnce();
  });

  it("never fire with AltGr, even when it arrives as Ctrl+Alt", () => {
    const t = setup();
    for (const keys of ["AltGr+b", "Ctrl+Alt+AltGr+b", "Ctrl+AltGr+z", "Ctrl+Alt+AltGr+¡"]) {
      expect(t.send(press(keys))).toBe(false);
    }
    expect(t.toggleMark).not.toHaveBeenCalled();
    expect(t.undo).not.toHaveBeenCalled();
  });

  it("wait while an input method is writing", () => {
    const view = setup({ composing: true });
    view.send(press("Ctrl+z"));
    expect(view.undo).not.toHaveBeenCalled();
    const event = setup();
    event.send(press("Ctrl+z", { isComposing: true }));
    expect(event.undo).not.toHaveBeenCalled();
    // Some setups only mark the key as taken.
    expect(event.send(press("Ctrl+Enter", { keyCode: 229 }))).toBe(false);
    expect(event.insertSceneBreak).not.toHaveBeenCalled();
  });
});

describe("the webview's own keys", () => {
  it("are stopped", () => {
    const keys = ["F3", "Shift+F3", "F5", "Ctrl+F5", "F7", "Ctrl+r", "Ctrl+Shift+R", "Ctrl+f", "Ctrl+g", "Ctrl+p"];
    keys.push("Ctrl+j", "Ctrl+Shift+O", "Ctrl++", "Ctrl+-", "Ctrl+=", "Ctrl+0", "Alt+ArrowLeft", "Alt+ArrowRight");
    for (const key of keys) expect(setup().send(press(key)), key).toBe(true);
  });

  it("do not include typing, editing and caret keys", () => {
    const keys = ["a", "F", "Enter", "Tab", "ArrowLeft", "Ctrl+a", "Ctrl+c", "Ctrl+v", "Ctrl+x", "Ctrl+Shift+V"];
    keys.push("Ctrl+ArrowLeft", "Ctrl+Backspace", "Ctrl+Home", "Shift+Home");
    for (const key of keys) expect(isWebviewKey(press(key)), key).toBe(false);
  });

  it("are left to the webview for copy, cut and paste, which it sends events for", () => {
    const { send, copy, cut, paste } = setup({ canCopy: true });
    for (const keys of ["Ctrl+c", "Ctrl+x", "Ctrl+v"]) expect(send(press(keys)), keys).toBe(false);
    expect(copy).not.toHaveBeenCalled();
    expect(cut).not.toHaveBeenCalled();
    expect(paste).not.toHaveBeenCalled();
    expect(send(press("Ctrl+Shift+V"))).toBe(true);
    expect(paste).toHaveBeenCalledWith(true);
  });

  it("are left alone when an input method has taken them", () => {
    expect(setup().send(press("Ctrl+Shift+U", { keyCode: 229 }))).toBe(false);
  });
});

describe("the webview's right-click menu", () => {
  it("opens only in a field", () => {
    document.body.innerHTML = `
      <p id="outside">x</p><input id="field" />
      <div contenteditable="true"><p id="text"><span id="run">x</span></p>
      <div id="break" contenteditable="false"></div></div>`;
    const at = (id: string): boolean => keepsContextMenu(document.getElementById(id));
    expect(at("outside")).toBe(false);
    expect(at("field")).toBe(true);
    // The page has Lexi's own menu.
    expect(at("run")).toBe(false);
    expect(at("break")).toBe(false);
    expect(keepsContextMenu(null)).toBe(false);
    // A middle click pastes in the page too, but not elsewhere.
    const page = document.querySelector("[contenteditable]") ?? undefined;
    const pastes = (id: string): boolean => keepsMiddlePaste(document.getElementById(id), page);
    expect(["outside", "field", "run", "break"].map(pastes)).toEqual([false, true, true, true]);
  });
});
