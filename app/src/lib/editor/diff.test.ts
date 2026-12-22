import { describe, expect, it } from "vitest";
import { diffText } from "./diff";

describe("diffText", () => {
  it("finds an insertion, a deletion and a replacement", () => {
    expect(diffText("abc", "abc")).toBeNull();
    expect(diffText("ac", "abc")).toEqual({ start: 1, endOld: 1, text: "b" });
    expect(diffText("abc", "ac")).toEqual({ start: 1, endOld: 2, text: "" });
    // A Japanese input method replacing the typed romaji with kanji.
    expect(diffText("私はnihongo", "私は日本語")).toEqual({ start: 2, endOld: 9, text: "日本語" });
  });

  it("never splits a surrogate pair", () => {
    // 🙂 (U+1F642) and 🙃 (U+1F643) share their high surrogate.
    const change = diffText("a🙂b", "a🙃b");
    expect(change).toEqual({ start: 1, endOld: 3, text: "🙃" });
    // U+1F600 (D83D DE00) and U+1F200 (D83C DE00) share their low surrogate: the
    // common suffix must not stop inside the pair.
    expect(diffText("😀x", "\u{1F200}x")).toEqual({ start: 0, endOld: 2, text: "\u{1F200}" });
  });

  it("handles repeated characters at the edit", () => {
    expect(diffText("aa", "aaa")).toEqual({ start: 2, endOld: 2, text: "a" });
  });

  it("places an insertion at the caret when it fits there", () => {
    expect(diffText("日日", "日日日", 1)).toEqual({ start: 1, endOld: 1, text: "日" });
    expect(diffText("ab", "aXb", 1)).toEqual({ start: 1, endOld: 1, text: "X" });
    expect(diffText("ab", "Xab", 0)).toEqual({ start: 0, endOld: 0, text: "X" });
    // The change is somewhere else, or not only an insertion.
    expect(diffText("ab", "abX", 1)).toEqual({ start: 2, endOld: 2, text: "X" });
    expect(diffText("私はnihongo", "私は日本語", 9)).toEqual({ start: 2, endOld: 9, text: "日本語" });
  });
});
