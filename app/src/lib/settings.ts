// The app's own settings, kept on this computer and never in a file: the zoom, the unit
// lengths are shown in, the typing aids and the panes beside the page. The theme has its own module (theme.ts).

/** The zoom steps, in percent. */
export const ZOOM_STEPS: readonly number[] = [50, 67, 75, 90, 100, 110, 125, 150, 175, 200];

export type LengthUnit = "in" | "cm";

const ZOOM_KEY = "lexi.zoom";
const UNIT_KEY = "lexi.unit";
const TYPING_AIDS_KEY = "lexi.typingAids";
const POINTS = { in: 72, cm: 72 / 2.54, mm: 72 / 25.4, pt: 1 };

/** The regions that measure in inches. */
const INCH_REGIONS = new Set(["US", "LR", "MM"]);

export type ZoomChange = "in" | "out" | "reset";

export function nextZoom(zoom: number, change: ZoomChange): number {
  if (change === "reset") return 100;
  if (change === "in") return ZOOM_STEPS.find((z) => z > zoom) ?? zoom;
  return ZOOM_STEPS.filter((z) => z < zoom).at(-1) ?? zoom;
}

/** The unit to start with, from the system's language, such as "en-GB". */
export function unitForLanguage(language: string): LengthUnit {
  try {
    return INCH_REGIONS.has(new Intl.Locale(language).maximize().region ?? "") ? "in" : "cm";
  } catch {
    return "cm";
  }
}

export function loadZoom(storage: Pick<Storage, "getItem"> = localStorage): number {
  const zoom = Number(storage.getItem(ZOOM_KEY));
  return ZOOM_STEPS.includes(zoom) ? zoom : 100;
}

export function saveZoom(zoom: number, storage: Pick<Storage, "setItem"> = localStorage): void {
  storage.setItem(ZOOM_KEY, String(zoom));
}

export function loadUnit(
  storage: Pick<Storage, "getItem"> = localStorage,
  language: string = navigator.language,
): LengthUnit {
  const unit = storage.getItem(UNIT_KEY);
  return unit === "in" || unit === "cm" ? unit : unitForLanguage(language);
}

export function saveUnit(unit: LengthUnit, storage: Pick<Storage, "setItem"> = localStorage): void {
  storage.setItem(UNIT_KEY, unit);
}

/** Curly quotes, dashes and ellipses as you type: on unless switched off. */
export function loadTypingAids(storage: Pick<Storage, "getItem"> = localStorage): boolean {
  return storage.getItem(TYPING_AIDS_KEY) !== "off";
}

export function saveTypingAids(on: boolean, storage: Pick<Storage, "setItem"> = localStorage): void {
  storage.setItem(TYPING_AIDS_KEY, on ? "on" : "off");
}

const PROMPTS_KEY = "lexi.prompts";

/** The examples in the empty fields of Details: there unless switched off. */
export function loadPrompts(storage: Pick<Storage, "getItem"> = localStorage): boolean {
  return storage.getItem(PROMPTS_KEY) !== "hidden";
}

export function savePrompts(shown: boolean, storage: Pick<Storage, "setItem"> = localStorage): void {
  storage.setItem(PROMPTS_KEY, shown ? "shown" : "hidden");
}

/** Which mentions of an entry are underlined in a text: every one, or its first in each paragraph or file. */
export const MENTION_CHOICES = ["all", "paragraph", "file"] as const;
export type MentionChoice = (typeof MENTION_CHOICES)[number];

export interface MentionSetting {
  readonly choice: MentionChoice;
  readonly shown: boolean;
}

const MENTIONS_KEY = "lexi.mentions";

/** Kept as "paragraph", or "paragraph hidden". */
export function loadMentions(storage: Pick<Storage, "getItem"> = localStorage): MentionSetting {
  const [choice, hidden] = (storage.getItem(MENTIONS_KEY) ?? "").split(" ");
  return { choice: MENTION_CHOICES.find((c) => c === choice) ?? "all", shown: hidden !== "hidden" };
}

export function saveMentions({ choice, shown }: MentionSetting, storage: Pick<Storage, "setItem"> = localStorage): void {
  storage.setItem(MENTIONS_KEY, `${choice}${shown ? "" : " hidden"}`);
}

/** The panes beside the page. */
export type PaneName = "explorer" | "information";

