// The change between two versions of a block's text, for ending a composition
// (M1_PLAN section 3.4): the webview edits the block freely while an input method
// composes, and the view applies the difference to the engine as one edit.

export interface TextChange {
  /** UTF-16 offset where the change starts. */
  start: number;
  /** UTF-16 offset in the old text where the replaced part ends. */
  endOld: number;
  /** The text that replaces old[start, endOld). */
  text: string;
}

function isHigh(code: number): boolean {
  return code >= 0xd800 && code <= 0xdbff;
}

function isLow(code: number): boolean {
  return code >= 0xdc00 && code <= 0xdfff;
}

/**
 * The smallest single replacement that turns `before` into `after`, or null if equal.
 *
 * Text inserted next to the same text could have gone in at several places ("aa" to
 * "aaa"). It is placed at `caret`, a UTF-16 offset in `before`, if that is one of them.
 */
export function diffText(before: string, after: string, caret?: number): TextChange | null {
  if (before === after) return null;
  if (caret !== undefined && after.length > before.length) {
    const rest = before.slice(caret);
    if (after.startsWith(before.slice(0, caret)) && after.endsWith(rest)) {
      return { start: caret, endOld: caret, text: after.slice(caret, after.length - rest.length) };
    }
  }
  const max = Math.min(before.length, after.length);
  let start = 0;
  while (start < max && before.charCodeAt(start) === after.charCodeAt(start)) start++;
  // Never split a surrogate pair.
  if (start > 0 && isHigh(before.charCodeAt(start - 1))) start--;

  let tail = 0;
  while (
    tail < before.length - start &&
    tail < after.length - start &&
    before.charCodeAt(before.length - 1 - tail) === after.charCodeAt(after.length - 1 - tail)
  ) {
    tail++;
  }
  if (tail > 0 && isLow(before.charCodeAt(before.length - tail))) tail--;

  return {
    start,
    endOld: before.length - tail,
    text: after.slice(start, after.length - tail),
  };
}
