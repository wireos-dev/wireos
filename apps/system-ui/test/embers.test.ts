import { expect, test } from "bun:test";
import type { Drawn } from "viewwire/testing";
import type { PromptView } from "wireos";
import { EMBER_COUNT, EMBER_MS, EMBER_RISE } from "../src/embers.ts";
import { FIELD_HEIGHT, PILL_HEIGHT } from "../src/prompt.ts";
import { Harness } from "./harness.ts";

const CALENDAR = { name: "Calendar", color: 0xff3b30 };
/** The height of the bench's screen, `Harness`'s. */
const SCREEN_HEIGHT = 600;

function view(state: PromptView["state"], more = {}): PromptView {
  return {
    app: CALENDAR,
    model: "anthropic/claude-sonnet-5.6",
    height: 64,
    state,
    exchanges: [{ prompt: "x", reply: "", done: [], failed: false }],
    total: { cost: 0, requests: 0 },
    ...more,
  };
}

function show(harness: Harness, prompt: PromptView): void {
  harness.system.emit({ kind: "prompt", prompt });
  harness.bench.sync();
}

/** The embers drawn now: the gradients blended additively, as light. */
function embers(harness: Harness): Drawn[] {
  return harness.bench
    .draw()
    .filter((one) => one.kind === "gradient" && one.blend === "add");
}

/** Lets every ember start rising, and then some of a rise more. */
function underWay(harness: Harness): void {
  harness.bench.now += EMBER_MS[1] + EMBER_MS[0] / 3;
}

test("embers rise out of the field only while the agent works", () => {
  const harness = new Harness();
  show(harness, view("idle"));
  underWay(harness);
  expect(embers(harness)).toEqual([]);

  show(harness, view("working"));
  underWay(harness);
  const rising = embers(harness);
  expect(rising.length).toBeGreaterThan(0);
  expect(rising.length).toBeLessThanOrEqual(EMBER_COUNT);
  // Out of the field's middle, at most the highest rise above it.
  const field = SCREEN_HEIGHT - 8 - FIELD_HEIGHT / 2;
  for (const ember of rising) {
    const [, y = 0, , height = 0] = ember.rect ?? [];
    const middle = y + height / 2;
    expect(middle).toBeLessThan(field);
    expect(middle).toBeGreaterThan(field - EMBER_RISE[1] - 1);
  }
  // Over the strip, the field, and the conversation's card: drawn after
  // all of them.
  const drawn = harness.bench.draw();
  const first = drawn.findIndex((one) => one.blend === "add");
  expect(drawn.slice(first).every((one) => one.blend === "add")).toBe(true);
  // Forever, until the work ends.
  expect(harness.bench.display.isAnimating(harness.bench.now + 60_000)).toBe(
    true,
  );

  // Not while the app asks its user, nor once the work is done.
  show(harness, view("working", { appAsks: true }));
  expect(embers(harness)).toEqual([]);
  show(harness, view("working"));
  underWay(harness);
  expect(embers(harness).length).toBeGreaterThan(0);
  show(harness, view("idle"));
  expect(embers(harness)).toEqual([]);
});

test("embers rise out of the home screen's pill while it writes an app", () => {
  const harness = new Harness();
  const home = { place: "home", height: 96 } as const;
  show(harness, view("idle", home));
  underWay(harness);
  expect(embers(harness)).toEqual([]);
  show(harness, view("working", home));
  underWay(harness);
  const rising = embers(harness);
  expect(rising.length).toBeGreaterThan(0);
  // Above the pill's middle, which they start from, behind the pill.
  const pillBottom = SCREEN_HEIGHT - (home.height - PILL_HEIGHT - 2 * 8);
  for (const ember of rising) {
    const [, y = 0, , height = 0] = ember.rect ?? [];
    expect(y + height / 2).toBeLessThan(pillBottom - PILL_HEIGHT / 2);
  }
  // A failed prompt stops them as a finished one does.
  show(harness, {
    ...view("idle", home),
    exchanges: [{ prompt: "x", reply: "", done: [], failed: true }],
  });
  expect(embers(harness)).toEqual([]);
});

test("presses go through the embers to what is beneath", () => {
  const harness = new Harness();
  show(harness, view("working"));
  // The conversation's card, which opens over the app while the agent
  // works, closed, so that only the app is above the strip.
  harness.bench.tapText("\u2715");
  harness.bench.sync();
  underWay(harness);
  const [ember] = embers(harness);
  const [x = 0, y = 0, width = 0, height = 0] = ember?.rect ?? [];
  // Above the strip, where only the app is.
  expect(y + height).toBeLessThan(SCREEN_HEIGHT - 64);
  expect(
    harness.bench.display.hitTest(
      x + width / 2,
      y + height / 2,
      harness.bench.now,
    ),
  ).toBe(0);
});
