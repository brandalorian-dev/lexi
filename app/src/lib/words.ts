// The word count as the status bar shows it (M3_PLAN section 3.8). The engine counts.

import type { WordCount } from "./engine";

/** "4,567 words", or "123 of 4,567 words" if something is selected. */
export function wordsText({ total, selected }: WordCount): string {
  const number = (n: number): string => n.toLocaleString("en");
  return `${selected === null ? "" : `${number(selected)} of `}${number(total)} ${total === 1 ? "word" : "words"}`;
}
