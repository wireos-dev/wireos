// The home screen: which card is maximized, and what tapping and
// hovering do.

import { expect, test } from "bun:test";
import { hex } from "viewwire";
import { CARDS, cardOf } from "../src/cards.ts";
import { CAPTION_SIZE } from "../src/face.ts";
import { minimizedRect } from "../src/layout.ts";
import { Harness, isAt } from "./harness.ts";

test("one card is maximized at the start, and the others are in the column", () => {
  const harness = new Harness();
  const { app } = harness;
  expect(app.maximized).toBe("research");
  expect(app.minimized).toEqual(["calendar", "email", "travel", "notes"]);
  // The maximized card fills the stage and shows its content.
  const { stage } = harness.desk;
  expect(isAt(harness.surface("research"), stage)).toBe(true);
  const texts = harness.bench.texts();
  expect(texts).toContain("Battery aging in cold climates");
  expect(texts).toContain("FINDINGS");
  // A minimized card shows its summary, and not its content.
  expect(texts).toContain("3 await approval");
  expect(texts).not.toContain("Monitoring 2 inboxes");
  // Nothing moves until the user does something.
  expect(harness.bench.display.isAnimating(harness.bench.now)).toBe(false);
  expect(harness.bench.tickInterval()).toBeUndefined();
});

test("the title of every card is drawn once, whichever is maximized", () => {
  const harness = new Harness();
  for (let taps = 0; taps < 5; taps += 1) {
    const texts = harness.bench.texts();
    for (const { title } of CARDS) {
      expect(texts.filter((text) => text === title)).toEqual([title]);
    }
    harness.tapSlot(taps % 4);
  }
});

test("tapping a minimized card maximizes it, and the two swap", () => {
  const harness = new Harness();
  const { app } = harness;
  harness.tapSlot(1);
  expect(app.maximized).toBe("email");
  expect(app.minimized).toEqual(["calendar", "research", "travel", "notes"]);
  const { stage } = harness.desk;
  expect(isAt(harness.surface("email"), stage)).toBe(true);
  // The card that was maximized is where the tapped one was.
  const [x, y] = harness.surface("research");
  const slot = minimizedRect(harness.desk, 1);
  expect(Math.abs(x - slot.x)).toBeLessThan(slot.width / 4);
  expect(Math.abs(y - slot.y)).toBeLessThan(slot.height / 4);
  const texts = harness.bench.texts();
  expect(texts).toContain("Monitoring 2 inboxes");
  expect(texts).toContain("23 of 36 papers");
  expect(texts).not.toContain("Battery aging in cold climates");
  // And back.
  harness.tapSlot(1);
  expect(app.maximized).toBe("research");
  expect(app.minimized).toEqual(["calendar", "email", "travel", "notes"]);
});

test("the cards are the same layers before and after they swap", () => {
  const harness = new Harness();
  const { bench } = harness;
  const layers = bench.display.layerCount;
  const before = bench.operationCount;
  bench.tap(...harness.slot(2));
  // A few properties of the two cards changed, and the order of the
  // cards: nothing was built again.
  expect(bench.operationCount - before).toBeLessThan(24);
  expect(bench.display.layerCount).toBe(layers);
  harness.rest();
  harness.tapSlot(0);
  expect(bench.display.layerCount).toBe(layers);
});

test("the display plays the move, and the app sends nothing meanwhile", () => {
  const harness = new Harness();
  const { bench } = harness;
  const start = harness.surface("travel");
  bench.pointer("down", ...harness.slot(2));
  bench.pointer("up", ...harness.slot(2));
  const sent = bench.operationCount;
  bench.now += 200;
  expect(bench.display.isAnimating(bench.now)).toBe(true);
  // On its way, the card is between its slot and the stage: larger than
  // it was, and smaller than it will be.
  const width = harness
    .draw()
    .filter(({ kind }) => kind === "gradient")
    .map(({ rect }) => rect?.[2] ?? 0);
  const { stage } = harness.desk;
  const moving = width.filter(
    (one) => one > start[2] + 1 && one < stage.width - 1,
  );
  expect(moving.length).toBeGreaterThanOrEqual(2);
  harness.rest();
  bench.sync();
  expect(bench.operationCount).toBe(sent);
  expect(bench.display.isAnimating(bench.now)).toBe(false);
  expect(isAt(harness.surface("travel"), stage)).toBe(true);
});

test("a minimized card is rotated in perspective, and the maximized one is not", () => {
  const harness = new Harness();
  const geometry = harness.desk;
  for (const [slot, id] of harness.app.minimized.entries()) {
    const flat = minimizedRect(geometry, slot);
    const [, top, width, height] = harness.surface(id);
    // Turned about the vertical axis, it is narrower on the screen than
    // it is, and its near edge, at the left, is drawn larger than its
    // far edge: from the top left corner to the bottom right one is
    // not as high as the card.
    expect(width).toBeLessThan(flat.width * 0.9);
    expect(width).toBeGreaterThan(flat.width * 0.6);
    expect(Math.abs(top - flat.y)).toBeLessThan(flat.height * 0.2);
    expect(height).not.toBeCloseTo(flat.height, 0);
  }
  const { stage } = geometry;
  expect(isAt(harness.surface(harness.app.maximized), stage)).toBe(true);
});

