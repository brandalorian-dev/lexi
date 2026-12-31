// The fields outside the page that change what is in a document, and what they do with the focus.

import { isTaken } from "../details";

/** The find bar and the field for a new name, which keep the focus while the page changes. */
const KEEPS_FOCUS = "[data-keeps-focus]";
/** The parts of the window that change the file: those of the Information pane, and views. */
export const FILE_PANEL = "[data-file-panel]";
/** Fields whose value counts without leaving them, so that the user can go on typing there. */
const TYPES_ON = "[data-types-on]";

export function typesOn(element: Element | null): boolean {
  const isField = element instanceof HTMLInputElement || element instanceof HTMLTextAreaElement;
  return isField && element.closest(TYPES_ON) !== null;
}

export function focusIsKept(): boolean {
  return document.activeElement?.closest(KEEPS_FOCUS) != null;
}

/**
 * Applies a value still being typed in a field outside the page, before the document is saved
 * or replaced. A field gives its value when it loses the focus, which would otherwise be
 * after the next document has opened.
 */
export function commitField(): void {
  const field = document.activeElement;
  const isField = field instanceof HTMLInputElement || field instanceof HTMLTextAreaElement;
  if (!isField || focusIsKept()) return;
  // Text of an input method counts only once the field is left.
  if (typesOn(field) && !field.closest("[data-composing]")) {
    // After Enter it may still be waiting for an answer: twice, it would be asked about twice.
    if (field instanceof HTMLInputElement && isTaken(field)) return;
    field.dispatchEvent(new Event("change", { bubbles: true }));
  } else field.blur();
}
