// The input event log of the debug panel (M1 gate, M1_GATE.md): what the webview
// and the input method send, and the engine's selection after each event. Used
// to diagnose input method and dead key problems the automated tests cannot reach.

import { BLOCK_ATTR } from "./render";

/** What the log needs from the editor view. */
export interface LogTarget {
  readonly element: HTMLElement;
  debugState(): string;
}

/** A short description of a DOM position: the node and the offset. */
export function describePoint(node: Node | null, offset: number): string {
  if (!node) return "none";
  if (node.nodeType === Node.TEXT_NODE) return `text ${JSON.stringify((node.textContent ?? "").slice(0, 16))}:${offset}`;
  const el = node as Element;
  const block = el.getAttribute?.(BLOCK_ATTR);
  return `${el.nodeName.toLowerCase()}${block ? `#${block}` : ""}:${offset}`;
}

/**
 * Starts logging events on the editor. Each event gives one line, followed one
 * task later by the engine's state once the view has handled it. Returns a
 * function that stops logging.
 */
export function startEventLog(target: LogTarget, add: (line: string) => void): () => void {
  const host = target.element;
  const t0 = performance.now();
  const time = (): string => `${(performance.now() - t0).toFixed(0).padStart(6)} ms`;
  const log = (line: string): void => {
    add(`${time()}  ${line}`);
    setTimeout(() => add(`${time()}    → ${target.debugState()}`), 0);
  };

  const handlers: Array<[EventTarget, string, (e: Event) => void]> = [
    [host, "keydown", (e) => {
      const k = e as KeyboardEvent;
      log(`keydown ${k.key} code=${k.code} keyCode=${k.keyCode}${k.isComposing ? " composing" : ""}`);
    }],
    [host, "keyup", (e) => {
      const k = e as KeyboardEvent;
      add(`${time()}  keyup ${k.key}${k.isComposing ? " composing" : ""}`);
    }],
    [host, "beforeinput", (e) => {
      const i = e as InputEvent;
      log(`beforeinput ${i.inputType} ${JSON.stringify(i.data)}${i.isComposing ? " composing" : ""}`);
    }],
    [host, "input", (e) => {
      const i = e as InputEvent;
      log(`input ${i.inputType} ${JSON.stringify(i.data)}`);
    }],
    [host, "compositionstart", (e) => log(`compositionstart ${JSON.stringify((e as CompositionEvent).data)}`)],
    [host, "compositionupdate", (e) => log(`compositionupdate ${JSON.stringify((e as CompositionEvent).data)}`)],
    [host, "compositionend", (e) => log(`compositionend ${JSON.stringify((e as CompositionEvent).data)}`)],
    [document, "selectionchange", () => {
      const sel = document.getSelection();
      if (!sel || !host.contains(sel.focusNode)) return;
      const focus = describePoint(sel.focusNode, sel.focusOffset);
      const anchor = describePoint(sel.anchorNode, sel.anchorOffset);
      log(`selection ${anchor === focus ? focus : `${anchor} – ${focus}`}`);
    }],
  ];
  for (const [t, type, handler] of handlers) t.addEventListener(type, handler, true);
  add(`${time()}  log started; ${target.debugState()}`);
  return () => {
    for (const [t, type, handler] of handlers) t.removeEventListener(type, handler, true);
  };
}