test("a pointer over a minimized card turns it toward the user and enlarges it", () => {
  const harness = new Harness();
  const { bench } = harness;
  const rest = harness.surface("email");
  const other = harness.surface("travel");
  const sent = bench.operationCount;
  bench.pointer("move", ...harness.slot(1));
  bench.now += 500;
  const hovered = harness.surface("email");
  // Less rotated, so wider, and larger.
  expect(hovered[2]).toBeGreaterThan(rest[2] * 1.15);
  expect(hovered[0]).toBeLessThan(rest[0]);
  expect(harness.surface("travel")).toEqual(other);
  // The display shows the look by itself: the app sent nothing.
  expect(bench.operationCount).toBe(sent);

  // Pressed, it shrinks back a little, and is dimmed.
  bench.pointer("down", ...harness.slot(1));
  bench.now += 500;
  const pressed = harness.surface("email");
  expect(pressed[2]).toBeLessThan(hovered[2]);
  expect(pressed[2]).toBeGreaterThan(rest[2]);
  bench.pointer("cancel", ...harness.slot(1));

  // It settles back when the pointer leaves.
  bench.pointer("leave", 0, 0);
  bench.now += 500;
  expect(harness.surface("email")).toEqual(rest);
  expect(harness.app.maximized).toBe("research");
});

test("the maximized card has no look, and tapping it does nothing", () => {
  const harness = new Harness();
  const { bench } = harness;
  const { stage } = harness.desk;
  const middle: [number, number] = [
    stage.x + stage.width / 2,
    stage.y + stage.height / 2,
  ];
  const drawn = harness.draw();
  bench.pointer("move", ...middle);
  bench.now += 500;
  expect(harness.draw()).toEqual(drawn);
  bench.tap(...middle);
  harness.rest();
  expect(harness.app.maximized).toBe("research");
  expect(harness.draw()).toEqual(drawn);
  // A card that was minimized loses its looks when it is maximized.
  harness.tapSlot(0);
  const calendar = harness.draw();
  bench.pointer("move", ...middle);
  bench.now += 500;
  expect(harness.draw()).toEqual(calendar);
});

test("every card has an input field, which shows below the maximized card", () => {
  for (const [width, height] of [
    [700, 525],
    [390, 844],
  ] as const) {
    const harness = new Harness(width, height);
    const placeholders = new Set(CARDS.map((card) => card.placeholder));
    expect(placeholders.size).toBe(CARDS.length);
    for (let taps = 0; taps < 5; taps += 1) {
      const shown = cardOf(harness.app.maximized);
      // Only the maximized card's field is drawn.
      const fields = harness
        .draw()
        .filter(({ text }) => placeholders.has(text ?? ""));
      expect(fields.map(({ text }) => text)).toEqual([shown.placeholder]);
      // It is below everything the card shows, as wide as the card, and
      // inside the viewport.
      const card = harness.surface(shown.id);
      const bottom = card[1] + card[3];
      const [x, y, w, h] = fields[0]?.rect ?? [0, 0, 0, 0];
      expect(y).toBeGreaterThan(bottom);
      expect(y + h).toBeLessThanOrEqual(height);
      expect(x).toBeGreaterThan(card[0]);
      expect(x + w).toBeLessThan(card[0] + card[2]);
      for (const { rect } of harness.textsIn(card)) {
        expect((rect?.[1] ?? 0) + (rect?.[3] ?? 0)).toBeLessThanOrEqual(bottom);
      }
      const { red, green, blue } = hex(shown.colors[0]);
      const tint = harness
        .draw()
        .filter(({ kind, color }) => kind === "fill" && color?.[3] === 0.3);
      expect(tint.length).toBe(1);
      expect(tint[0]?.color?.[0]).toBeCloseTo(red, 3);
      expect(tint[0]?.color?.[1]).toBeCloseTo(green, 3);
      expect(tint[0]?.color?.[2]).toBeCloseTo(blue, 3);
      const [fx, fy, fw, fh] = tint[0]?.rect ?? [0, 0, 0, 0];
      expect(fx).toBeCloseTo(card[0], 2);
      expect(fw).toBeCloseTo(card[2], 2);
      expect(fy).toBeGreaterThan(bottom);
      expect(fy + fh).toBeLessThanOrEqual(height - 15.99);
      // It takes no input: a press on it does nothing.
      const before = harness.draw();
      harness.bench.tap(fx + fw / 2, fy + fh / 2);
      harness.rest();
      expect(harness.draw()).toEqual(before);
      harness.tapSlot(taps % 4);
    }
  }
});

