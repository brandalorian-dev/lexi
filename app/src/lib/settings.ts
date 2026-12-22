// The app's own settings, kept on this computer and never in a file: the zoom and the
// unit lengths are shown in, and the typing aids. The theme has its own module (theme.ts).

/** The zoom steps, in percent. */
export const ZOOM_STEPS: readonly number[] = [50, 67, 75, 90, 100, 110, 125, 150, 175, 200];

export type LengthUnit = "in" | "cm";

const ZOOM_KEY = "lexi.zoom";
const UNIT_KEY = "lexi.unit";
const TYPING_AIDS_KEY = "lexi.typingAids";
const POINTS: Record<LengthUnit, number> = { in: 72, cm: 72 / 2.54 };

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

/** A length in points as a number in `unit`, with at most two places. */
export function inUnit(points: number, unit: LengthUnit): number {
  return Math.round((points / POINTS[unit]) * 100) / 100;
}
