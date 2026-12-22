// The app's settings as reactive state shared by the interface (settings.ts).

import {
  loadTypingAids,
  loadUnit,
  loadZoom,
  nextZoom,
  saveTypingAids,
  saveUnit,
  saveZoom,
  type LengthUnit,
  type ZoomChange,
} from "./settings";

class SettingsState {
  /** In percent. */
  zoom = $state(loadZoom());
  unit = $state<LengthUnit>(loadUnit());
  typingAids = $state(loadTypingAids());

  changeZoom(change: ZoomChange): void {
    this.zoom = nextZoom(this.zoom, change);
    saveZoom(this.zoom);
  }

  toggleTypingAids(): void {
    this.typingAids = !this.typingAids;
    saveTypingAids(this.typingAids);
  }

  chooseUnit(unit: LengthUnit): void {
    this.unit = unit;
    saveUnit(unit);
  }
}

export const settings = new SettingsState();
