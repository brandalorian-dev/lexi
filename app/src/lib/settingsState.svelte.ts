// The app's settings as reactive state shared by the interface (settings.ts).

import {
  loadPane,
  loadSplit,
  loadTypingAids,
  loadUnit,
  loadZoom,
  nextZoom,
  savePane,
  saveSplit,
  saveTypingAids,
  saveUnit,
  saveZoom,
  splitWithin,
  type LengthUnit,
  type PaneLayout,
  type PaneName,
  type ZoomChange,
} from "./settings";

class SettingsState {
  /** In percent. */
  zoom = $state(loadZoom());
  unit = $state<LengthUnit>(loadUnit());
  typingAids = $state(loadTypingAids());

  panes: Record<PaneName, PaneLayout> = $state({ explorer: loadPane("explorer"), information: loadPane("information") });

  /** How much of the room for both halves the left one has, in percent. */
  split = $state(loadSplit());

  changeZoom(change: ZoomChange): void {
    this.zoom = nextZoom(this.zoom, change);
    saveZoom(this.zoom);
  }

  toggleTypingAids(): void {
    this.typingAids = !this.typingAids;
    saveTypingAids(this.typingAids);
  }

  /** `keep`: false while the width is still changing. */
  changePane(name: PaneName, change: Partial<PaneLayout>, keep = true): void {
    this.panes[name] = { ...this.panes[name], ...change };
    if (keep) savePane(name, this.panes[name]);
  }

  changeSplit(percent: number, keep = true): void {
    this.split = splitWithin(percent);
    if (keep) saveSplit(this.split);
  }

  chooseUnit(unit: LengthUnit): void {
    this.unit = unit;
    saveUnit(unit);
  }
}

export const settings = new SettingsState();
