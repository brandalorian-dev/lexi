import { describe, expect, it } from "vitest";
import {
  inUnit,
  lengthIn,
  loadPane,
  loadInformation,
  loadSplit,
  loadMentions,
  loadTypingAids,
  loadUnit,
  loadZoom,
  nextZoom,
  paneWidth,
  saveInformation,
  savePane,
  saveSplit,
  saveMentions,
  saveTypingAids,
  saveUnit,
  saveZoom,
  unitForLanguage,
} from "./settings";

function storage() {
  const values = new Map<string, string>();
  return {
    getItem: (key: string) => values.get(key) ?? null,
    setItem: (key: string, value: string) => void values.set(key, value),
  };
}

describe("a pane", () => {
  it("keeps its width and whether it shows", () => {
    const s = storage();
    expect(loadPane("explorer", s)).toEqual({ width: 240, shown: true });
    savePane("explorer", { width: 312, shown: false }, s);
    expect(loadPane("explorer", s)).toEqual({ width: 312, shown: false });
    expect(loadPane("information", s)).toEqual({ width: 280, shown: true });
    savePane("explorer", { width: 312, shown: true }, s);
    expect(loadPane("explorer", s)).toEqual({ width: 312, shown: true });
  });

  it("does not believe any width", () => {
    const s = storage();
    for (const text of ["", "wide", "5", "9000", "300.5", "-300"]) {
      s.setItem("lexi.pane.information", text);
      expect(loadPane("information", s)).toEqual({ width: 280, shown: true });
    }
  });

  it("leaves the page the larger part of the window", () => {
    expect(paneWidth(500, 2000)).toBe(500);
    expect(paneWidth(500, 1000)).toBe(350);
    expect(paneWidth(5000, 5000)).toBe(600);
    expect(paneWidth(10, 1000)).toBe(160);
    expect(paneWidth(300, 100)).toBe(160);
  });
});

it("keeps how the two halves share the room", () => {
  const s = storage();
  expect(loadSplit(s)).toBe(50);
  saveSplit(33.333, s);
  expect(loadSplit(s)).toBe(33.3);
  for (const text of ["", "half", "5", "95"]) {
    s.setItem("lexi.split", text);
    expect(loadSplit(s)).toBe(50);
  }
});

describe("zoom", () => {
  it("moves by steps and stops at the ends", () => {
    expect(nextZoom(100, "in")).toBe(110);
    expect(nextZoom(100, "out")).toBe(90);
    expect(nextZoom(200, "in")).toBe(200);
    expect(nextZoom(50, "out")).toBe(50);
    expect(nextZoom(175, "reset")).toBe(100);
  });

  it("is kept, and anything unknown is 100", () => {
    const s = storage();
    expect(loadZoom(s)).toBe(100);
    saveZoom(150, s);
    expect(loadZoom(s)).toBe(150);
    s.setItem("lexi.zoom", "9000");
    expect(loadZoom(s)).toBe(100);
  });
});

describe("the underlines for the Compendium", () => {
  it("show every time at first, and keep what was chosen while they are off", () => {
    const s = storage();
    expect(loadMentions(s)).toEqual({ choice: "all", shown: true });
    saveMentions({ choice: "file", shown: false }, s);
    expect(loadMentions(s)).toEqual({ choice: "file", shown: false });
    s.setItem("lexi.mentions", "never");
    expect(loadMentions(s)).toEqual({ choice: "all", shown: true });
  });
});

describe("the typing aids", () => {
  it("are on until switched off, which is kept", () => {
    const s = storage();
    expect(loadTypingAids(s)).toBe(true);
    saveTypingAids(false, s);
    expect(loadTypingAids(s)).toBe(false);
    saveTypingAids(true, s);
    expect(loadTypingAids(s)).toBe(true);
  });
});

describe("the unit of length", () => {
  it("starts from the system's region", () => {
    expect(unitForLanguage("en-US")).toBe("in");
    expect(unitForLanguage("en-GB")).toBe("cm");
    expect(unitForLanguage("ja")).toBe("cm");
    expect(unitForLanguage("not a language")).toBe("cm");
  });

  it("is kept once chosen", () => {
    const s = storage();
    expect(loadUnit(s, "en-US")).toBe("in");
    saveUnit("cm", s);
    expect(loadUnit(s, "en-US")).toBe("cm");
  });

  it("converts points", () => {
    expect(inUnit(14.4, "in")).toBe(0.2);
    expect(inUnit(14.4, "cm")).toBe(0.51);
    expect(inUnit(28.3464567, "cm")).toBe(1);
  });

  it("converts the lengths in a file, and leaves those in the same unit as they are", () => {
    expect(lengthIn("-0.125in", "in")).toBe(-0.125);
    expect(lengthIn("0.5in", "cm")).toBe(1.27);
    expect(lengthIn("5mm", "cm")).toBe(0.5);
    expect(lengthIn("36pt", "in")).toBe(0.5);
    expect(lengthIn("1cm", "pt")).toBe(28.35);
  });
});

it("remembers the part of the Information pane", () => {
  const s = storage();
  expect(loadInformation(s)).toBe("details");
  saveInformation("style", s);
  expect(loadInformation(s)).toBe("style");
  saveInformation("moments", s);
  expect(loadInformation(s)).toBe("moments");
  s.setItem("lexi.information", "other");
  expect(loadInformation(s)).toBe("details");
});
