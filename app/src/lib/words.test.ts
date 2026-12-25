import { expect, it } from "vitest";
import { wordsText } from "./words";

it("says how many words there are, and how many of them are selected", () => {
  expect(wordsText({ total: 4567, selected: null })).toBe("4,567 words");
  expect(wordsText({ total: 4567, selected: 123 })).toBe("123 of 4,567 words");
  expect(wordsText({ total: 1, selected: null })).toBe("1 word");
  expect(wordsText({ total: 0, selected: 0 })).toBe("0 of 0 words");
});
