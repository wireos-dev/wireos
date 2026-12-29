// A launcher app that is started again while an app is open: it takes
// up where the system is.

import { expect, test } from "bun:test";
import { APPS } from "./apps.ts";
import { Harness } from "./harness.ts";

test("a launcher app started under an open app is behind it, at its icon", async () => {
  const harness = new Harness();
  const { bench, launcher, system } = harness;
  await system.answerList(APPS, { id: "cards", closing: false });
  harness.rest();
  expect(launcher.running).toBe("cards");
  // The home screen and the app's folder are hidden as under any app,
  // and the system knows where the icon is, in its open folder.
  expect(launcher.folder).toBe("Demo");
  expect(bench.texts()).toEqual([]);
  expect(system.moved).toEqual([["cards", harness.tile("cards")]]);
  expect(system.opened).toEqual([]);
  // Home returns to the folder, as if this launcher app had opened it.
  harness.close("cards");
  expect(launcher.running).toBeUndefined();
  expect(harness.findText("Cards").length).toBe(1);
  expect(harness.findText("Calculator").length).toBe(1);
});

test("a launcher app started under a closing app sees it close", async () => {
  const harness = new Harness();
  const { launcher, system } = harness;
  await system.answerList(APPS, { id: "calculator", closing: true });
  expect(launcher.running).toBeUndefined();
  expect(launcher.closing).toBe(true);
  expect(launcher.folder).toBeUndefined();
  expect(system.moved).toEqual([["calculator", harness.tile("calculator")]]);
  system.emit("closed", "calculator");
  expect(launcher.closing).toBe(false);
  // No app is open: nothing is adopted, and nothing said.
  const plain = await Harness.listed();
  expect(plain.launcher.running).toBeUndefined();
  expect(plain.system.moved).toEqual([]);
});

test("what the system says before the list is answered is not lost", async () => {
  const harness = new Harness();
  const { launcher, system } = harness;
  // The service's copy of a closing app's icon was pressed just as the
  // list was made.
  system.emit("opened", "calculator");
  expect(launcher.running).toBeUndefined();
  await system.answerList(APPS, { id: "calculator", closing: true });
  expect(launcher.running).toBe("calculator");
  expect(system.moved.length).toBe(1);

  // Events the system sent before the list lead to what the list says.
  const second = new Harness();
  second.system.emit("opened", "list");
  second.system.emit("closing", "list");
  await second.system.answerList(APPS, { id: "list", closing: true });
  expect(second.launcher.closing).toBe(true);
  // And an app that has gone since is gone.
  const third = new Harness();
  third.system.emit("closing", "list");
  third.system.emit("closed", "list");
  await third.system.answerList(APPS, { id: "list", closing: false });
  expect(third.launcher.running).toBeUndefined();
  expect(third.launcher.closing).toBe(false);
  expect(third.system.moved).toEqual([]);
});

test("when the system says the apps changed, the list is asked for again and shown", async () => {
  const harness = await Harness.listed();
  const { system } = harness;
  expect(harness.findText("Tip Calculator").length).toBe(0);
  system.emit("changed", "generated-1");
  const made = {
    id: "generated-1",
    name: "Tip Calculator",
    color: 0x2f6fde,
    face: ["%"] as const,
  };
  await system.answerList([...APPS, made]);
  harness.rest();
  expect(harness.findText("Tip Calculator").length).toBe(1);
});
