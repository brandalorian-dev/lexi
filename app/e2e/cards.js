// What the tests of cards share: finding them, and dragging with a real mouse.

import { browser, $ } from "@wdio/globals";

export const card = (name) => $(`//*[@data-card][.//span[contains(@class,"name") and normalize-space()="${name}"]]`);
/** The cards in their order, those selected in brackets. */
export const cards = () =>
  browser.execute(() =>
    Array.from(document.querySelectorAll("[data-view] .grid > *"), (c) => {
      const name = c.querySelector(".name")?.textContent ?? "…";
      return c.getAttribute("aria-selected") === "true" ? `[${name}]` : name;
    }).join(" "),
  );
export const crumbs = () => browser.execute(() => document.querySelector("[data-view] h2")?.textContent ?? null);
export const onCard = () => browser.execute(() => document.activeElement?.closest("[data-card]")?.querySelector(".name")?.textContent ?? null);
export const abstractOf = (name) =>
  browser.execute((name) => {
    const all = Array.from(document.querySelectorAll("[data-card]"));
    return all.find((c) => c.querySelector(".name")?.textContent === name)?.querySelector(".abstract")?.textContent ?? null;
  }, name);

/** With a double click, which does not scroll there by itself as a click does. */
export async function openCard(card) {
  await card.scrollIntoView({ block: "center" });
  await card.doubleClick();
}

// One mouse for all steps of a drag, as in move.e2e.js.
const mouse = () => browser.action("pointer", { id: "mouse", parameters: { pointerType: "mouse" } });

async function pointOf(element, part) {
  const [at, size] = [await element.getLocation(), await element.getSize()];
  return { x: Math.round(at.x + size.width * part), y: Math.round(at.y + size.height / 2) };
}

/** Presses the mouse on a card and moves it so far along something else, without letting go. */
export async function dragOver(from, to, part) {
  const [a, b] = [await pointOf(card(from), 0.5), await pointOf(to, part)];
  await mouse()
    .move(a)
    .down()
    .move({ x: a.x + 3, y: a.y + 6, duration: 30 })
    .move({ ...b, duration: 100 })
    .perform(true);
}
export const letGo = () => mouse().up().perform();
export const target = () =>
  browser.execute(() => {
    const at = document.querySelector("[data-view] :is(.into, .before, .after)");
    if (!at) return null;
    if (at.dataset.end !== undefined) return `end ${at.dataset.end.split("/").pop()}`;
    const how = ["into", "before", "after"].find((c) => at.classList.contains(c));
    return `${how} ${(at.querySelector(".name") ?? at).textContent}`;
  });
