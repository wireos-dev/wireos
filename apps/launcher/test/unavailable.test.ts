// An app that cannot be started: its icon is grayed out, and a tap on
// it asks the system to open it, which refuses and shows why itself,
// without the home screen taking it for open.

import { expect, test } from "bun:test";
import type { AppInfo } from "wireos";
import { ICON_OPACITY } from "../src/glass.ts";
import { UNAVAILABLE_OPACITY } from "../src/icon.ts";
import { UNAVAILABLE_COLOR, appColor } from "../src/items.ts";
import { APPS } from "./apps.ts";
import { Harness } from "./harness.ts";
import { settled } from "./system.ts";

const WHY =
  "Terminal's image is not built: run scripts/make-ports.sh linux-ports/ghostty.";

/** The apps, with the Terminal unavailable for `why`. */
function withTerminal(why: string | undefined): AppInfo[] {
  return APPS.map((app) =>
    app.id === "ghostty" && why !== undefined
      ? { ...app, unavailable: why }
      : app,
  );
}

async function listed(): Promise<Harness> {
  const harness = new Harness();
  await harness.system.answerList(withTerminal(WHY));
  harness.rest();
  return harness;
}

/** The opacity of the offscreen that the tile of app `id` is drawn in. */
function tileOpacity(harness: Harness, id: string): number {
  const tile = harness.tile(id);
  const drawn = harness.bench.display.offscreens(harness.bench.now);
  const found = drawn.find(
    ({ rect }) =>
      rect && Math.abs(rect[0] - tile.x) < 1 && Math.abs(rect[1] - tile.y) < 1,
  );
  return found?.opacity ?? NaN;
}

test("the icon of an app that cannot be started is grayed out", async () => {
  const harness = await listed();
  expect(tileOpacity(harness, "calculator")).toBeCloseTo(ICON_OPACITY, 5);
  expect(tileOpacity(harness, "ghostty")).toBeCloseTo(
    UNAVAILABLE_OPACITY * ICON_OPACITY,
    5,
  );
  const terminal = withTerminal(WHY).find((app) => app.id === "ghostty");
  expect(terminal && appColor(terminal)).toBe(UNAVAILABLE_COLOR);
  // Its name is still there to be read.
  expect(harness.findText("Terminal").length).toBe(1);
});

test("a tap on it asks the system, which refuses, and lists the apps again", async () => {
  const harness = await listed();
  const { launcher, system } = harness;
  system.refuse = true;
  harness.tapText("Terminal");
  expect(system.opened).toEqual([["ghostty", harness.tile("ghostty")]]);
  // Nothing begins to grow: the system, not the home screen, says why.
  expect(launcher.running).toBeUndefined();
  await settled();
  expect(launcher.running).toBeUndefined();
  // The tap asked for the list again: once the image is built, the icon
  // is in color, and a tap opens the app as any.
  await system.answerList(withTerminal(undefined));
  harness.rest();
  expect(tileOpacity(harness, "ghostty")).toBeCloseTo(ICON_OPACITY, 5);
  harness.tapText("Terminal");
  expect(system.opened.map(([id]) => id)).toEqual(["ghostty", "ghostty"]);
  expect(launcher.running).toBe("ghostty");
});

test("an app that became available is followed when the system says it opened", async () => {
  const harness = await listed();
  const { launcher, system } = harness;
  harness.tapText("Terminal");
  await settled();
  system.emit("opened", "ghostty");
  expect(launcher.running).toBe("ghostty");
});
