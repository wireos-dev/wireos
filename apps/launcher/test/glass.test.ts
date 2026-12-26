// The glass over an icon: its lens, its band of light, and where it
// reflects the pointer's light.

import { expect, test } from "bun:test";
import { type SceneGraphApp, rect } from "viewwire";
import { Bench } from "viewwire/testing";
import {
  DOME_LIGHT,
  ICON_OPACITY,
  LENS_STRENGTH,
  SHINE_PERIOD_MS,
  SHINE_STAGGER_MS,
  glassTile,
  reflection,
} from "../src/glass.ts";

/** Two glass tiles, the second's band of light one place later. */
const tiles: SceneGraphApp = {
  start(ui) {
    const root = ui.createLayer({ frame: rect(0, 0, 800, 600) });
    const first = glassTile(ui, 0xff9f0a, [], 0);
    const second = glassTile(ui, 0x3d5a80, [], SHINE_STAGGER_MS);
    ui.set(second.tile, { transform: { translate: [200, 0, 0] } });
    ui.setChildren(root, [first.tile, second.tile]);
    ui.setRoot(root);
  },
};

test("a tile is under glass that shines every half minute", () => {
  const { display } = new Bench(tiles);
  const faces = display.offscreens(0);
  expect(faces.map((one) => one.lens)).toEqual([LENS_STRENGTH, LENS_STRENGTH]);
  // The background shows through a little.
  expect(faces.map((one) => one.opacity)).toEqual([ICON_OPACITY, ICON_OPACITY]);
  // Where each tile's band of light starts at a time.
  const shines = (time: number): number[] =>
    display
      .draw(time)
      .filter((one) => one.blend === "add" && one.stops === 5)
      .map((one) => one.shape?.start?.[0] ?? NaN);
  const [first = NaN, second = NaN] = shines(100);
  expect(first).not.toBe(shines(0)[0]);
  // It comes back each period, and crosses the next tile later.
  expect(shines(100 + 3 * SHINE_PERIOD_MS)[0]).toBeCloseTo(first, 3);
  expect(shines(100 + SHINE_STAGGER_MS)[1]).toBeCloseTo(first, 3);
  expect(second).toBeLessThan(first);
});

test("a dome reflects the light on the pointer's side", () => {
  // A light straight above is reflected in the middle.
  const middle = reflection(0.5, 0.5);
  expect(middle[0]).toBeCloseTo(0.5, 6);
  expect(middle[1]).toBeCloseTo(0.5, 6);
  // Further out, the light comes in at a lower angle and the highlight
  // moves further, but stays on the dome.
  const [near] = reflection(0.6, 0.5);
  const [far] = reflection(1, 0.5);
  expect(near).toBeGreaterThan(0.5);
  expect(far).toBeGreaterThan(near);
  expect(far).toBeLessThan(1);
  // Symmetric about the center.
  expect(reflection(0, 0.5)[0]).toBeCloseTo(1 - far, 6);
  // At rest, the light is at the top left.
  expect(DOME_LIGHT[0] < 0.5 && DOME_LIGHT[1] < 0.5).toBe(true);
});
