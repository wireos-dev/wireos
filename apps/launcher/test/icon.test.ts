// An icon: its face, and what it does under a pointer.

import { expect, test } from "bun:test";
import {
  GLOSS_REST_LIGHT as DOME_LIGHT,
  Sizing,
  element,
  glossReflection as reflection,
} from "viewwire";
import { Bench } from "viewwire/testing";
import { ICON_OPACITY } from "../src/glass.ts";
import {
  HOVER_FOLLOW_MS,
  JELLY_KEYFRAMES,
  JELLY_MS,
  PRESSED_OPACITY,
  Icon,
  SMALL_TILE_SCALE,
  TRIO,
} from "../src/icon.ts";
import { homeItems } from "../src/items.ts";
import { TILE_SIZE, homeTileRect } from "../src/layout.ts";
import { HomeScreen } from "../src/screens.ts";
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

test("each finger presses its own icon", () => {
  const icons = new Icons();
  const { bench, sent } = icons;
  const calculator = icons.at(0, 0.5, 0.5);
  bench.pointer("down", ...calculator, 1);
  bench.pointer("down", ...icons.at(1, 0.5, 0.5), 2);
  // The second finger is lifted away from its icon, so it opens nothing;
  // the first is lifted on its own and opens the calculator.
  bench.pointer("up", ...calculator, 2);
  expect(sent).toEqual([]);
  bench.pointer("up", ...calculator, 1);
  expect(sent).toEqual([{ kind: "open", id: "calculator" }]);
  // No icon is left pressed.
  expect(icons.opacities()).toEqual([ICON_OPACITY, ICON_OPACITY, ICON_OPACITY]);
});

test("icons let the background show through", () => {
  const icons = new Icons();
  const { bench } = icons;
  const usual = [ICON_OPACITY, ICON_OPACITY, ICON_OPACITY];
  expect(icons.opacities()).toEqual(usual);
  // A pressed icon is dimmer still, and comes back when the press is
  // taken away, which opens nothing.
  const corner = icons.at(0, 0.1, 0.1);
  bench.pointer("down", ...corner);
  expect(icons.opacities()[0]).toBeCloseTo(PRESSED_OPACITY * ICON_OPACITY, 6);
  bench.pointer("cancel", ...corner);
  expect(icons.opacities()).toEqual(usual);
  expect(icons.sent).toEqual([]);
});

/** Whether two points are the same, as the display keeps them. */
function same(a: readonly number[], b: readonly number[]): boolean {
  return (
    a.length === b.length &&
    a.every((value, index) => Math.abs(value - (b[index] ?? NaN)) < 1e-6)
  );
}

test("the pointer lights the icon under it more strongly", () => {
  const icons = new Icons();
  const { bench } = icons;
  // Where the first icon's dome is brightest, and how bright and opaque
  // it is there.
  const highlight = (time = bench.now) => {
    const dome = bench.display
      .draw(time)
      .find((one) => one.shape?.radius?.[0] === 0.95);
    return [dome?.shape?.center ?? [NaN, NaN], dome?.color ?? []] as const;
  };
  const rest = () => {
    bench.now += 1000;
  };
  const [atRest, restColor] = highlight();
  expect(same(atRest, DOME_LIGHT)).toBe(true);

  // With the pointer right of the center, the light comes from the
  // right and is stronger.
  bench.pointer("move", ...icons.at(0, 0.9, 0.5));
  const [gliding] = highlight(bench.now + HOVER_FOLLOW_MS / 2);
  rest();
  const [lit, color] = highlight();
  expect(same(lit, reflection(0.9, 0.5))).toBe(true);
  expect(lit[0]).toBeGreaterThan(0.5);
  expect(lit[1]).toBeCloseTo(0.5, 3);
  // It glides there.
  expect(gliding[0]).toBeGreaterThan(DOME_LIGHT[0]);
  expect(gliding[0]).toBeLessThan(lit[0] ?? NaN);
  expect(color[0]).toBeGreaterThan(restColor[0] ?? NaN);
  expect(color[3]).toBeGreaterThan(restColor[3] ?? NaN);
  // The light the dome focuses gathers on the other side.
  const caustic = bench.display
    .draw(bench.now)
    .find((one) => one.shape?.radius?.[0] === 0.45);
  expect(caustic?.shape?.center?.[0]).toBeLessThan(0.5);
  expect(caustic?.shape?.center?.[1]).toBeCloseTo(0.5, 3);

  // It settles when the pointer moves off the tile or leaves.
  bench.pointer("move", ...icons.at(0, 0.5, 1.1));
  rest();
  expect(same(highlight()[0], DOME_LIGHT)).toBe(true);
  bench.pointer("move", ...icons.at(0, 0.1, 0.9));
  rest();
  const [fromBottomLeft] = highlight();
  expect(fromBottomLeft[0]).toBeLessThan(0.5);
  expect(fromBottomLeft[1]).toBeGreaterThan(0.5);
  bench.pointer("leave", ...icons.at(0, 0.1, 0.9));
  rest();
  expect(same(highlight()[0], DOME_LIGHT)).toBe(true);
});

