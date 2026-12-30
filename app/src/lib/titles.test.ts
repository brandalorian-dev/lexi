import { describe, expect, it } from "vitest";
import { offersFor, rankChanges, rankNames, titleKind, type Rank } from "./titles";

const OWN: Rank[] = [{ name: "Lantern Captain", abbreviation: "LCpt", addressedAs: "Captain", from: "Harbor Guild" }];

describe("offers for a kind of name", () => {
  it("begin with the ranks of the character's organizations", () => {
    const offers = offersFor("Formal rank", OWN, ["Pilot"]);
    expect(offers.slice(0, 2)).toEqual([
      { text: "Lantern Captain (LCpt)", about: "Harbor Guild" },
      { text: "Pilot", about: "" },
    ]);
    // The same in two services shows once.
    expect(offers.filter((o) => o.text === "Captain (Capt)")).toEqual([
      { text: "Captain (Capt)", about: "Marine Corps, Air Force, Space Force" },
    ]);
    expect(offersFor("addressed rank", OWN, [])[0]).toEqual({ text: "Captain", about: "Harbor Guild" });
  });

  it("have examples for titles, and what others have for the rest", () => {
    expect(offersFor("religious title", OWN, []).map((o) => o.text)).toContain("Rabbi");
    expect(offersFor("family name", OWN, ["Voss"])).toEqual([{ text: "Voss", about: "" }]);
    expect([titleKind("sheriff"), titleKind("Staff Sergeant"), titleKind("PhD"), titleKind("Mara")]).toEqual([
      "law enforcement title",
      "formal rank",
      null,
      null,
    ]);
  });
});

describe("choosing a rank", () => {
  it("fills in the abbreviation and how it is addressed", () => {
    expect(rankNames("Lantern Captain (LCpt)", OWN)).toEqual({ name: "Lantern Captain", abbreviation: "LCpt", addressedAs: "Captain" });
    expect(rankNames("Lieutenant (Junior Grade) (LTJG)", [])).toEqual({
      name: "Lieutenant (Junior Grade)",
      abbreviation: "LTJG",
      addressedAs: "Lieutenant",
    });
    // Without the service it is not clear.
    expect(rankNames("Captain", [])).toEqual({ name: "Captain", abbreviation: null, addressedAs: null });
    expect(rankNames("Staff Sergeant (SSG)", []).addressedAs).toBe("Sergeant");
    expect(rankNames("Lord of Tides", [])).toEqual({ name: "Lord of Tides", abbreviation: null, addressedAs: null });
  });

  it("takes the place of what belonged to the old one, not of what was typed", () => {
    const names = (abbreviation: string) => [
      { kind: "formal rank", name: "Major" },
      { kind: "rank abbreviation", name: abbreviation },
    ];
    expect(rankChanges(names("MAJ"), "Major", "Lieutenant Colonel (LTC)", [])).toEqual([
      { name: "Lieutenant Colonel", kind: "formal rank" },
      { name: "LTC", kind: "rank abbreviation" },
      { name: "Colonel", kind: "addressed rank" },
    ]);
    expect(rankChanges(names("Mjr"), "Major", "Pilot", [])).toEqual([{ name: "Pilot", kind: "formal rank" }]);
    expect(rankChanges(names("MAJ"), "Major", "Pilot", [])).toContainEqual({ name: "", kind: "rank abbreviation" });
  });
});
