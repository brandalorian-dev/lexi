// The app's settings as reactive state shared by the interface (settings.ts).

import { loadUnit, loadZoom, nextZoom, saveUnit, saveZoom, type LengthUnit, type ZoomChange } from "./settings";

class SettingsState {
  /** In percent. */
  zoom = $state(loadZoom());
  unit = $state<LengthUnit>(loadUnit());

  changeZoom(change: ZoomChange): void {
    this.zoom = nextZoom(this.zoom, change);
    saveZoom(this.zoom);
  }

  chooseUnit(unit: LengthUnit): void {
    this.unit = unit;
    saveUnit(unit);
  }
}

export const settings = new SettingsState();
