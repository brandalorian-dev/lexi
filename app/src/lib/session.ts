// How a project was left: its tabs, each with the caret and the place, and the open
// folders. Kept by the backend (memory.rs), so anything read back is checked here.

import { fullPath, placeIn } from "./project";

/** Where the user was in a document. Blocks are counted from the start. */
export interface Spot {
  /** The block with the caret, and the caret's place in its text. */
  readonly caret: { readonly block: number; readonly offset: number };
  /** The block at the top of the window (`Place` in editor/document.ts); null at the start. */
  readonly top: { readonly block: number; readonly part: number; readonly gap: number } | null;
}

/**
 * The same place after the text was changed elsewhere. `before` and `after` are the contents
 * of the blocks: in those that are the same at the start or the end, it stays in its block.
 */
export function followSpot(spot: Spot, before: readonly string[], after: readonly string[]): Spot {
  const most = Math.min(before.length, after.length);
  let start = 0;
  while (start < most && before[start] === after[start]) start++;
  let end = 0;
  while (end < most - start && before[before.length - 1 - end] === after[after.length - 1 - end]) end++;
  const follow = <T extends { readonly block: number }>(at: T): T =>
    at.block >= before.length - end ? { ...at, block: at.block + after.length - before.length } : at;
  return { caret: follow(spot.caret), top: spot.top && follow(spot.top) };
}

/** What a tab can show besides a text: what a file says about itself, or the cards of a folder. */
export type ViewKind = "details" | "cards";

export interface TabRecord {
  /** The file on disk, or the folder whose cards it shows. */
  readonly path: string;
  /** The half of the window it is in. */
  readonly half: 0 | 1;
  readonly temporary: boolean;
  readonly spot: Spot | null;
  /** Left out for the text. */
  readonly view?: ViewKind;
}

export interface TabRecords {
  readonly tabs: readonly TabRecord[];
  /** The tab that was shown in the half that was used, or -1. */
  readonly active: number;
  /** The one in the other half, or -1. */
  readonly beside: number;
}

export interface Session extends TabRecords {
  readonly folders: readonly string[];
  /** Cards show everything below their folder (`Sections` in cards.ts). */
  readonly whole: boolean;
  /** The folders whose sections are closed there. */
  readonly closed: readonly string[];
}

/**
 * A session as the backend keeps it. A file of the project is kept by its place in it, as
 * the project can be opened by another path the next time.
 */
export interface StoredSession extends Omit<Session, "tabs"> {
  readonly tabs: ReadonlyArray<Omit<TabRecord, "path"> & ({ place: string } | { path: string })>;
}

export function storedSession({ tabs, ...rest }: Session, root: string): StoredSession {
  return {
    tabs: tabs.map(({ path, ...tab }) => {
      const place = placeIn(root, path);
      return { ...tab, ...(place === null ? { path } : { place }) };
    }),
    ...rest,
  };
}

type Fields = Record<string, unknown>;

const fieldsOf = (value: unknown): Fields => (typeof value === "object" && value !== null ? (value as Fields) : {});
const count = (value: unknown): number => (typeof value === "number" && value >= 0 ? Math.floor(value) : 0);
const size = (value: unknown): number => (typeof value === "number" && Number.isFinite(value) ? value : 0);
const listOf = (value: unknown): unknown[] => (Array.isArray(value) ? value : []);
const stringsIn = (values: readonly unknown[]): string[] => values.filter((v) => typeof v === "string");

function readSpot(value: unknown): Spot | null {
  const { caret, top } = fieldsOf(value);
  if (typeof caret !== "object" || caret === null) return null;
  const [at, above] = [fieldsOf(caret), fieldsOf(top)];
  return {
    caret: { block: count(at.block), offset: count(at.offset) },
    top: top ? { block: count(above.block), part: size(above.part), gap: size(above.gap) } : null,
  };
}

/** The session of the project in `root` as it was kept, or null if there is none. */
export function readSession(value: unknown, root: string): Session | null {
  const { tabs, active, beside, folders, whole, closed } = fieldsOf(value);
  if (!Array.isArray(folders)) return null;
  const pathOf = ({ place, path }: Fields): unknown => (typeof place === "string" ? fullPath(root, place) : path);
  const read = listOf(tabs).map(fieldsOf).map((t): Fields => ({ ...t, path: pathOf(t) }));
  return {
    tabs: read
      .filter((t): t is Fields & { path: string } => typeof t.path === "string")
      .map((t) => ({
        path: t.path,
        half: t.half === 1 ? 1 : 0,
        temporary: t.temporary === true,
        spot: readSpot(t.spot),
        ...((t.view === "details" || t.view === "cards") && { view: t.view }),
      })),
    active: typeof active === "number" ? active : -1,
    beside: typeof beside === "number" ? beside : -1,
    folders: stringsIn(folders),
    whole: whole === true,
    closed: stringsIn(listOf(closed)),
  };
}
