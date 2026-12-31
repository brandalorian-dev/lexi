import { describe, expect, it } from "vitest";
import { cardDropAt, cardStep, crumbsOf, dropInto, fits, hasTag, tagsOn } from "./cards";
import { folder, sampleItems, text } from "./project.fakes";

const ONE = "Publications/One";
const [START, PART, END] = [`${ONE}/Start.md`, `${ONE}/Part`, `${ONE}/End.md`];

describe("the path above the cards", () => {
  it("has each folder, the outermost first", () => {
    expect(crumbsOf(sampleItems(), PART).map((c) => c.name)).toEqual(["Publications", "One", "Part"]);
    expect(crumbsOf(sampleItems(), "Publications").map((c) => c.path)).toEqual(["Publications"]);
    expect(crumbsOf(sampleItems(), "Gone/Too")).toEqual([]);
  });
});

describe("the tags on the cards", () => {
  const abouts = [
    { summary: "", tags: ["night", "Sea"] },
    { summary: "", tags: ["sea", "SEA"] },
    { summary: "", tags: [] },
  ];

  it("are counted once for each card, whatever their case", () => {
    expect(tagsOn(abouts)).toEqual([
      { tag: "night", count: 1 },
      { tag: "Sea", count: 2 },
    ]);
  });

  it("leave the cards that have all the chosen ones", () => {
    const left = (...wanted: string[]): number[] => abouts.flatMap((a, i) => (fits(a, wanted) ? [i] : []));
    expect(left()).toEqual([0, 1, 2]);
    expect(left("sea")).toEqual([0, 1]);
    expect(left("Sea", "Night")).toEqual([0]);
    expect(hasTag(["Night"], "nigh")).toBe(false);
  });
});

describe("the keys on the cards", () => {
  // Three in a row, and two in the last one.
  const paths = ["a", "b", "c", "d", "e"];
  const from = (at: string | null, key: string): string | null => cardStep(paths, at, key, 3);

  it("go along the rows, and from one to the other", () => {
    expect(["a", "c", "e"].map((at) => from(at, "ArrowRight"))).toEqual(["b", "d", null]);
    expect(["a", "d"].map((at) => from(at, "ArrowLeft"))).toEqual([null, "c"]);
    expect(["a", "b", "c", "d"].map((at) => from(at, "ArrowDown"))).toEqual(["d", "e", "e", null]);
    expect(["b", "d", "e"].map((at) => from(at, "ArrowUp"))).toEqual([null, "a", "b"]);
    expect([from("c", "Home"), from("c", "End"), from("c", "x")]).toEqual(["a", "e", null]);
    expect(cardStep([], null, "End", 1)).toBeNull();
    expect([from(null, "ArrowDown"), from(null, "ArrowRight")]).toEqual(["a", "a"]);
  });
});

describe("dragging cards", () => {
  const items = sampleItems();

  it("puts them in front of a card or behind it", () => {
    expect(cardDropAt(items, [END], START, 0.2)).toEqual({ to: { folder: ONE, place: "first" }, path: START, side: "before" });
    expect(cardDropAt(items, [START], END, 0.6)).toEqual({ to: { folder: ONE, place: { after: END } }, path: END, side: "after" });
    expect(cardDropAt(items, [END], PART, 0.1)).toMatchObject({ to: { place: { after: START } }, side: "before" });
    // That is where they are.
    expect(cardDropAt(items, [START], PART, 0.1)).toBeNull();
    expect(cardDropAt(items, [START], START, 0.9)).toBeNull();
  });

  it("puts them into the folder of a card, or into one of the path", () => {
    expect(cardDropAt(items, [START, END], PART, 0.5)).toEqual({ to: { folder: PART, place: null }, path: PART, side: null });
    expect(cardDropAt(items, [PART], PART, 0.5)).toBeNull();
    expect(dropInto([START], "Publications")).toEqual({ to: { folder: "Publications", place: null }, path: "Publications", side: null });
    expect(dropInto([START], ONE)).toBeNull();
    expect(dropInto([PART], PART)).toBeNull();
  });

  it("gives nothing a place beside a fixed folder, or in the Archive", () => {
    const tree = [
      folder("Compendium", [folder("Compendium/Themes", [], true), text("Compendium/a.md")], true),
      folder("Archive", [text("Archive/Old.md"), text("Archive/New.md")], true),
    ];
    expect(cardDropAt(tree, ["Compendium/a.md"], "Compendium/Themes", 0.05)).toMatchObject({ path: "Compendium/Themes", side: null });
    expect(cardDropAt(tree, ["Archive/New.md"], "Archive/Old.md", 0.1)).toBeNull();
    expect(cardDropAt(tree, ["Archive/New.md"], "gone", 0.1)).toBeNull();
  });
});
