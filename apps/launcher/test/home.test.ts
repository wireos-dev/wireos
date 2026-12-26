// The home screen: what it shows, and its background.

import { expect, test } from "bun:test";
import { BACKGROUND_IMAGE } from "../src/launcher.ts";
import { Harness } from "./harness.ts";

test("nothing of the icons is drawn until the system has listed the apps", async () => {
  const harness = new Harness();
  harness.rest();
  expect(harness.bench.texts()).toEqual([]);
  // The background is there already.
  expect(harness.draw().map((one) => one.kind)).toEqual([
    "fill",
    "image",
    "gradient",
  ]);
  await harness.system.answerList();
  expect(harness.findText("Calculator").length).toBe(1);
});

test("home shows the calculator and the folder", async () => {
  const harness = await Harness.listed();
  expect(harness.findText("Calculator").length).toBe(1);
  expect(harness.findText("Demo").length).toBe(1);
  // The folder's apps are hidden until it is opened.
  expect(harness.findText("Cards")).toEqual([]);
});

test("the background is a downloaded galaxy under everything", async () => {
  const harness = await Harness.listed();
  const [first, second] = harness.draw();
  // The background color, then the galaxy over it, before anything
  // else.
  expect(first?.kind).toBe("fill");
  expect(second).toMatchObject({ kind: "image", url: BACKGROUND_IMAGE });
});
