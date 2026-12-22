import { describe, expect, it } from "vitest";
import {
  inUnit,
  loadTypingAids,
  loadUnit,
  loadZoom,
  nextZoom,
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
});
