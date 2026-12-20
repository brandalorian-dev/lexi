// Reactive theme state shared by the interface. In the Tauri window the window frame
// follows the chosen theme and reports the system theme; in a plain browser (Vite dev
// server) the CSS media query is used instead.

import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  loadPreference,
  resolveTheme,
  savePreference,
  type Theme,
  type ThemePreference,
} from "./theme";

const darkQuery = () => window.matchMedia("(prefers-color-scheme: dark)");

class ThemeState {
  preference = $state<ThemePreference>(loadPreference());
  systemIsDark = $state(false);
  readonly theme: Theme = $derived(resolveTheme(this.preference, this.systemIsDark));

  /** Starts following the system theme. Returns a function that stops it. */
  async start(): Promise<() => void> {
    const query = darkQuery();
    this.systemIsDark = query.matches;
    const onQuery = (e: MediaQueryListEvent) => {
      if (!isTauri()) this.systemIsDark = e.matches;
    };
    query.addEventListener("change", onQuery);

    let unlisten = () => {};
    if (isTauri()) {
      unlisten = await getCurrentWindow().onThemeChanged(({ payload }) => {
        // When a theme is forced, the frame reports the forced theme, not the system's.
        if (this.preference === "system") this.systemIsDark = payload === "dark";
      });
      await this.applyToWindow();
    }
    return () => {
      query.removeEventListener("change", onQuery);
      unlisten();
    };
  }

  async choose(preference: ThemePreference): Promise<void> {
    this.preference = preference;
    savePreference(preference);
    if (isTauri()) await this.applyToWindow();
  }

  private async applyToWindow(): Promise<void> {
    const win = getCurrentWindow();
    await win.setTheme(this.preference === "system" ? null : this.preference);
    if (this.preference === "system") {
      const frame = await win.theme();
      this.systemIsDark = frame ? frame === "dark" : darkQuery().matches;
    }
  }
}

export const themeState = new ThemeState();
