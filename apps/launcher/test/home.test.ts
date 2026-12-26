// The home screen: what it shows, its background, and its particles.

import { expect, test } from "bun:test";
import { BACKGROUND_IMAGE, PARTICLE_COUNT } from "../src/launcher.ts";
import { ITEMS } from "./apps.ts";
import { Harness } from "./harness.ts";

test("nothing of the icons is drawn until the system has listed the apps", async () => {
  const harness = new Harness();
  harness.rest();
  expect(harness.bench.texts()).toEqual([]);
  // The background and the particles are there already.
  const gradients = harness.draw().filter((one) => one.kind === "gradient");
  expect(gradients.length).toBe(1 + PARTICLE_COUNT);
  await harness.system.answerList();
  expect(harness.findText("Calculator").length).toBe(1);
});

test("home shows the calculator and the folder", async () => {
  const harness = await Harness.listed();
  expect(harness.findText("Calculator").length).toBe(1);
  expect(harness.findText("Demo").length).toBe(1);
  // The folder's apps are hidden until it is opened.
  expect(harness.findText("Cards")).toEqual([]);
  expect(harness.launcher.running).toBeUndefined();
});

test("the background is a downloaded galaxy under everything", async () => {
  const harness = await Harness.listed();
  const [first, second] = harness.draw();
  // The background color, then the galaxy over it, before anything
  // else.
  expect(first?.kind).toBe("fill");
  expect(second).toMatchObject({ kind: "image", url: BACKGROUND_IMAGE });
});

test("particles move on the home screen and rest while an app runs", async () => {
  const harness = await Harness.listed();
  const { bench } = harness;
  expect(bench.display.isAnimating(bench.now)).toBe(true);
  const drawn = harness.draw();
  const glows = drawn.filter((one) => one.kind === "gradient");
  // The background's vignette and each icon's rim, reflection, and band
  // of light are gradients too; the light the dome focuses is clear
  // until a mouse lights it, so it is not drawn.
  expect(glows.length).toBe(1 + PARTICLE_COUNT + 3 * ITEMS.length);
  // The icons are drawn over them.
  const firstGlow = drawn.findIndex((one) => one.kind === "gradient");
  const firstIcon = drawn.findIndex((one) => one.text === "Calculator");
  expect(firstGlow).toBeLessThan(firstIcon);

  harness.tapText("Calculator");
  // Once the app is open, nothing animates, so the display can rest.
  expect(bench.display.isAnimating(bench.now)).toBe(false);
  expect(harness.draw().filter((one) => one.kind === "gradient").length).toBe(
    1,
  );
  // They gather again, behind the icons, when it closes.
  harness.close("calculator");
  expect(bench.display.isAnimating(bench.now)).toBe(true);
  const after = harness.draw();
  expect(after.filter((one) => one.kind === "gradient").length).toBe(
    glows.length,
  );
  expect(after.findIndex((one) => one.kind === "gradient")).toBeLessThan(
    after.findIndex((one) => one.text === "Calculator"),
  );
});
