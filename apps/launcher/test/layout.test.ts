import { expect, test } from "bun:test";
import { rect } from "viewwire";
import {
  COLUMN_GAP,
  LABEL_HEIGHT,
  MARGIN,
  TILE_SIZE,
  gridPositions,
  homeTileRect,
} from "../src/layout.ts";

test("icons fill rows from the top left", () => {
  const pitch = TILE_SIZE + COLUMN_GAP;
  // 800 wide fits five columns at fixed spacing.
  const positions = gridPositions(800, 7);
  const at = (index: number) => positions[index] ?? [NaN, NaN];
  expect(at(0)).toEqual([MARGIN, MARGIN]);
  expect(at(1)[0] - at(0)[0]).toBeCloseTo(pitch, 3);
  expect(at(4)[1]).toBe(MARGIN);
  expect(at(4)[0] + TILE_SIZE).toBeLessThanOrEqual(800 - MARGIN);
  // The sixth icon starts the second row.
  expect(at(5)[0]).toBe(MARGIN);
  expect(at(5)[1]).toBeGreaterThan(MARGIN + TILE_SIZE + LABEL_HEIGHT);
  // A wider screen keeps the spacing and fits more columns.
  const wide = gridPositions(1600, 7);
  expect(wide[1]).toEqual(at(1));
  expect(wide[6]?.[1]).toBe(MARGIN);
  // A narrow screen has one column.
  expect(gridPositions(150, 2).map(([x]) => x)).toEqual([MARGIN, MARGIN]);
  expect(homeTileRect(800, 7, 5)).toEqual(
    rect(MARGIN, at(5)[1], TILE_SIZE, TILE_SIZE),
  );
});
