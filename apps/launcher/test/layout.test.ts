import { expect, test } from "bun:test";
import { type Rect, type SceneGraphApp, rect } from "viewwire";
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
  metrics,
} from "../src/layout.ts";

test("icons fill rows from the top left, spread to the width", () => {
  // 800 wide fits five columns at least COLUMN_GAP apart.
  const positions = gridPositions(800, 7);
  const at = (index: number) => positions[index] ?? [NaN, NaN];
  const gap = at(0)[0];
  expect(gap).toBeGreaterThanOrEqual(COLUMN_GAP);
  expect(at(0)[1]).toBe(MARGIN);
  // The gaps between icons are the margins at the edges.
  expect(at(1)[0] - at(0)[0]).toBeCloseTo(TILE_SIZE + gap, 3);
  expect(at(4)[1]).toBe(MARGIN);
  expect(800 - (at(4)[0] + TILE_SIZE)).toBeCloseTo(gap, 3);
  // The sixth icon starts the second row.
  expect(at(5)[0]).toBe(gap);
  expect(at(5)[1]).toBeGreaterThan(MARGIN + TILE_SIZE + LABEL_HEIGHT);
  // A wider screen fits more columns.
  const wide = gridPositions(1600, 7);
  expect(wide[6]?.[1]).toBe(MARGIN);
  // A narrow screen has one column, in the middle.
  expect(gridPositions(150, 2).map(([x]) => x)).toEqual([31, 31]);
  expect(homeTileRect(800, 7, 5)).toEqual(
    rect(gap, at(5)[1], TILE_SIZE, TILE_SIZE),
  );
});

test("the icons have iOS's proportions", () => {
  // An iPhone's home screen, 393 points wide, has four columns of icons
  // 60 points wide, about half an icon apart: the same, scaled.
  const scale = TILE_SIZE / 60;
  const positions = gridPositions(393 * scale, 4);
  expect(positions[3]?.[1]).toBe(MARGIN);
  const gap = (positions[0]?.[0] ?? NaN) / scale;
  expect(gap).toBeGreaterThan(27);
  expect(gap).toBeLessThan(33);
  // A row is about 1.6 icons high, its label included.
  const row = (gridPositions(393 * scale, 5)[4]?.[1] ?? NaN) - MARGIN;
  expect(row / TILE_SIZE).toBeCloseTo(1.6, 1);
});

test("a folder's panel fits a narrow screen", () => {
  expect(folderColumns(1000, 3)).toBe(3);
  expect(folderColumns(300, 3)).toBe(2);
  expect(folderColumns(200, 3)).toBe(1);
  // A folder of fewer apps has no empty columns.
  expect(folderColumns(1000, 2)).toBe(2);
  expect(folderColumns(1000, 0)).toBe(1);
  for (const viewport of [
    [1000, 700],
    [300, 600],
    [200, 600],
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

test("places are worked out in 32-bit floats, step by step", () => {
  // Each step rounded to 32 bits, as the launcher in Rust computed
  // places before it. Rounding once at the end gives a tile that is
  // 0.00001 higher or lower, which moves a label by a device pixel
  // where its middle falls between two.
  const viewport: [number, number] = [700, 525];
  const panel = folderPanel(viewport, 3);
  expect(panel).toEqual(
    rect(
      141.44000244140625,
      167.45999145507812,
      417.1199951171875,
      190.0800018310547,
    ),
  );
  const tiles = [0, 1, 2].map((at) => folderTileRect(viewport, 3, at));
  expect(tiles.map((tile) => tile.x)).toEqual([
    178.39999389648438, 306, 433.5999755859375,
  ]);
  expect(tiles.map((tile) => tile.y)).toEqual(
    Array(3).fill(204.41998291015625),
  );
  // Every place is a number the protocol carries as it is.
  const places = [...gridPositions(1234.5, 9).flat(), LABEL_HEIGHT, MARGIN];
  for (const place of places) {
    expect(Math.fround(place)).toBe(place);
  }
});

test("on any viewport, no two icons overlap, and every one is on screen", () => {
  // Viewports from a phone's to a wide monitor's, and folders of up to
  // twice FOLDER_COLUMNS rows; the lists are picked to cross every rule
  // of the layout, the phone's width and the folder's narrow screen.
  const widths = [120, 200, 320, 375, 390, 499, 500, 768, 1024, 1366, 2560];
  const heights = [400, 667, 844, 1024, 1440];
  const overlap = (a: Rect, b: Rect) =>
    a.x < b.x + b.width &&
    b.x < a.x + a.width &&
    a.y < b.y + b.height &&
    b.y < a.y + a.height;
  for (const width of widths) {
    for (const height of heights) {
      const viewport: [number, number] = [width, height];
      const m = metrics(viewport);
      const why = `${width}×${height}`;
      for (const count of [1, 2, 5, 13]) {
        const home = Array.from({ length: count }, (_, place) =>
          homeTileRect(width, count, place, m),
        );
        for (const [index, tile] of home.entries()) {
          expect(tile.x, why).toBeGreaterThanOrEqual(0);
          // A tile wider than the screen still fits, if nothing else.
          if (m.tile <= width) {
            expect(tile.x + tile.width, why).toBeLessThanOrEqual(width);
          }
          for (const other of home.slice(index + 1)) {
            expect(overlap(tile, other), why).toBe(false);
          }
        }
      }
      for (const count of [1, 2, 3, 4, 6]) {
        const panel = folderPanel(viewport, count);
        const tiles = Array.from({ length: count }, (_, at) =>
          folderTileRect(viewport, count, at),
        );
        for (const [index, tile] of tiles.entries()) {
          expect(tile.x, why).toBeGreaterThanOrEqual(panel.x);
          expect(tile.y, why).toBeGreaterThanOrEqual(panel.y);
          expect(tile.x + tile.width, why).toBeLessThanOrEqual(
            panel.x + panel.width + 1e-3,
          );
          expect(tile.y + tile.height, why).toBeLessThanOrEqual(
            panel.y + panel.height + 1e-3,
          );
          for (const other of tiles.slice(index + 1)) {
            expect(overlap(tile, other), why).toBe(false);
          }
        }
      }
    }
  }
});
