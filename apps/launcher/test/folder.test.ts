// The folder: its panel over the home screen, and an app opened from
// it.

import { expect, test } from "bun:test";
import { folderIconRect } from "../src/items.ts";
import { CLOSE_MS, FOLDER_MS, FOLDER_PANEL_BLUR } from "../src/launcher.ts";
import { folderPanel, folderTileRect } from "../src/layout.ts";
import { ITEMS } from "./apps.ts";
import { Harness } from "./harness.ts";

test("the folder opens over the home screen and closes when tapped outside", async () => {
  const harness = await Harness.listed();
  const { launcher } = harness;
  harness.openFolder();
  expect(launcher.folder).toBe("Demo");
  // Its name is above the panel, and its apps' icons are inside.
  const panel = folderPanel([800, 600], 3);
  // The icon's and the folder's.
  expect(harness.findText("Demo").length).toBe(2);
  for (const name of ["Cards", "Controls", "List"]) {
    const found = harness.findText(name);
    expect(found.length).toBe(1);
    const [x, y] = found[0] ?? [NaN, NaN];
    expect(x >= panel.x && x < panel.x + panel.width).toBe(true);
    expect(y >= panel.y && y < panel.y + panel.height).toBe(true);
  }
  // The icons under it cannot be pressed: a tap there closes the folder
  // instead, but a tap on the panel between its icons does nothing.
  harness.tapAt([panel.x + 4, panel.y + 4]);
  expect(launcher.folder).toBe("Demo");
  harness.tapText("Calculator");
  expect(launcher.folder).toBeUndefined();
  expect(launcher.running).toBeUndefined();
  expect(harness.findText("Cards")).toEqual([]);
  harness.tapText("Calculator");
  expect(launcher.running).toBe("calculator");
});

test("the folder's panel is frosted glass over the home screen", async () => {
  const harness = await Harness.listed();
  expect(harness.draw().some((one) => one.kind === "backdrop")).toBe(false);
  harness.openFolder();
  harness.rest();
  const blurs = harness.draw().filter((one) => one.kind === "backdrop");
  expect(blurs.length).toBe(1);
  expect(blurs[0]?.sigma).toBeCloseTo(FOLDER_PANEL_BLUR / 2, 4);
  const panel = folderPanel([800, 600], 3);
  const [x, y, width, height] = blurs[0]?.rect ?? [];
  expect(x).toBeCloseTo(panel.x, 3);
  expect(y).toBeCloseTo(panel.y, 3);
  expect(width).toBeCloseTo(panel.width, 3);
  expect(height).toBeCloseTo(panel.height, 3);
});

test("the folder's panel grows out of the folder's icon", async () => {
  const harness = await Harness.listed();
  const { bench } = harness;
  const panel = folderPanel([800, 600], 3);
  const tile = folderIconRect([800, 600], ITEMS, "Demo");
  const [icon = [0, 0]] = harness.findText("Demo");
  const start = bench.now;
  bench.pointer("down", ...icon);
  bench.pointer("up", ...icon);
  // Where an app's name in the panel is drawn at a time.
  const cards = (time: number) =>
    harness.draw(time).find((one) => one.text === "Cards")?.rect ?? [];
  const [early = NaN, , earlyWidth = NaN] = cards(start + 1);
  const [settledX = NaN, , width = NaN] = cards(start + 1000);
  // It starts small, on the icon, and ends in the panel.
  expect(early).toBeGreaterThan(tile.x);
  expect(early + earlyWidth).toBeLessThan(tile.x + tile.width);
  expect(earlyWidth).toBeLessThan(width / 2);
  expect(settledX).toBeGreaterThan(panel.x);
  expect(settledX + width).toBeLessThan(panel.x + panel.width);
});

test("an app in the folder is asked for from its icon there, and home returns to the folder", async () => {
  const harness = await Harness.listed();
  const { launcher, system } = harness;
  harness.openFolder();
  const tile = harness.tile("cards");
  expect(tile).toEqual(folderTileRect([800, 600], 3, 0));
  harness.tapText("Cards");
  expect(launcher.running).toBe("cards");
  expect(system.opened).toEqual([["cards", tile]]);
  // The folder is hidden while the app runs, and is there again after.
  expect(harness.findText("Demo")).toEqual([]);
  harness.close("cards");
  expect(launcher.folder).toBe("Demo");
  expect(harness.findText("Cards").length).toBe(1);
});

test("apps can be opened one after another", async () => {
  const harness = await Harness.listed();
  const { bench, launcher, system } = harness;
  harness.openFolder();
  const layers = bench.display.layerCount;
  harness.tapText("Cards");
  expect(launcher.running).toBe("cards");
  harness.close("cards");
  harness.tapText("Controls");
  expect(launcher.running).toBe("controls");
  expect(system.opened.map(([id]) => id)).toEqual(["cards", "controls"]);
  // While one closes, another icon's tap opens its app at once.
  system.emit("closing", "controls");
  harness.rest();
  harness.tapText("List");
  expect(launcher.running).toBe("list");
  system.emit("closed", "controls");
  expect(launcher.running).toBe("list");
  expect(bench.display.layerCount).toBe(layers);
});

test("a refused app's folder returns as the home screen does, as when an app closes", async () => {
  const harness = await Harness.listed();
  const { bench, launcher, system } = harness;
  harness.openFolder();
  system.hold = true;
  const [cards = [0, 0]] = harness.findText("Cards");
  bench.pointer("down", ...cards);
  bench.pointer("up", ...cards);
  // Both have begun to fly and to fade when the system refuses.
  bench.now += 200;
  const refused = bench.now;
  await system.answerOpen(true);
  expect(launcher.running).toBeUndefined();
  expect(launcher.folder).toBe("Demo");
  // How opaque a name on the home screen and one in the folder are.
  const opacity = (text: string, time: number) =>
    harness.draw(time).find((one) => one.text === text)?.color?.[3] ?? NaN;
  for (const after of [0, 100, 200, 340]) {
    const home = opacity("Calculator", refused + after);
    expect(home).toBeLessThan(1);
    expect(opacity("Cards", refused + after)).toBeCloseTo(home, 6);
  }
  expect(opacity("Calculator", refused + CLOSE_MS)).toBe(1);
  expect(opacity("Cards", refused + CLOSE_MS)).toBe(1);
  // The folder closes in its own time afterwards.
  harness.rest();
  const closed = bench.now;
  harness.tapText("Calculator");
  expect(launcher.folder).toBeUndefined();
  expect(harness.findText("Cards", closed + FOLDER_MS)).toEqual([]);
});
