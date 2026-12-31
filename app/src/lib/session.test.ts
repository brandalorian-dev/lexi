import { describe, expect, it } from "vitest";
import { followSpot, readSession, storedSession, type Session, type Spot } from "./session";

describe("a place in a text that was changed elsewhere", () => {
  const at = (caret: number, top: number | null = null): Spot => ({
    caret: { block: caret, offset: 5 },
    top: top === null ? null : { block: top, part: 0.5, gap: 0 },
  });
  const old = ["a", "b", "c", "d"];

  it("stays in its block when others come or go before it", () => {
    expect(followSpot(at(2, 1), old, ["new", "newer", ...old])).toEqual(at(4, 3));
    expect(followSpot(at(3, 2), old, ["b", "c", "d"])).toEqual(at(2, 1));
  });

  it("stays where it is when something changes behind it", () => {
    expect(followSpot(at(1, 0), old, ["a", "b", "x", "y", "d"])).toEqual(at(1, 0));
    expect(followSpot(at(1), old, old)).toEqual(at(1));
  });

  it("stays in a changed block, and does not count the same block twice", () => {
    expect(followSpot(at(1), old, ["a", "changed", "c", "d"])).toEqual(at(1));
    expect(followSpot(at(1, 0), ["a", "a"], ["a", "a", "a"])).toEqual(at(1, 0));
  });
});

describe("the session of a project", () => {
  const tab = { half: 0, temporary: false, spot: null } as const;

  it("comes back with its views, and with the text for one that this version does not know", () => {
    const session: Session = {
      tabs: [{ ...tab, path: "/p/a.md" }, { ...tab, path: "/p/a.md", half: 1, view: "details" }],
      active: 0,
      beside: 1,
      folders: [],
      whole: false,
      closed: [],
    };
    const stored = JSON.parse(JSON.stringify(storedSession(session, "/p"))) as { tabs: object[] };
    expect(readSession(stored, "/p")).toEqual(session);
    stored.tabs[1] = { ...stored.tabs[1], view: "later" };
    expect(readSession(stored, "/p")).toEqual({ ...session, tabs: [session.tabs[0], { ...tab, path: "/p/a.md", half: 1 }] });
  });
});
