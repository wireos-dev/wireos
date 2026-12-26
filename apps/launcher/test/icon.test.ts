// An icon: its face, and what it does under a pointer.

import { expect, test } from "bun:test";
import { Icons } from "./icons.ts";

test("the calculator's icon shows the four operators", () => {
  const { bench, at } = new Icons();
  const center = (glyph: string): [number, number] => {
    const [x, y, width, height] = bench.rectOf(glyph);
    return [x + width / 2, y + height / 2];
  };
  const [plus, minus] = [center("+"), center("\u2212")];
  const [times, divide] = [center("\u00d7"), center("\u00f7")];
  // Two rows of two, around the middle of the tile.
  const [middleX, middleY] = at(0, 0.5, 0.5);
  expect(plus[0] < middleX && minus[0] > middleX).toBe(true);
  expect(plus[1] < middleY && times[1] > middleY).toBe(true);
  expect([plus[0], minus[0]]).toEqual([times[0], divide[0]]);
  expect([plus[1], times[1]]).toEqual([minus[1], divide[1]]);
  // Its name is under it, and the folder's under the folder's.
  expect(bench.texts()).toContain("Calculator");
  expect(bench.texts()).toContain("Demo");
});

test("a tapped icon asks for its app, or for its folder", () => {
  const icons = new Icons();
  const { bench, sent } = icons;
  bench.tapText("Calculator");
  bench.tap(...icons.at(1, 0.5, 0.5));
  expect(sent).toEqual([
    { kind: "open", id: "calculator" },
    { kind: "openFolder", name: "Demo" },
  ]);
  // A press released elsewhere asks for nothing.
  bench.pointer("down", ...icons.at(0, 0.5, 0.5));
  bench.pointer("up", 1, 1);
  expect(sent.length).toBe(2);
});
