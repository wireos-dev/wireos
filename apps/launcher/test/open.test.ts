// Opening an app: what the launcher app asks of the system, and how the
// home screen follows what becomes of the app.

import { expect, test } from "bun:test";
import {
  CLOSE_MS,
  HOME_ZOOM,
  Launcher,
  type Msg,
  OPEN_MS,
} from "../src/launcher.ts";
import { Harness } from "./harness.ts";
import { FakeApps, settled } from "./system.ts";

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

test("a refusal that crosses the app's opening does not undo it", async () => {
  const harness = await Harness.listed();
  const { launcher, system } = harness;
  harness.tapText("Calculator");
  system.emit("opened", "calculator");
  system.emit("closing", "calculator");
  harness.rest();
  // The icon is tapped here, and the copy of it that the service draws
  // is tapped there: the service opens the app again, says so, and only
  // then gets the request.
  system.hold = true;
  harness.tapText("Calculator");
  system.emit("opened", "calculator");
  await system.answerOpen(true);
  harness.rest();
  expect(launcher.running).toBe("calculator");
  expect(harness.bench.texts()).toEqual([]);
  // It closes as any app does.
  harness.close("calculator");
  expect(launcher.running).toBeUndefined();
  expect(harness.findText("Calculator").length).toBe(1);

  // Refused with nothing said of the app: it is not open.
  harness.tapText("Calculator");
  system.emit("opened", "cards");
  await system.answerOpen(true);
  expect(launcher.running).toBe("cards");
  harness.close("cards");
  harness.tapText("Calculator");
  await system.answerOpen(true);
  expect(launcher.running).toBeUndefined();
});

test("a refusal is weighed in its turn, after the events that came before it", async () => {
  // As the launcher app runs for the service: what the system sends
  // waits in order, and is handled later, all at once.
  const system = new FakeApps();
  const launcher = new Launcher(system);
  const waiting: Msg[] = [];
  launcher.connect((message) => waiting.push(message));
  launcher.viewportChanged([800, 600]);
  const handle = () => {
    for (const message of waiting.splice(0)) {
      launcher.update(message);
    }
  };
  await system.answerList();
  handle();
  launcher.update({ kind: "open", id: "calculator" });
  system.emit("opened", "calculator");
  system.emit("closing", "calculator");
  handle();
  system.hold = true;
  launcher.update({ kind: "open", id: "calculator" });
  // The service opened the app again, and then refused the request.
  system.emit("opened", "calculator");
  await system.answerOpen(true);
  handle();
  expect(launcher.running).toBe("calculator");
});

test("an older opening's end does not close a newer opening", async () => {
  const harness = await Harness.listed();
  const { launcher, system } = harness;
  harness.tapText("Calculator");
  system.emit("opened", "calculator");
  system.emit("closing", "calculator");
  harness.rest();
  // Asked for again while the service removes the closing one.
  system.hold = true;
  harness.tapText("Calculator");
  system.emit("closed", "calculator");
  expect(launcher.running).toBe("calculator");
  system.emit("opened", "calculator");
  await system.answerOpen(false);
  // The first opening's `closed`, were it to come late.
  system.emit("closed", "calculator");
  expect(launcher.running).toBe("calculator");
  expect(launcher.closing).toBe(false);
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

test("an app that is closing gives way to another, or opens again", async () => {
  const harness = await Harness.listed();
  const { launcher, system } = harness;
  harness.tapText("Calculator");
  system.emit("closing", "calculator");
  harness.rest();
  // The service lets the app grow again when the copy of its icon, which
  // the service draws over the icon, is pressed.
  system.emit("opened", "calculator");
  expect(launcher.running).toBe("calculator");
  // The first closing has nothing to end any more.
  system.emit("closed", "calculator");
  expect(launcher.running).toBe("calculator");

  system.emit("closing", "calculator");
  harness.rest();
  // Its own icon asks for it again while it is still closing.
  harness.tapText("Calculator");
  expect(system.opened.length).toBe(2);
  expect(launcher.running).toBe("calculator");
  // The service removes the closing one at once, and says so first.
  system.emit("closed", "calculator");
  system.emit("opened", "calculator");
  expect(launcher.running).toBe("calculator");
});

test("the pointer can move over a closing app", async () => {
  const harness = await Harness.listed();
  const { bench, launcher, system } = harness;
  harness.tapText("Calculator");
  system.emit("closing", "calculator");
  harness.rest();
  const tile = harness.tile("calculator");
  const center = [tile.x + tile.width / 2, tile.y + tile.height / 2] as const;
  bench.pointer("move", ...center);
  bench.pointer("leave", ...center);
  system.emit("closed", "calculator");
  expect(launcher.closing).toBe(false);
  expect(harness.findText("Demo").length).toBe(1);
});

test("the system is told where the open app's icon is when the viewport changes", async () => {
  const harness = await Harness.listed();
  const { system } = harness;
  harness.resize(700, 500);
  expect(system.moved).toEqual([]);
  harness.tapText("Calculator");
  harness.resize(1000, 700);
  expect(system.moved).toEqual([["calculator", harness.tile("calculator")]]);
  // Also while it closes, since the copy of its icon shrinks onto it.
  system.emit("closing", "calculator");
  harness.resize(900, 700);
  expect(system.moved.length).toBe(2);
  system.emit("closed", "calculator");
  harness.resize(800, 600);
  harness.rest();
  expect(system.moved.length).toBe(2);
  expect(harness.findText("Calculator").length).toBe(1);
});

test("a list the system refuses leaves the home screen empty, and says why", async () => {
  const harness = new Harness();
  const errors: unknown[] = [];
  const error = console.error;
  console.error = (...args: unknown[]) => errors.push(args.join(" "));
  try {
    await harness.system.refuseList();
  } finally {
    console.error = error;
  }
  harness.rest();
  expect(errors).toEqual([
    "launcher: cannot list the apps: RequestError: no permission",
  ]);
  expect(harness.findText("Calculator")).toEqual([]);
});

test("no app is asked for while another is open", async () => {
  const harness = await Harness.listed();
  const { launcher, system } = harness;
  harness.tapText("Calculator");
  launcher.update({ kind: "open", id: "cards" });
  expect(launcher.running).toBe("calculator");
  expect(system.opened.map(([id]) => id)).toEqual(["calculator"]);
  // Nor one that has no icon.
  system.emit("closing", "calculator");
  system.emit("closed", "calculator");
  launcher.update({ kind: "open", id: "nothing" });
  expect(system.opened.length).toBe(1);
});
