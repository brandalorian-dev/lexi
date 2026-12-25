// Matches key presses to the command table, and stops the webview's own keys.

import { isAvailable, type Command, type CommandContext } from "./commands";

/** Where a key was pressed: in the page, in a field being typed in, in the Explorer's tree, or anywhere else. */
export type KeyPlace = "page" | "field" | "explorer" | "elsewhere";

/**
 * A number field counts only between typing and taking the value, which its owner marks
 * with `data-typing`: after that, undo is for the document.
 */
export function placeOf(target: EventTarget | null, page: Element | undefined): KeyPlace {
  if (!(target instanceof Element)) return "elsewhere";
  if (page?.contains(target)) return "page";
  const field = "textarea, input:not([type=checkbox]):not([type=radio]):not([type=number]), [data-typing]";
  if (target.closest(field)) return "field";
  return target.closest("[data-explorer]") ? "explorer" : "elsewhere";
}

function worksIn(command: Command, place: KeyPlace): boolean {
  switch (command.scope) {
    case "window":
      return true;
    case "document":
      return place !== "field";
    case "page":
    case "explorer":
      return place === command.scope;
  }
}

/** The parts of a keydown event the shortcuts read. */
export type KeyPress = Pick<
  KeyboardEvent,
  | "key"
  | "code"
  | "keyCode"
  | "ctrlKey"
  | "metaKey"
  | "shiftKey"
  | "altKey"
  | "repeat"
  | "isComposing"
  | "defaultPrevented"
  | "getModifierState"
>;

/** What the keys named "Plus" and "Minus" send, as the sign may need Shift. */
const SIGN_KEYS: Record<string, readonly string[]> = { Plus: ["+", "="], Minus: ["-", "_"] };

/** What the arrow keys send, by their names in the command table. */
const ARROW_KEYS: Record<string, string> = { Up: "ArrowUp", Down: "ArrowDown" };

/**
 * Whether a key press is `shortcut`, written as in the command table ("Ctrl+Shift+Z").
 * "Plus" and "Minus" are the keys with those signs, with or without Shift.
 * A digit is also found by its place on the keyboard: some layouts (French) type
 * something else there without Shift. So is Tab, as WebKitGTK has no name for Shift+Tab.
 */
export function matchesShortcut(e: KeyPress, shortcut: string): boolean {
  const parts = shortcut.split("+");
  const key = parts.pop() ?? "";
  const sign = SIGN_KEYS[key];
  if (sign) {
    return sign.includes(e.key) && (e.ctrlKey || e.metaKey) === parts.includes("Ctrl") && !e.altKey;
  }
  return (
    (e.key.toLowerCase() === (ARROW_KEYS[key] ?? key).toLowerCase() ||
      (/^\d$/.test(key) && e.code === `Digit${key}`) ||
      (key === "Tab" && e.code === "Tab")) &&
    (e.ctrlKey || e.metaKey) === parts.includes("Ctrl") &&
    e.shiftKey === parts.includes("Shift") &&
    e.altKey === parts.includes("Alt")
  );
}

/** Keys the webview may act on alone or with any modifier: find next, reload, caret browsing. */
const WEBVIEW_KEYS = new Set([
  "F3",
  "F5",
  "F7",
  "BrowserBack",
  "BrowserForward",
  "BrowserRefresh",
  "BrowserSearch",
  "BrowserHome",
]);

/**
 * Keys the webview may act on with Ctrl, with or without Shift: find, print, reload,
 * save, open, zoom, source, new window and the like. Not here: the editing keys
 * (A, C, V, X, Y, Z) and I, which opens the inspector in debug builds.
 */
const WEBVIEW_CTRL_KEYS = new Set([..."defghjklnoprstuw", ..."0+-=_"]);

/** Keys the webview may use with Alt to go back, forward or home. */
const WEBVIEW_ALT_KEYS = new Set(["ArrowLeft", "ArrowRight", "Home"]);

/**
 * Whether the webview itself could act on a key in a way that loses text or makes
 * no sense in Lexi. WebView2 also has these switched off (tauri.conf.json); this
 * covers WebKitGTK, and a browser during development.
 */
export function isWebviewKey(e: KeyPress): boolean {
  if (WEBVIEW_KEYS.has(e.key)) return true;
  const ctrl = e.ctrlKey || e.metaKey;
  if (ctrl && !e.altKey) return WEBVIEW_CTRL_KEYS.has(e.key.toLowerCase());
  return e.altKey && !ctrl && WEBVIEW_ALT_KEYS.has(e.key);
}

/** The keyCode of a key press that an input method has taken. */
const INPUT_METHOD_KEY = 229;

/**
 * Runs the command for a key press, if there is one. Returns true if the webview
 * must not act on the key.
 *
 * AltGr types characters: Windows reports it as Ctrl+Alt on some keyboards, so no
 * shortcut fires while it is held.
 */
export function handleKey(
  e: KeyPress,
  commands: readonly Command[],
  context: CommandContext,
  place: KeyPlace,
): boolean {
  if (e.getModifierState("AltGraph")) return false;
  // A key that an input method has taken is not Lexi's. One of them: Ctrl+Shift+U
  // starts typing a character by its code in Linux input methods.
  if (e.isComposing || e.keyCode === INPUT_METHOD_KEY) return false;
  if (!context.view?.composing) {
    const isFree = (c: Command): boolean => !c.leavesKeys || (!e.defaultPrevented && isAvailable(c, context));
    const command = commands.find((c) => worksIn(c, place) && c.keys.some((key) => matchesShortcut(e, key)) && isFree(c));
    if (command?.webviewKeys) return false;
    if (command) {
      if (!(command.once && e.repeat) && isAvailable(command, context)) command.run(context);
      return true;
    }
  }
  return isWebviewKey(e);
}

/**
 * Whether the webview's right-click menu may open at `target`: only in a field. The page
 * has Lexi's own, and elsewhere the webview's offers Reload, which would lose the document.
 */
export function keepsContextMenu(target: EventTarget | null): boolean {
  return target instanceof Element && target.closest("input, textarea") !== null;
}

/** Whether a middle click at `target` may paste the text selected with the mouse (Linux). */
export function keepsMiddlePaste(target: EventTarget | null, page: Element | undefined): boolean {
  return keepsContextMenu(target) || (target instanceof Node && page?.contains(target) === true);
}