export interface PaneLayout {
  /** In pixels, as the user chose it. A small window shows less (`paneWidth`). */
  readonly width: number;
  readonly shown: boolean;
}

export const PANE_MIN = 160;
const PANE_MAX = 600;
/** So much of the window at most, so that the page keeps the larger part. */
const PANE_SHARE = 0.35;
const PANE_WIDTHS: Record<PaneName, number> = { explorer: 240, information: 280 };
const paneKey = (name: PaneName): string => `lexi.pane.${name}`;

/** The most a pane can have in a window of this width. */
export function widestPane(windowWidth: number): number {
  return Math.max(PANE_MIN, Math.min(PANE_MAX, Math.floor(windowWidth * PANE_SHARE)));
}

export function paneWidth(wanted: number, windowWidth: number): number {
  return Math.round(Math.max(PANE_MIN, Math.min(widestPane(windowWidth), wanted)));
}

/** Kept as "300", or "300 hidden". */
export function loadPane(name: PaneName, storage: Pick<Storage, "getItem"> = localStorage): PaneLayout {
  const [, width, hidden] = /^(\d+)( hidden)?$/.exec(storage.getItem(paneKey(name)) ?? "") ?? [];
  const wanted = Number(width);
  return { width: wanted >= PANE_MIN && wanted <= PANE_MAX ? wanted : PANE_WIDTHS[name], shown: hidden === undefined };
}

export function savePane(name: PaneName, pane: PaneLayout, storage: Pick<Storage, "setItem"> = localStorage): void {
  storage.setItem(paneKey(name), `${pane.width}${pane.shown ? "" : " hidden"}`);
}

/** The parts of the Information pane: what the file says about itself, its style, and the moments of the project. */
export type InformationPart = "details" | "style" | "moments";

const INFORMATION_KEY = "lexi.information";

export function loadInformation(storage: Pick<Storage, "getItem"> = localStorage): InformationPart {
  const part = storage.getItem(INFORMATION_KEY);
  return part === "style" || part === "moments" ? part : "details";
}

export function saveInformation(part: InformationPart, storage: Pick<Storage, "setItem"> = localStorage): void {
  storage.setItem(INFORMATION_KEY, part);
}

/** The sections of a form that are not as they are at first: open, or folded. */
export type Folds = Record<string, boolean>;

const foldsKey = (form: string): string => `lexi.folds.${form}`;

export function loadFolded(form: string, storage: Pick<Storage, "getItem"> = localStorage): Folds {
  try {
    const kept: unknown = JSON.parse(storage.getItem(foldsKey(form)) ?? "{}");
    const all = Object.entries(kept ?? {}).filter(([, open]) => typeof open === "boolean");
    return Object.fromEntries(all) as Folds;
  } catch {
    return {};
  }
}

export function saveFolded(form: string, folds: Folds, storage: Pick<Storage, "setItem"> = localStorage): void {
  storage.setItem(foldsKey(form), JSON.stringify(folds));
}

const SPLIT_KEY = "lexi.split";
/** The least and the most that the left half can have of the room for both, in percent. */
export const SPLIT_LIMITS = { min: 20, max: 80 } as const;

export function splitWithin(percent: number): number {
  return Math.max(SPLIT_LIMITS.min, Math.min(SPLIT_LIMITS.max, percent));
}

export function loadSplit(storage: Pick<Storage, "getItem"> = localStorage): number {
  const percent = Number(storage.getItem(SPLIT_KEY) ?? "");
  return percent >= SPLIT_LIMITS.min && percent <= SPLIT_LIMITS.max ? percent : 50;
}

export function saveSplit(percent: number, storage: Pick<Storage, "setItem"> = localStorage): void {
  storage.setItem(SPLIT_KEY, String(Math.round(percent * 10) / 10));
}

/** A length as in a file, such as "5mm", as a number in `unit`. */
export function lengthIn(length: string, unit: keyof typeof POINTS): number {
  const own = (Object.keys(POINTS) as Array<keyof typeof POINTS>).find((u) => length.endsWith(u)) ?? "pt";
  const value = parseFloat(length);
  return own === unit ? value : inUnit(value * POINTS[own], unit);
}

/** A length in points as a number in `unit`, with at most two places. */
export function inUnit(points: number, unit: keyof typeof POINTS): number {
  return Math.round((points / POINTS[unit]) * 100) / 100;
}
