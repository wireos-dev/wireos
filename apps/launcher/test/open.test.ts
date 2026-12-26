// Opening an app: what the launcher app asks of the system, and how the
// home screen follows what becomes of the app.

import { expect, test } from "bun:test";
import { CLOSE_MS, HOME_ZOOM, OPEN_MS } from "../src/launcher.ts";
import { Harness } from "./harness.ts";
import { settled } from "./system.ts";

test("tapping an icon asks for the app from its tile, and home returns", async () => {
  const harness = await Harness.listed();
  const { bench, launcher, system } = harness;
  const homeLayers = bench.display.layerCount;
  harness.tapText("Calculator");
  expect(system.opened).toEqual([["calculator", harness.tile("calculator")]]);
  // It counts as open before the system has said so.
  expect(launcher.running).toBe("calculator");
  system.emit("opened", "calculator");
  // The icons are hidden while it runs.
  expect(bench.texts()).toEqual([]);
  // A second tap where the icon was asks for nothing.
  const tile = harness.tile("calculator");
  harness.tapAt([tile.x + 10, tile.y + 10]);
  expect(system.opened.length).toBe(1);

  system.emit("closing", "calculator");
  expect(launcher.running).toBeUndefined();
  expect(launcher.closing).toBe(true);
  harness.rest();
  system.emit("closed", "calculator");
  expect(launcher.closing).toBe(false);
  expect(bench.display.layerCount).toBe(homeLayers);
  expect(harness.findText("Demo").length).toBe(1);
  expect(harness.findText("Calculator").length).toBe(1);
});

test("the home screen flies toward the tapped icon, fading, and comes back", async () => {
  const harness = await Harness.listed();
  const { bench } = harness;
  const tile = harness.tile("calculator");
  const center = tile.x + tile.width / 2;
  // How far right of the icon's center the folder's name is drawn, and
  // how opaque.
  const name = (time: number) => {
    const drawn = harness.draw(time).find((one) => one.text === "Demo");
    const [x, , width] = drawn?.rect ?? [NaN, NaN, NaN];
    return [x + width / 2 - center, drawn?.color?.[3] ?? 0] as const;
  };
  const [distance] = name(bench.now);
  const start = bench.now;
  bench.tapText("Calculator");
  const [flying, fading] = name(start + OPEN_MS / 2);
  expect(flying).toBeGreaterThan(distance);
  expect(flying).toBeLessThan(distance * HOME_ZOOM);
  expect(fading > 0 && fading < 1).toBe(true);
  // At the end it has grown about the icon, and is not drawn.
  expect(name(start + OPEN_MS + 1)[1]).toBe(0);

  bench.now += 1000;
  const closing = bench.now;
  harness.system.emit("closing", "calculator");
  const [returning, appearing] = name(closing + CLOSE_MS / 2);
  expect(returning).toBeGreaterThan(distance);
  expect(appearing > 0 && appearing < 1).toBe(true);
  const [back, shown] = name(closing + CLOSE_MS);
  expect(back).toBeCloseTo(distance, 3);
  expect(shown).toBe(1);
});

test("an app the system refuses to open is not open", async () => {
  const harness = await Harness.listed();
  harness.system.refuse = true;
  harness.tapText("Calculator");
  expect(harness.launcher.running).toBe("calculator");
  await settled();
  harness.rest();
  expect(harness.launcher.running).toBeUndefined();
  expect(harness.findText("Calculator").length).toBe(1);
  // It can be asked for again.
  harness.tapText("Calculator");
  await settled();
  expect(harness.launcher.running).toBe("calculator");
  expect(harness.system.opened.length).toBe(2);
});

test("what becomes of another app changes nothing", async () => {
  const harness = await Harness.listed();
  const { launcher, system } = harness;
  harness.tapText("Calculator");
  // A stale report, of an app opened earlier, and one of no app at all.
  for (const id of ["cards", "nothing"]) {
    system.emit("closing", id);
    system.emit("closed", id);
  }
  system.emit("opened", "nothing");
  expect(launcher.running).toBe("calculator");
  // An app is gone only after it has closed.
  system.emit("closed", "calculator");
  expect(launcher.running).toBe("calculator");
});

test("a press released elsewhere opens nothing", async () => {
  const harness = await Harness.listed();
  const [icon] = harness.findText("Calculator");
  harness.bench.pointer("down", ...(icon ?? [0, 0]));
  harness.bench.pointer("up", 1, 1);
  harness.rest();
  expect(harness.launcher.running).toBeUndefined();
  expect(harness.system.opened).toEqual([]);
});
