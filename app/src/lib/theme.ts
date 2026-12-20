// Light and dark themes. The owner's preference is Light, Dark or System; System
// follows the operating system. The window frame follows the same choice.

export type ThemePreference = "system" | "light" | "dark";
export type Theme = "light" | "dark";

export const THEME_PREFERENCES: readonly ThemePreference[] = ["system", "light", "dark"];

const STORAGE_KEY = "lexi.theme";

/** Reads a stored preference, falling back to "system" for anything unknown. */
export function parsePreference(stored: string | null | undefined): ThemePreference {
  return THEME_PREFERENCES.includes(stored as ThemePreference)
    ? (stored as ThemePreference)
    : "system";
}

/** The theme to show for a preference, given whether the system is dark. */
export function resolveTheme(preference: ThemePreference, systemIsDark: boolean): Theme {
  if (preference === "system") return systemIsDark ? "dark" : "light";
  return preference;
}

export function loadPreference(storage: Pick<Storage, "getItem"> = localStorage): ThemePreference {
  return parsePreference(storage.getItem(STORAGE_KEY));
}

export function savePreference(
  preference: ThemePreference,
  storage: Pick<Storage, "setItem"> = localStorage,
): void {
  storage.setItem(STORAGE_KEY, preference);
}
