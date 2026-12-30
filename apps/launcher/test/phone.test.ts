// The home screen on a phone held upright: four icons to a row, as on
// iOS, each sized to fit the width, and the tile the system is told of
// is the tile that is drawn.

import { expect, test } from "bun:test";
import {
  PHONE_COLUMNS,
  TILE_SIZE,
  WIDE,
  gridPositions,
  isPhonePortrait,
  metrics,
} from "../src/layout.ts";
import { Harness } from "./harness.ts";

/** An iPhone 13 to 16 held upright, in points, which are the display's
 * logical pixels: Playwright's "iPhone 13" is 390 by 844. */
const IPHONE: [number, number] = [390, 844];

/** Whether one of `drawn` is the rectangle `tile`, as the bench prints
 * it: rounded to a few millionths. */
function hasRect(
  drawn: readonly (readonly number[] | undefined)[],
  tile: { x: number; y: number; width: number; height: number },
): boolean {
  const want = [tile.x, tile.y, tile.width, tile.height];
  return drawn.some(
    (one) =>
      one !== undefined &&
      one.every((value, at) => Math.abs(value - (want[at] ?? NaN)) < 1e-4),
  );
}

test("a phone held upright is told from its viewport", () => {
  expect(isPhonePortrait(IPHONE)).toBe(true);
  // The widest iPhone, a Pro Max, is 440 points wide.
  expect(isPhonePortrait([440, 956])).toBe(true);
  // Turned, or a tablet upright, it is not.
  expect(isPhonePortrait([844, 390])).toBe(false);
  expect(isPhonePortrait([768, 1024])).toBe(false);
  expect(metrics([844, 390])).toBe(WIDE);
  expect(metrics([800, 600])).toBe(WIDE);
});

test("a phone has four icons to a row, of iOS's size and spacing", () => {
  const m = metrics(IPHONE);
  expect(m.columns).toBe(PHONE_COLUMNS);
  // iOS draws icons of 60 points on a screen 390 wide.
  expect(m.tile).toBeCloseTo(60, 4);
  expect(m.labelFontSize).toBeCloseTo(12, 4);
  const positions = gridPositions(IPHONE[0], 5, m);
  const xs = positions.map(([x]) => x);
  // The width left is spread evenly: half an icon at each edge and
  // between icons.
  expect(xs[0]).toBeCloseTo(30, 4);
  expect((xs[1] ?? NaN) - (xs[0] ?? NaN)).toBeCloseTo(90, 4);
  expect(IPHONE[0] - ((xs[3] ?? NaN) + m.tile)).toBeCloseTo(30, 4);
  // The fifth starts the second row.
  expect(positions[4]?.[0]).toBe(xs[0]);
  expect(positions[4]?.[1]).toBeGreaterThan(m.tile + m.labelHeight);
  // A wider phone has larger icons, never larger than a tablet's.
  expect(metrics([440, 956]).tile).toBeGreaterThan(m.tile);
  expect(metrics([499, 1000]).tile).toBeLessThanOrEqual(TILE_SIZE);
  // Every place is a number the protocol carries as it is.
  for (const place of [...positions.flat(), m.tile, m.labelHeight]) {
    expect(Math.fround(place)).toBe(place);
  }
});

test("on a phone the system is told of the tile that is drawn", async () => {
  const harness = await Harness.listed(...IPHONE);
  const tile = harness.tile("calculator");
  expect(tile.width).toBeCloseTo(60, 4);
  // The icon's glass is drawn exactly at the tile.
  const glass = harness.bench.display
    .offscreens(harness.bench.now)
    .map((one) => one.rect);
  expect(hasRect(glass, tile)).toBe(true);
  // Its label is under it, as wide.
  const label = harness.draw().find((one) => one.text === "Calculator");
  expect(label?.rect?.[0]).toBeCloseTo(tile.x, 4);
  expect(label?.rect?.[2]).toBeCloseTo(tile.width, 4);
  // The launcher service grows its copy of the icon from what it was
  // told, which is that tile.
  harness.tapText("Calculator");
  expect(harness.system.opened).toEqual([["calculator", tile]]);
});

test("turning the phone gives the icons the size of the screen", async () => {
  const harness = await Harness.listed(...IPHONE);
  const sizes = () =>
    harness.bench.display
      .offscreens(harness.bench.now)
      .map((one) => one.rect?.[2]);
  expect(sizes().every((width) => Math.abs((width ?? 0) - 60) < 1e-4)).toBe(
    true,
  );
  harness.resize(844, 390);
  harness.rest();
  expect(sizes().every((width) => width === TILE_SIZE)).toBe(true);
  expect(harness.tile("calculator").width).toBe(TILE_SIZE);
});

test("a folder on a phone has its apps' icons at the phone's size", async () => {
  const harness = await Harness.listed(...IPHONE);
  harness.openFolder();
  const tile = harness.tile("cards");
  expect(tile.width).toBeCloseTo(60, 4);
  const panel = harness.bench.display
    .offscreens(harness.bench.now)
    .map((one) => one.rect);
  expect(hasRect(panel, tile)).toBe(true);
});
