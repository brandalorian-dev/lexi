// @vitest-environment happy-dom
import { beforeEach, expect, it } from "vitest";
import { goToPane, type Pane } from "./panes";

let panes: Pane[];

beforeEach(() => {
  document.body.innerHTML = '<button id="tool"></button><p><button id="a"></button></p><p><button id="b"></button></p><p><button id="c"></button></p>';
  panes = Array.from(document.querySelectorAll("p"), (element) => ({
    element,
    focus() {
      const button = element.querySelector("button");
      if (button?.disabled !== false) return false;
      button.focus();
      return true;
    },
  }));
});

const button = (id: string): HTMLButtonElement => document.getElementById(id) as HTMLButtonElement;
function go(from: string, by: 1 | -1, of = panes): string | undefined {
  button(from).focus();
  goToPane(of, panes[1]!, by);
  return document.activeElement?.id;
}

it("goes round the panes in both directions", () => {
  expect([go("a", 1), go("b", 1), go("c", 1)]).toEqual(["b", "c", "a"]);
  expect([go("a", -1), go("b", -1), go("c", -1)]).toEqual(["c", "a", "b"]);
});

it("goes to the page from anywhere else", () => {
  expect([go("tool", 1), go("tool", -1)]).toEqual(["b", "b"]);
  button("b").disabled = true;
  expect([go("tool", 1), go("tool", -1)]).toEqual(["a", "c"]);
});

it("skips a pane with nothing in it", () => {
  button("c").disabled = true;
  expect([go("b", 1), go("a", -1)]).toEqual(["a", "b"]);
  // Alone it keeps the focus.
  expect(go("a", 1, panes.slice(0, 1))).toBe("a");
});
