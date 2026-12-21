// @vitest-environment happy-dom
import { beforeEach, describe, expect, it } from "vitest";
import type { BlockData, Run } from "../engine";
import { toDomPoint, toEnginePosition } from "./positions";
import { domText, renderBlock } from "./render";

const plain = { bold: false, italic: false, underline: false, strikethrough: false, link: null };

function block(id: number, text: string, runs: Partial<Run>[] = [], kind: BlockData["kind"] = "paragraph"): BlockData {
  return {
    id,
    kind,
    level: kind === "heading" ? 1 : 0,
    align: "left",
    text,
    runs: runs.map((r) => ({ ...plain, start: 0, end: 0, ...r })),
  };
}

let host: HTMLElement;

function draw(...blocks: BlockData[]): HTMLElement[] {
  const els = blocks.map((b) => renderBlock(document, b));
  host.replaceChildren(...els);
  return els;
}

beforeEach(() => {
  host = document.createElement("div");
  document.body.replaceChildren(host);
});

describe("renderBlock", () => {
  it("draws runs as spans and keeps the text exact", () => {
    const [el] = draw(block(1, "plain bold  end", [{ start: 6, end: 10, bold: true }]));
    expect(el!.tagName).toBe("P");
    expect(el!.innerHTML).toBe('plain <span class="b">bold</span>  end');
    expect(domText(el!)).toBe("plain bold  end");
  });

  it("gives empty blocks and trailing line breaks a placeholder line", () => {
    const [empty, trailing] = draw(block(1, ""), block(2, "one\n"));
    expect(empty!.innerHTML).toBe("<br data-placeholder=\"\">");
    expect(trailing!.innerHTML).toBe('one\n<br data-placeholder="">');
    expect(domText(trailing!)).toBe("one\n");
  });

  it("draws atomic blocks as not editable", () => {
    const [sb, raw] = draw(block(1, "", [], "sceneBreak"), block(2, "| a |", [], "raw"));
    expect(sb!.getAttribute("contenteditable")).toBe("false");
    expect(raw!.textContent).toBe("| a |");
  });
});

describe("positions", () => {
  it("map both ways through spans and emoji", () => {
    // "a🙂" plain, then "bc" italic: UTF-16 offsets 0..5.
    const [el] = draw(block(7, "a🙂bc", [{ start: 3, end: 5, italic: true }]));
    for (let offset = 0; offset <= 5; offset++) {
      if (offset === 2) continue; // inside the emoji
      const point = toDomPoint(host, el!, offset);
      expect(toEnginePosition(host, point.node, point.offset)).toEqual({ block: 7, offset });
    }
  });

  it("read element points and the end of a block", () => {
    const [el] = draw(block(3, "ab", [{ start: 1, end: 2, bold: true }]));
    expect(toEnginePosition(host, el!, 0)).toEqual({ block: 3, offset: 0 });
    expect(toEnginePosition(host, el!, 1)).toEqual({ block: 3, offset: 1 });
    expect(toEnginePosition(host, el!, 2)).toEqual({ block: 3, offset: 2 });
    const span = el!.querySelector("span")!;
    expect(toEnginePosition(host, span, 1)).toEqual({ block: 3, offset: 2 });
  });

  it("put empty blocks at offset 0 and skip the placeholder", () => {
    const [el] = draw(block(4, ""));
    expect(toDomPoint(host, el!, 0)).toEqual({ node: el, offset: 0 });
    expect(toEnginePosition(host, el!, 1)).toEqual({ block: 4, offset: 0 });
  });

  it("treat atomic blocks as one position and points between blocks as the next block", () => {
    const [, sb] = draw(block(1, "ab"), block(2, "", [], "sceneBreak"), block(3, "cd"));
    expect(toEnginePosition(host, sb!, 0)).toEqual({ block: 2, offset: 0 });
    expect(toDomPoint(host, sb!, 0)).toEqual({ node: host, offset: 1 });
    expect(toEnginePosition(host, host, 2)).toEqual({ block: 3, offset: 0 });
    expect(toEnginePosition(host, host, 3)).toEqual({ block: 3, offset: 2 });
    expect(toEnginePosition(host, document.body, 0)).toBeNull();
  });
});
