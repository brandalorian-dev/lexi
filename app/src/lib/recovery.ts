// Text that survives a crash (M3_PLAN section 3.7). While a document has text that is not on
// disk, its file (files.ts) keeps a copy of it here. What a crashed Lexi has left is offered
// at the next start (RecoveryDialog.svelte).

import { call } from "./backend";
import type { Version } from "./files";

/** The unsaved text of a document. */
export interface Copy {
  /** Its file, or null if it has none. */
  readonly path: string | null;
  readonly name: string;
  /** What was on disk when the text was opened or saved last. */
  readonly version: Version | null;
  readonly text: string;
}

export interface FoundCopy extends Copy {
  readonly key: string;
  /** When it was made, in milliseconds since 1970. */
  readonly at: number;
  /** The project that was open and that it belongs to. */
  readonly root: string | null;
}

/** Where the copies of the open documents go. A document has at most one. */
export interface CopyStore {
  keep(id: number, copy: Copy): Promise<void>;
  drop(id: number): Promise<void>;
}

export const NO_COPIES: CopyStore = { keep: async () => {}, drop: async () => {} };

/** `rootFor` gives the open project that a file is in, or that a text without a file is written in. */
export function tauriCopies(rootFor: (path: string | null) => string | null): CopyStore {
  return {
    keep: (id, copy) => call("keep_copy", { id, copy: { ...copy, root: rootFor(copy.path) } }),
    drop: (id) => call("drop_copy", { id }),
  };
}

export const foundCopies = (): Promise<FoundCopy[]> => call("found_copies");
export const forgetCopy = (key: string): Promise<void> => call("forget_copy", { key });

/** The start of a text, to recognise it by: without the file's header and Markdown's signs for headings. */
export function startOf(text: string, length = 160): string {
  const body = text.replace(/^\ufeff?---\r?\n[^]*?\n---(\r?\n|$)/, "");
  const start = body.slice(0, length * 4).replace(/^#+ /gm, "").replace(/\s+/g, " ").trim();
  return start.length > length ? `${start.slice(0, length).trimEnd()}…` : start;
}
