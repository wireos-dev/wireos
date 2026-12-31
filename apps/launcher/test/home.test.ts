// The home screen: what it shows, and its background.

import { expect, test } from "bun:test";
import { BACKGROUND_IMAGE } from "../src/launcher.ts";
import { ITEMS } from "./apps.ts";
import { Harness } from "./harness.ts";

test("nothing of the icons is drawn until the system has listed the apps", async () => {
  const harness = new Harness();
  harness.rest();
  expect(harness.bench.texts()).toEqual([]);
  // The background and its shade are there already.
  const gradients = harness.draw().filter((one) => one.kind === "gradient");
  expect(gradients.length).toBe(1);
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

test("the background is a downloaded photo under everything", async () => {
  const harness = await Harness.listed();
  const [first, second] = harness.draw();
  // The background color, then the photo over it, before anything
  // else.
  expect(first?.kind).toBe("fill");
  expect(second).toMatchObject({ kind: "image", url: BACKGROUND_IMAGE });
});

test("no particles drift behind the icons, and the top of the photo is shaded", async () => {
  const harness = await Harness.listed();
  const drawn = harness.draw();
  // The shade, from the top down, over the photo and under everything.
  expect(drawn[2]).toMatchObject({ kind: "gradient", blend: "normal" });
  expect(drawn[2]?.shape?.start?.[1]).toBe(0);
  expect(drawn[2]?.color?.[3]).toBeGreaterThan(0);
  // The other gradients are the icons': each one's rim, reflection, and
  // band of light, and the shadow under its label. The glow of particles
  // is the system UI's now, while the agent works.
  const glows = drawn.filter((one) => one.kind === "gradient");
  expect(glows.length).toBe(1 + 4 * ITEMS.length);
});
