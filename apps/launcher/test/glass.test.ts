// The glass over an icon: its lens, and its band of light, which crosses
// the icons one after another.

import { expect, test } from "bun:test";
import {
  GLOSS_LENS_STRENGTH,
  SHINE_PERIOD_MS,
  type SceneGraphApp,
  rect,
} from "viewwire";
import { Bench } from "viewwire/testing";
import { ICON_OPACITY, SHINE_STAGGER_MS, glassTile } from "../src/glass.ts";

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
  expect(faces.map((one) => one.lens)).toEqual([
    GLOSS_LENS_STRENGTH,
    GLOSS_LENS_STRENGTH,
  ]);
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