test("a new viewport is fitted at once, without an animation", () => {
  const harness = new Harness();
  const { bench } = harness;
  harness.resize(1280, 800);
  expect(bench.display.isAnimating(bench.now)).toBe(false);
  const { stage, minimized } = harness.desk;
  expect(isAt(harness.surface("research"), stage)).toBe(true);
  expect(stage.x + stage.width).toBeLessThan(1280);
  expect(minimized.width).toBeGreaterThan(150);
  // The cards still swap, with an animation.
  bench.tap(...harness.slot(3));
  expect(bench.display.isAnimating(bench.now)).toBe(true);
  harness.rest();
  expect(harness.app.maximized).toBe("notes");
});

/** Whether the text of each of `drawn` is likely to fit the width it is
 * given: an average letter is about half as wide as the font is high. */
function fits(
  drawn: readonly { text?: string; fontSize?: number; rect?: number[] }[],
) {
  return drawn.filter(({ text, fontSize, rect }) => {
    const needed = [...(text ?? "")].length * (fontSize ?? 0) * 0.5;
    return needed > (rect?.[2] ?? 0);
  });
}

test("no text of a maximized card is wider than its place or outside the card", () => {
  for (const [width, height] of [
    [700, 525],
    [1280, 800],
  ] as const) {
    const harness = new Harness(width, height);
    for (let taps = 0; taps < 5; taps += 1) {
      const { stage } = harness.desk;
      const box = harness.surface(harness.app.maximized);
      const texts = harness.textsIn(box);
      expect(texts.length).toBeGreaterThan(8);
      expect(fits(texts).map(({ text }) => text)).toEqual([]);
      for (const { rect } of texts) {
        const [x, y, w, h] = rect ?? [0, 0, 0, 0];
        expect(x + w).toBeLessThanOrEqual(stage.x + stage.width);
        expect(y + h).toBeLessThanOrEqual(stage.y + stage.height);
      }
      harness.tapSlot(taps % 4);
    }
  }
});

test("a narrow viewport keeps the stage, and shows a strip of each minimized card", () => {
  const harness = new Harness(390, 844);
  const geometry = harness.desk;
  const { stage } = geometry;
  expect(geometry.narrow).toBe(true);
  expect(stage.width).toBeGreaterThan(0.8 * 390);
  expect(stage.x + stage.width).toBeLessThan(390);
  // The stage lies over the minimized cards, of which a strip shows.
  for (const [slot, id] of harness.app.minimized.entries()) {
    const [x, , width] = harness.surface(id);
    expect(x).toBeGreaterThanOrEqual(0);
    expect(x).toBeLessThan(stage.x - 24);
    expect(x + width).toBeGreaterThan(stage.x);
    expect(minimizedRect(geometry, slot).y).toBeGreaterThanOrEqual(0);
  }
  // No text of the maximized card is cut off or outside it, whichever
  // card it is.
  for (let taps = 0; taps < 5; taps += 1) {
    const texts = harness.textsIn(harness.surface(harness.app.maximized));
    const onStage = texts.filter(({ rect }) => (rect?.[0] ?? 0) >= stage.x);
    expect(onStage.length).toBeGreaterThan(8);
    expect(fits(onStage).map(({ text }) => text)).toEqual([]);
    for (const { rect } of onStage) {
      const [x, y, w, h] = rect ?? [0, 0, 0, 0];
      expect(x + w).toBeLessThanOrEqual(stage.x + stage.width);
      expect(y + h).toBeLessThanOrEqual(stage.y + stage.height);
    }
    // A tap on the strip that shows maximizes the card.
    const before = harness.app.maximized;
    const [x, y] = harness.slot(taps % 4);
    harness.bench.tap(Math.min(x, stage.x - 12), y);
    harness.rest();
    expect(harness.app.maximized).not.toBe(before);
  }
});

test("a chip is as wide as the display reports its text", () => {
  const harness = new Harness();
  const text = cardOf(harness.app.maximized).status.text;
  // Letters twice as wide as the estimate, at `CAPTION_SIZE`: the chip's
  // label takes the width the display reports, and its fill grows with it.
  for (const letter of new Set(text)) {
    harness.bench.advance(letter, 1.1);
  }
  harness.rest();
  const [x, y, width] = harness.bench.rectOf(text);
  expect(width).toBe(Math.ceil(text.length * CAPTION_SIZE * 1.1));
  // The narrowest fill around the text is the chip's.
  const around = harness
    .draw()
    .flatMap(({ kind, rect }) =>
      kind === "fill" &&
      rect !== undefined &&
      rect[0] < x &&
      rect[1] < y &&
      rect[0] + rect[2] > x + width
        ? [rect[2]]
        : [],
    );
  expect(Math.min(...around)).toBe(width + 16);
});
