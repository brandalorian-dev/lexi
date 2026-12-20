import { describe, expect, it } from "vitest";
import { loadPreference, parsePreference, resolveTheme, savePreference } from "./theme";

describe("parsePreference", () => {
  it("accepts the three known values", () => {
    expect(parsePreference("system")).toBe("system");
    expect(parsePreference("light")).toBe("light");
    expect(parsePreference("dark")).toBe("dark");
  });

  it("falls back to system for missing or unknown values", () => {
    expect(parsePreference(null)).toBe("system");
    expect(parsePreference(undefined)).toBe("system");
    expect(parsePreference("sepia")).toBe("system");
  });
});

describe("resolveTheme", () => {
  it("follows the system when the preference is system", () => {
    expect(resolveTheme("system", true)).toBe("dark");
    expect(resolveTheme("system", false)).toBe("light");
  });

  it("ignores the system when the owner chose a theme", () => {
    expect(resolveTheme("light", true)).toBe("light");
    expect(resolveTheme("dark", false)).toBe("dark");
  });
});

describe("storage", () => {
  it("round-trips a saved preference", () => {
    const values = new Map<string, string>();
    const storage = {
      getItem: (key: string) => values.get(key) ?? null,
      setItem: (key: string, value: string) => void values.set(key, value),
    };
    expect(loadPreference(storage)).toBe("system");
    savePreference("dark", storage);
    expect(loadPreference(storage)).toBe("dark");
  });
});
