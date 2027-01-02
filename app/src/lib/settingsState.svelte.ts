// The app's settings as reactive state shared by the interface (settings.ts).

import {
  loadInformation,
  loadMentions,
  loadPane,
  loadPrompts,
  loadSplit,
  loadTypingAids,
  loadUnit,
  loadZoom,
  nextZoom,
  saveInformation,
  saveMentions,
  savePane,
  savePrompts,
  saveSplit,
  saveTypingAids,
  saveUnit,
  saveZoom,
  splitWithin,
  type InformationPart,
  type LengthUnit,
  type MentionSetting,
  type PaneLayout,
  type PaneName,
  type ZoomChange,
} from "./settings";

class SettingsState {
  /** In percent. */
  zoom = $state(loadZoom());
  unit = $state<LengthUnit>(loadUnit());
  typingAids = $state(loadTypingAids());
  /** The examples in empty fields of Details. */
  prompts = $state(loadPrompts());
  /** The underlines for the words of the Compendium. */
  mentions: MentionSetting = $state.raw(loadMentions());

  panes: Record<PaneName, PaneLayout> = $state({ explorer: loadPane("explorer"), information: loadPane("information") });

  /** The part of the Information pane that shows. */
  information = $state(loadInformation());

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

  togglePrompts(): void {
    this.prompts = !this.prompts;
    savePrompts(this.prompts);
  }

  changeMentions(change: Partial<MentionSetting>): void {
    this.mentions = { ...this.mentions, ...change };
    saveMentions(this.mentions);
  }

  /** `keep`: false while the width is still changing. */
  changePane(name: PaneName, change: Partial<PaneLayout>, keep = true): void {
    this.panes[name] = { ...this.panes[name], ...change };
    if (keep) savePane(name, this.panes[name]);
  }

  showInformation(part: InformationPart): void {
    this.information = part;
    saveInformation(part);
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
