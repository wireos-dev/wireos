// Where the stage and the minimized cards are, for a viewport.

import { expect, test } from "bun:test";
import { type LayerId, type SceneGraphApp, rect } from "viewwire";
import { Bench } from "viewwire/testing";
import {
  COLUMN_INSET,
  FIELD_GAP,
  FIELD_HEIGHT,
  HOVER_ANGLE,
  MARGIN,
  MAX_MINIMIZED_WIDTH,
  MINIMIZED_ANGLE,
  SLOT_GAP,
  STRIP_WIDTH,
  desk,
  minimizedRect,
  minimizedTransform,
  slotCenter,
} from "../src/layout.ts";

const VIEWPORTS: readonly (readonly [number, number])[] = [
  [700, 525],
  [800, 600],
  [1280, 800],
  [1920, 1080],
  [1024, 1366],
];

test("the stage takes most of the viewport, right of the column", () => {
  for (const [width, height] of VIEWPORTS) {
    const { stage, columnWidth, narrow } = desk([width, height], 4);
    expect(narrow).toBe(false);
    expect(stage.x).toBe(columnWidth);
    expect(stage.y).toBe(MARGIN);
    expect(stage.x + stage.width).toBeCloseTo(width - MARGIN, 3);
    expect(stage.width).toBeGreaterThan(0.7 * width);
  }
});

test("a card and its input field below it are as high as the column", () => {
  for (const viewport of [...VIEWPORTS, [390, 844]] as const) {
    const { stage, field, columnHeight } = desk(viewport, 4);
    expect(columnHeight).toBe(viewport[1] - 2 * MARGIN);
    // The field is in the card's coordinates: below it, and as wide.
    expect(field.x).toBe(0);
    expect(field.width).toBe(stage.width);
    expect(field.height).toBe(FIELD_HEIGHT);
    expect(field.y).toBeCloseTo(stage.height + FIELD_GAP, 3);
    expect(stage.y + field.y + field.height).toBeCloseTo(
      viewport[1] - MARGIN,
      3,
    );
    expect(stage.height).toBeGreaterThan(0.75 * viewport[1]);
  }
});

test("a minimized card is the stage scaled down, and fits its slot in the column", () => {
  for (const viewport of VIEWPORTS) {
    const geometry = desk(viewport, 4);
    const { stage, scale, minimized, columnWidth } = geometry;
    expect(minimized.width).toBeCloseTo(scale * stage.width, 3);
    expect(minimized.height).toBeCloseTo(scale * stage.height, 3);
    expect(minimized.width).toBeLessThanOrEqual(MAX_MINIMIZED_WIDTH + 0.001);
    expect(columnWidth).toBeCloseTo(minimized.width + 2 * COLUMN_INSET, 3);
    const slots = [0, 1, 2, 3].map((slot) => minimizedRect(geometry, slot));
    for (const [index, slot] of slots.entries()) {
      // In the column, and inside the viewport.
      expect(slot.x).toBeCloseTo(COLUMN_INSET, 3);
      expect(slot.x + slot.width).toBeLessThan(stage.x);
      expect(slot.y).toBeGreaterThanOrEqual(MARGIN);
      expect(slot.y + slot.height).toBeLessThanOrEqual(viewport[1] - MARGIN);
      // One below the other, more than the gap apart.
      const above = slots[index - 1];
      if (above) {
        expect(slot.y - (above.y + above.height)).toBeGreaterThan(SLOT_GAP);
      }
    }
    // The first and the last are as far from the edges.
    const [first, last] = [slots[0], slots[3]];
    expect(first && last && first.y - MARGIN).toBeCloseTo(
      (last && viewport[1] - MARGIN - (last.y + last.height)) ?? NaN,
      3,
    );
  }
});

