import { describe, expect, it } from "vitest";
import {
  cardDropAt,
  cardStep,
  crumbsOf,
  dropInto,
  endDropAt,
  everythingIn,
  fits,
  hasTag,
  headDropAt,
  isCardOf,
  nearestTo,
  openSections,
  showsInside,
  tagsOn,
  withSections,
} from "./cards";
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
  const lines = [["a", "b", "c"], ["d", "e"]];
  const from = (at: string | null, key: string): string | null => cardStep(lines, at, key);

  it("go along the rows, and from one to the other", () => {
    expect(["a", "c", "e"].map((at) => from(at, "ArrowRight"))).toEqual(["b", "d", null]);
    expect(["a", "d"].map((at) => from(at, "ArrowLeft"))).toEqual([null, "c"]);
    expect(["a", "b", "c", "d"].map((at) => from(at, "ArrowDown"))).toEqual(["d", "e", "e", null]);
    expect(["b", "d", "e"].map((at) => from(at, "ArrowUp"))).toEqual([null, "a", "b"]);
    expect([from("c", "Home"), from("c", "End"), from("c", "x")]).toEqual(["a", "e", null]);
    expect(cardStep([], null, "End")).toBeNull();
    expect([from(null, "ArrowDown"), from(null, "ArrowRight")]).toEqual(["a", "a"]);
  });
});

describe("the keys among sections", () => {
  it("stop at each heading", () => {
    const lines = [["a", "b"], ["Part"], ["c", "d"], ["Empty"], ["e"]];
    const go = (key: string, at: string): string | null => cardStep(lines, at, key);
    expect(["b", "Part", "d", "Empty", "e"].map((at) => go("ArrowDown", at))).toEqual(["Part", "c", "Empty", "e", null]);
    expect(["Part", "d", "e"].map((at) => go("ArrowUp", at))).toEqual(["a", "Part", "Empty"]);
    expect(["b", "Part", "d"].map((at) => go("ArrowRight", at))).toEqual(["Part", "c", "Empty"]);
  });
});

describe("sections", () => {
  const IN = `${PART}/In.md`;
  const [all, closed] = [{ whole: true, closed: new Set<string>() }, { whole: true, closed: new Set([PART]) }];

  it("have a card for everything below the folder, unless they are closed", () => {
    const paths = ["Publications", ONE, START, PART, IN, "Research"];
    const among = (folder: string, sections: Parameters<typeof isCardOf>[2]): string[] => paths.filter((p) => isCardOf(folder, p, sections));
    expect(among(ONE, { whole: false, closed: new Set() })).toEqual([START, PART]);
    expect(among(ONE, all)).toEqual([START, PART, IN]);
    expect(among("Publications", closed)).toEqual([ONE, START, PART]);
    // The folder that shows is no section itself.
    expect(among(PART, closed)).toEqual([IN]);
    expect([all, closed].map((s) => showsInside(ONE, PART, s))).toEqual([true, false]);
    expect(showsInside(ONE, ONE, closed)).toBe(true);
    expect(showsInside(ONE, PART, { ...all, whole: false })).toBe(false);
  });

  it("are found in the tree", () => {
    const inside = sampleItems()[0]!.items;
    expect(everythingIn(inside).map((i) => i.path)).toEqual([ONE, START, PART, IN, END]);
    expect([...openSections(inside, closed)]).toEqual([ONE]);
    expect([...openSections(inside, { ...all, whole: false })]).toEqual([]);
    expect([...withSections([IN], "Publications")].sort()).toEqual([ONE, PART, IN].sort());
  });

  it("take cards in front of them, at their start and at their end", () => {
    const items = sampleItems();
    expect(headDropAt(items, [END], PART, 0.1, true)).toEqual({ to: { folder: ONE, place: { after: START } }, path: PART, side: "before" });
    expect(headDropAt(items, [END], PART, 0.6, true)).toEqual({ to: { folder: PART, place: "first" }, path: PART, side: null });
    expect(headDropAt(items, [END], PART, 0.6, false)).toEqual({ to: { folder: PART, place: null }, path: PART, side: null });
    expect(headDropAt(items, [IN], PART, 0.6, true)).toBeNull();
    expect(endDropAt(items, [START], ONE)).toEqual({ to: { folder: ONE, place: { after: END } }, path: ONE, side: "end" });
    expect(endDropAt(items, [END], ONE)).toBeNull();
    // From one section straight to a place in another.
    expect(cardDropAt(items, [START], IN, 0.9)).toEqual({ to: { folder: PART, place: { after: IN } }, path: IN, side: "after" });
  });

  it("do not go into themselves, nor get an order in the Archive", () => {
    const items = sampleItems();
    expect(cardDropAt(items, [PART], IN, 0.1)).toBeNull();
    expect(headDropAt(items, [PART], PART, 0.9, true)).toBeNull();
    expect(endDropAt(items, [PART], PART)).toBeNull();
    expect(endDropAt(items, [START], "Archive")).toBeNull();
    // In a folder there Lexi would forget where a file came from.
    const old = folder("Archive/Old", [text("Archive/Old/x.md")]);
    const tree = [folder("Archive", [text("Archive/a.md"), old], true)];
    for (const isOpen of [true, false]) {
      expect([0.1, 0.6].map((part) => headDropAt(tree, ["Archive/a.md"], old.path, part, isOpen))).toEqual([null, null]);
    }
    expect(dropInto(tree, ["Archive/a.md"], old.path)).toBeNull();
    expect(dropInto(tree, ["Archive/Old/x.md"], "Archive")).toMatchObject({ to: { folder: "Archive" } });
  });
});

describe("what is nearest to the mouse", () => {
  const at = (name: string, left: number, right: number, top: number, bottom: number) => ({ name, box: { left, right, top, bottom } });
  const all = [at("One", 0, 1000, 0, 60), at("a", 20, 260, 75, 180), at("Two", 0, 1000, 195, 255), at("b", 20, 260, 270, 375), at("c", 275, 515, 270, 375)];
  const near = (x: number, y: number): string | undefined => nearestTo(all, x, y)?.name;

  it("is the card in the same row, however far away it is", () => {
    expect([near(660, 165), near(900, 80), near(900, 300), near(100, 300)]).toEqual(["a", "a", "c", "b"]);
    expect([near(660, 30), near(660, 190), near(300, 500)]).toEqual(["One", "Two", "c"]);
    expect(nearestTo([], 1, 1)).toBeNull();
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
    expect(dropInto(items, [START], "Publications")).toEqual({ to: { folder: "Publications", place: null }, path: "Publications", side: null });
    expect(dropInto(items, [START], ONE)).toBeNull();
    expect(dropInto(items, [PART], PART)).toBeNull();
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
