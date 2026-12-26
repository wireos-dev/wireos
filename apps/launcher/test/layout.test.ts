import { expect, test } from "bun:test";
import { type SceneGraphApp, rect } from "viewwire";
import { Bench } from "viewwire/testing";
import {
  COLUMN_GAP,
  LABEL_HEIGHT,
  MARGIN,
  TILE_SIZE,
  fit,
  folderColumns,
  folderPanel,
  folderTileRect,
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

test("a folder's panel fits a narrow screen", () => {
  expect(folderColumns(1000, 3)).toBe(3);
  expect(folderColumns(300, 3)).toBe(1);
  // A folder of fewer apps has no empty columns.
  expect(folderColumns(1000, 2)).toBe(2);
  expect(folderColumns(1000, 0)).toBe(1);
  for (const viewport of [
    [1000, 700],
    [300, 600],
  ] as const) {
    const panel = folderPanel(viewport, 3);
    expect(panel.x).toBeGreaterThanOrEqual(0);
    expect(panel.x + panel.width).toBeLessThanOrEqual(viewport[0]);
    const last = folderTileRect(viewport, 3, 2);
    expect(last.x + last.width).toBeLessThanOrEqual(panel.x + panel.width);
    expect(last.y + last.height).toBeLessThanOrEqual(panel.y + panel.height);
  }
});

test("fit shrinks one rectangle onto another", () => {
  const from = rect(0, 48, 800, 552);
  const to = rect(61.6, 61.6, 88, 88);
  let layer = 0;
  const app: SceneGraphApp = {
    start(ui) {
      const root = ui.createLayer({ frame: rect(0, 0, 800, 600) });
      const fitted = ui.createLayer({ frame: from, transform: fit(from, to) });
      ui.setChildren(root, [fitted]);
      ui.setRoot(root);
      layer = fitted;
    },
  };
  const { display } = new Bench(app);
  const hit = (x: number, y: number) => display.hitTest(x, y, 0) === layer;
  expect(hit(to.x + 1, to.y + 1)).toBe(true);
  expect(hit(to.x + to.width - 1, to.y + to.height - 1)).toBe(true);
  expect(hit(to.x - 1, to.y + 1)).toBe(false);
  expect(hit(to.x + to.width + 1, to.y + to.height - 1)).toBe(false);
});
