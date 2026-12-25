// Dragging with the mouse, made of pointer events: the webview's own drag and drop
// collides with Tauri's on Windows and is different in each webview (M3_PLAN section 3.5).
// What is dragged and where it can go is up to the caller.

/** The mouse must move this far before a press becomes a drag, in pixels. */
export const DRAG_AFTER = 5;
/** So near the edge of what scrolls it scrolls, in pixels. */
const SCROLL_NEAR = 24;
const SCROLL_STEP = 8;
/** How often it scrolls, and looks again at what is under a mouse that rests. */
const TICK_MS = 30;

export interface Dragging {
  /** The press has become a drag. False if there is nothing to drag. */
  start(): boolean;
  /** The mouse is at this point of the window. Called again and again, also while it rests. */
  over(x: number, y: number): void;
  drop(): void;
  /** The drag is over, dropped or not. Not called if it never started. */
  end(): void;
  /** What scrolls when the mouse is near its upper or lower edge. */
  readonly scroller?: Element | null | undefined;
  /** A finger drags too. Where it does not, it scrolls. */
  readonly touch?: boolean;
}

/**
 * Watches a press of the mouse until the button is let go. Escape cancels the drag, and so
 * does another window that takes the focus. Returns what cancels it.
 */
export function watchDrag(press: PointerEvent, dragging: Dragging): () => void {
  const isTouch = press.pointerType === "touch";
  if (press.button !== 0 || (isTouch && !dragging.touch)) return () => {};
  let moving = false;
  let [x, y] = [press.clientX, press.clientY];
  let timer: ReturnType<typeof setInterval> | undefined;
  const listeners = new AbortController();
  const options = { capture: true, signal: listeners.signal };

  function finish(dropped: boolean): void {
    // Cancelled after it was over, when what was dragged goes away.
    if (listeners.signal.aborted) return;
    listeners.abort();
    clearInterval(timer);
    if (!moving) return;
    document.documentElement.classList.remove("dragging");
    ignoreClick();
    if (dropped) dragging.drop();
    dragging.end();
  }
  const cancel = (): void => finish(false);

  function tick(): void {
    const box = dragging.scroller?.getBoundingClientRect();
    if (box && y < box.top + SCROLL_NEAR) dragging.scroller?.scrollBy(0, -SCROLL_STEP);
    else if (box && y > box.bottom - SCROLL_NEAR) dragging.scroller?.scrollBy(0, SCROLL_STEP);
    dragging.over(x, y);
  }

  window.addEventListener(
    "pointermove",
    (e) => {
      // The button was let go outside the window.
      if (!(e.buttons & 1)) return cancel();
      [x, y] = [e.clientX, e.clientY];
      if (!moving) {
        if (Math.hypot(x - press.clientX, y - press.clientY) < DRAG_AFTER) return;
        if (!dragging.start()) return cancel();
        moving = true;
        document.documentElement.classList.add("dragging");
        timer = setInterval(tick, TICK_MS);
      }
      dragging.over(x, y);
    },
    options,
  );
  window.addEventListener("pointerup", (e) => e.button === 0 && finish(true), options);
  window.addEventListener("pointercancel", cancel, options);
  // Not that of an element, which the press itself can take the focus from.
  window.addEventListener("blur", (e) => e.target === window && cancel(), options);
  window.addEventListener("selectstart", (e) => moving && e.preventDefault(), options);
  window.addEventListener(
    "contextmenu",
    (e) => {
      if (!moving) {
        // A finger that rests opens the menu, and drags nothing after that.
        if (isTouch) cancel();
        return;
      }
      e.preventDefault();
      e.stopPropagation();
      cancel();
    },
    options,
  );
  window.addEventListener(
    "keydown",
    (e) => {
      if (!moving) return;
      // Commands wait until the drag is over.
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Escape") cancel();
    },
    options,
  );
  return cancel;
}

/** The button is let go after a drag: that is no click on what is there. */
function ignoreClick(): void {
  const listeners = new AbortController();
  const options = { capture: true, signal: listeners.signal };
  window.addEventListener(
    "click",
    (e) => {
      // Not with the mouse: by a screen reader or a key.
      if (e.detail === 0) return;
      e.preventDefault();
      e.stopPropagation();
      listeners.abort();
    },
    options,
  );
  window.addEventListener("pointerdown", () => listeners.abort(), options);
}