test("an icon wobbles like jelly when the mouse enters", () => {
  const icons = new Icons();
  const { bench } = icons;
  // The width of the first icon's face on screen at a time, in tiles.
  const width = (time: number) =>
    (bench.display
      .draw(time)
      .find((one) => one.kind === "fill" && one.color?.[0] === 1)?.rect?.[2] ??
      NaN) / TILE_SIZE;
  bench.pointer("move", ...icons.at(0, 0.5, 0.5));
  const start = bench.now;
  // It passes through each keyframe's scale and ends at its size.
  for (const [offset, scale] of JELLY_KEYFRAMES) {
    expect(width(start + offset * JELLY_MS)).toBeCloseTo(scale, 3);
  }
  expect(width(start + JELLY_MS)).toBeCloseTo(1, 3);
  // Moving within the icon does not start it again.
  bench.now = start + 0.5 * JELLY_MS;
  bench.pointer("move", ...icons.at(0, 0.6, 0.6));
  const [offset, scale] = JELLY_KEYFRAMES[2] ?? [NaN, NaN];
  expect(width(start + offset * JELLY_MS)).toBeCloseTo(scale, 3);
});

test("a folder's icon shows small copies of its apps' icons", () => {
  const { bench, at } = new Icons();
  const drawn = bench.display.draw(bench.now);
  const [left, top] = at(1, 0, 0);
  const [right, bottom] = at(1, 1, 1);
  // Each app in the Demo folder has its glyph drawn inside the folder's
  // tile, smaller than on an app's own tile.
  for (const glyph of ["3D", "\u2261", "\u2195"]) {
    const text = drawn.find((one) => one.kind === "text" && one.text === glyph);
    const [x, y, width, height] = text?.rect ?? [NaN, NaN, NaN, NaN];
    expect(x).toBeGreaterThanOrEqual(left);
    expect(y).toBeGreaterThanOrEqual(top);
    expect(x + width).toBeLessThanOrEqual(right);
    expect(y + height).toBeLessThanOrEqual(bottom);
    expect(width).toBeLessThan(SMALL_TILE_SCALE * TILE_SIZE + 0.01);
  }
  // On the tiles of its apps' colors, the size of the glyphs' boxes.
  const near = (a: number | undefined, b: number) =>
    Math.abs((a ?? NaN) - b) < 1e-3;
  const cards = drawn.find((one) => {
    const [red, green, blue] = one.color ?? [];
    const color = [0x3d, 0x5a, 0x80].map((channel) => channel / 255);
    return (
      one.kind === "fill" &&
      near(red, color[0] ?? NaN) &&
      near(green, color[1] ?? NaN) &&
      near(blue, color[2] ?? NaN)
    );
  });
  expect(cards?.rect?.[2]).toBeCloseTo(SMALL_TILE_SCALE * TILE_SIZE, 3);
});

test("a face of three draws one large glyph and two small at the right", () => {
  const gear = "\u2699\ufe0e";
  const [settings] = homeItems([
    {
      id: "settings",
      name: "Settings",
      color: 0x636366,
      face: [gear, gear, gear],
    },
  ]);
  if (settings === undefined) {
    throw new Error("no item");
  }
  const bench = new Bench({
    update() {},
    view: () =>
      element(new HomeScreen(), {
        sizing: Sizing.FILL,
        children: [new Icon(settings, 0)],
      }),
  });
  const gears = bench
    .draw()
    .filter((one) => one.kind === "text" && one.text === gear)
    .map((one): readonly [number, number, number, number] =>
      one.rect ? [...one.rect] : [NaN, NaN, NaN, NaN],
    );
  expect(gears.length).toBe(3);
  const [large, upper, lower] = gears.map(([x, y, width, height]) => ({
    x: x + width / 2,
    y: y + height / 2,
    size: width,
  }));
  // Each is where TRIO puts it on the tile, as a tile's size is 88.
  const tile = homeTileRect(800, 1, 0);
  TRIO.forEach(([u, v], index) => {
    const one = [large, upper, lower][index];
    expect(one?.x).toBeCloseTo(tile.x + u * TILE_SIZE, 3);
    expect(one?.y).toBeCloseTo(tile.y + v * TILE_SIZE, 3);
  });
  expect(large?.size ?? 0).toBeGreaterThan(upper?.size ?? Infinity);
  expect(upper?.size ?? 0).toBeGreaterThan(lower?.size ?? Infinity);
});
