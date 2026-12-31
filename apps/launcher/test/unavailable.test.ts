// An app that cannot be started: its icon is grayed out, and a tap on
// it says why instead of asking the system to open it.

import { expect, test } from "bun:test";
import type { AppInfo } from "wireos";
import { ICON_OPACITY } from "../src/glass.ts";
import { UNAVAILABLE_OPACITY } from "../src/icon.ts";
import { UNAVAILABLE_COLOR, appColor } from "../src/items.ts";
import { BODY_FONT_SIZE, PANEL_WIDTH, MARGIN, wrap } from "../src/notice.ts";
import { APPS } from "./apps.ts";
import { Harness } from "./harness.ts";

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

test("a tap on it says why and what to do, and opens nothing", async () => {
  const harness = await listed();
  const { launcher, system } = harness;
  harness.tapText("Terminal");
  expect(system.opened).toEqual([]);
  expect(launcher.running).toBeUndefined();
  expect(launcher.noticeShown).toEqual({
    title: "Terminal cannot open",
    body: WHY,
  });
  expect(harness.findText("Terminal cannot open").length).toBe(1);
  const lines = wrap(WHY, PANEL_WIDTH - 2 * MARGIN, BODY_FONT_SIZE);
  expect(lines.length).toBeGreaterThan(1);
  expect(lines.join(" ")).toBe(WHY);
  for (const line of lines) {
    expect(harness.findText(line).length).toBe(1);
  }
  expect(harness.findText("OK").length).toBe(1);

  // A tap anywhere dismisses it.
  harness.tapText("OK");
  expect(launcher.noticeShown).toBeUndefined();
  expect(harness.findText("Terminal cannot open")).toEqual([]);
  // The tap asked for the list again: once the image is built, the icon
  // is in color, and a tap opens the app.
  await system.answerList(withTerminal(undefined));
  harness.rest();
  expect(tileOpacity(harness, "ghostty")).toBeCloseTo(ICON_OPACITY, 5);
  harness.tapText("Terminal");
  expect(system.opened.map(([id]) => id)).toEqual(["ghostty"]);
  expect(launcher.noticeShown).toBeUndefined();
});

test("lines are broken between words to fit, and a long word is kept whole", () => {
  // At 10 pixels, a character is estimated 5.5 wide: 6 fit in 33.
  expect(wrap("ab cd ef", 33, 10)).toEqual(["ab cd", "ef"]);
  expect(wrap("abcdefghij k", 33, 10)).toEqual(["abcdefghij", "k"]);
  expect(wrap("  ", 33, 10)).toEqual([]);
});

test("the notice fits a phone's screen", async () => {
  const harness = new Harness(390, 844);
  await harness.system.answerList(withTerminal(WHY));
  harness.rest();
  harness.tapText("Terminal");
  const texts = harness.draw().filter((one) => one.kind === "text" && one.rect);
  for (const { rect } of texts) {
    const [x, , width] = rect ?? [0, 0, 0];
    expect(x).toBeGreaterThanOrEqual(0);
    expect(x + width).toBeLessThanOrEqual(390);
  }
});
