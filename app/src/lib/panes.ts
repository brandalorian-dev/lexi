// The panes of the window (M3_PLAN section 3.8): going from one to the next with a key.

export interface Pane {
  readonly element: HTMLElement;
  /** Puts the focus in it. False if there is nothing in it for the keyboard. */
  focus(): boolean;
}

/** Whether the element shows, or would if it were scrolled to. */
export function isDisplayed(element: Element): boolean {
  return element.getClientRects().length > 0;
}

/** Puts the focus in the first of the elements in `pane` that match and can take it. */
export function focusFirst(pane: HTMLElement, selector: string): boolean {
  const usable = Array.from(pane.querySelectorAll<HTMLElement>(selector)).find((e) => !e.matches(":disabled") && isDisplayed(e));
  usable?.focus();
  return usable !== undefined;
}

/**
 * Puts the focus in the next pane (1) or the one before (-1). From outside of all of them, such
 * as the toolbar, it goes to `main`.
 */
export function goToPane(panes: readonly Pane[], main: Pane, by: 1 | -1): void {
  const at = panes.findIndex((p) => p.element.contains(document.activeElement));
  if (at < 0 && main.focus()) return;
  const order = by > 0 ? panes : [...panes].reverse();
  const from = order.findIndex((p) => p === panes[at]);
  // All the others, those after it first.
  for (const pane of [...order.slice(from + 1), ...order.slice(0, Math.max(from, 0))]) if (pane.focus()) return;
}
