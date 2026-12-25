import { describe, expect, it } from "vitest";
import { startOf } from "./recovery";

describe("the start of a text", () => {
  it("leaves out the header and signs", () => {
    expect(startOf("---\ntitle: A\n---\n\n# Chapter 1\n\nIt was\ndark.\n")).toBe("Chapter 1 It was dark.");
    expect(startOf("\ufeff---\r\ntitle: A\r\n---\r\nText")).toBe("Text");
    expect(startOf("One\n\n---\n\nTwo")).toBe("One --- Two");
  });

  it("is short", () => {
    expect(startOf("word ".repeat(100), 9)).toBe("word word…");
    expect(startOf("")).toBe("");
  });
});
