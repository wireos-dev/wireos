// The link to WireOS's source at the bottom right of the home screen,
// which the display opens in the browser, and which a phone has in the
// Settings app's About instead.

import { expect, test } from "bun:test";
import { SOURCE_LINK_TEXT, SOURCE_URL } from "../src/launcher.ts";
import {
  HOME_FIELD_STRIP,
  SOURCE_LINK_LEAST_WIDTH,
  SOURCE_LINK_MARGIN,
  showsSourceLink,
  sourceLinkPosition,
} from "../src/layout.ts";
import { Harness } from "./harness.ts";

/** The rectangle of the link's capsule: its text's, which the capsule
 * is around. */
function linkText(harness: Harness): [number, number] | undefined {
  return harness.findText(SOURCE_LINK_TEXT)[0];
}

test("a wide screen has the link at the bottom right, and a tap there opens it", async () => {
  // A computer's screen of 1920 by 1080 at the display's zoom of 2.
  const harness = await Harness.listed(960, 540);
  const center = linkText(harness);
  expect(center).toBeDefined();
  const [x, y] = center ?? [0, 0];
  // Beside the field's pill, which is at most 640 wide and centered.
  expect(x).toBeGreaterThan((960 + 640) / 2);
  expect(y).toBeGreaterThan(540 - HOME_FIELD_STRIP);
  expect(harness.bench.linkAt(x, y)).toBe(SOURCE_URL);
  // The tap is the display's to open: the launcher opens no app.
  harness.tapAt([x, y]);
  expect(harness.launcher.running).toBeUndefined();
  expect(harness.system.opened).toEqual([]);
});

test("where the field leaves no room beside it, the link is above it", async () => {
  const harness = await Harness.listed(700, 525);
  const [x, y] = linkText(harness) ?? [0, 0];
  expect(x).toBeGreaterThan(600);
  expect(y).toBeLessThan(525 - HOME_FIELD_STRIP);
  expect(harness.bench.linkAt(x, y)).toBe(SOURCE_URL);
});

test("a phone shows no link: Settings' About has it", async () => {
  const harness = await Harness.listed(390, 844);
  expect(linkText(harness)).toBeUndefined();
  expect(showsSourceLink([SOURCE_LINK_LEAST_WIDTH - 1, 900])).toBe(false);
  expect(showsSourceLink([SOURCE_LINK_LEAST_WIDTH, 900])).toBe(true);
  // Turned sideways, there is room beside the field.
  const turned = await Harness.listed(844, 390);
  expect(linkText(turned)).toBeDefined();
});

test("the link fades with the home screen while an app runs", async () => {
  const harness = await Harness.listed(960, 540);
  harness.tapText("Calculator");
  expect(harness.launcher.running).toBe("calculator");
  expect(linkText(harness)).toBeUndefined();
  harness.close("calculator");
  expect(linkText(harness)).toBeDefined();
});

test("the link is in the corner, its margin from the edges", () => {
  expect(sourceLinkPosition([960, 540], [60, 28])).toEqual([
    960 - SOURCE_LINK_MARGIN - 60,
    540 - SOURCE_LINK_MARGIN - 28,
  ]);
  expect(sourceLinkPosition([700, 525], [60, 28])).toEqual([
    700 - SOURCE_LINK_MARGIN - 60,
    525 - HOME_FIELD_STRIP - 28,
  ]);
});