test("a narrow viewport has a strip for a column, under which the cards reach", () => {
  const geometry = desk([390, 844], 4);
  const { stage, minimized, narrow, columnWidth } = geometry;
  expect(narrow).toBe(true);
  expect(columnWidth).toBe(STRIP_WIDTH);
  expect(stage.x).toBe(STRIP_WIDTH);
  expect(stage.x + stage.width).toBeLessThan(390);
  expect(stage.width).toBeGreaterThan(320);
  // A minimized card begins in the strip and ends under the stage.
  const slot = minimizedRect(geometry, 0);
  expect(slot.x).toBeGreaterThan(0);
  expect(slot.x).toBeLessThan(STRIP_WIDTH / 2);
  expect(slot.x + minimized.width).toBeGreaterThan(stage.x);
  // A viewport of no size gives numbers a display accepts.
  const none = desk([0, 0], 4);
  const values = [none.scale, none.stage.width, none.minimized.height];
  expect(values.every((value) => Number.isFinite(value) && value > 0)).toBe(
    true,
  );
});

test("every place is a number the protocol carries as it is", () => {
  for (const viewport of [
    ...VIEWPORTS,
    [390, 844],
    [1234.5, 777.25],
  ] as const) {
    const geometry = desk(viewport, 4);
    const { stage, minimized } = geometry;
    const transform = minimizedTransform(geometry, 2, "hover");
    const places = [
      stage.x,
      stage.width,
      stage.height,
      geometry.scale,
      minimized.width,
      minimized.height,
      geometry.columnCenter,
      ...slotCenter(geometry, 3),
      ...transform.translate,
      ...transform.scale,
    ];
    for (const place of places) {
      expect(Math.fround(place)).toBe(place);
    }
  }
});

test("the transform of a slot puts the stage's layer on the slot, rotated", () => {
  const viewport: [number, number] = [700, 525];
  const geometry = desk(viewport, 4);
  const rest = minimizedTransform(geometry, 1);
  expect(rest.rotateY).toBe(MINIMIZED_ANGLE);
  expect(minimizedTransform(geometry, 1, "hover").rotateY).toBe(HOVER_ANGLE);
  expect(minimizedTransform(geometry, 1, "hover").scale[0]).toBeGreaterThan(
    minimizedTransform(geometry, 1, "pressed").scale[0],
  );
  expect(minimizedTransform(geometry, 1, "pressed").scale[0]).toBeGreaterThan(
    rest.scale[0],
  );

  // On the display's scene: a layer with the stage's frame and the
  // transform of a slot is hit at the slot, and nowhere else.
  let card: LayerId | undefined;
  const app: SceneGraphApp = {
    start(ui) {
      const root = ui.createLayer({ frame: rect(0, 0, ...viewport) });
      // The eye is in front of the middle of the column.
      const column = ui.createLayer({
        frame: rect(0, 0, 2 * geometry.columnCenter, viewport[1]),
        childPerspective: geometry.perspective,
      });
      card = ui.createLayer({ frame: geometry.stage, transform: rest });
      ui.setChildren(column, [card]);
      ui.setChildren(root, [column]);
      ui.setRoot(root);
    },
  };
  const { display } = new Bench(app, ...viewport);
  const hit = (x: number, y: number) => display.hitTest(x, y, 0) === card;
  const slot = minimizedRect(geometry, 1);
  const [x, y] = slotCenter(geometry, 1);
  expect(hit(x, y)).toBe(true);
  expect(hit(x, slot.y + 4)).toBe(true);
  expect(hit(x, slot.y + slot.height - 4)).toBe(true);
  // Rotated, it is narrower than the slot, as much at both sides: the
  // eye is in front of it.
  const inset =
    (slot.width * (1 - Math.cos((MINIMIZED_ANGLE * Math.PI) / 180))) / 2;
  expect(hit(slot.x + inset + 4, y)).toBe(true);
  expect(hit(slot.x + slot.width - inset - 4, y)).toBe(true);
  expect(hit(slot.x + 2, y)).toBe(false);
  expect(hit(slot.x + slot.width - 2, y)).toBe(false);
  // It is not where the stage is, nor in another slot.
  const { stage } = geometry;
  expect(hit(stage.x + stage.width / 2, stage.y + stage.height / 2)).toBe(
    false,
  );
  expect(hit(...slotCenter(geometry, 0))).toBe(false);
  expect(hit(...slotCenter(geometry, 2))).toBe(false);
});
