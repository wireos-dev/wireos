// Where things are on the home screen: its measures, and the places of
// the icons on it and in a folder's panel.
//
// The home screen keeps the proportions of iOS's: everything is sized
// relative to the icon, whose label is about a sixth of its height. On
// an iPhone an icon is 60 points in a column about 87 wide, with the
// screen's width spread evenly between the icons and the edges, about
// half an icon each; a row is about 1.6 icons high, label included.

import { type Rect, type Transform, type ViewportSize, rect } from "viewwire";

/**
 * Rounds to the nearest 32-bit float, which is what the protocol
 * carries. Every step of the arithmetic here is rounded so, as the
 * launcher in Rust computed it: a label whose middle falls between two
 * device pixels is drawn on one or the other by the last bit of where
 * its icon is, and a place worked out in 64 bits and rounded once is
 * not always the same.
 */
const f = Math.fround;

/** The share `share` of the size of a tile. */
function ofTile(share: number): number {
  return f(f(share) * TILE_SIZE);
}

export const TILE_SIZE = 88;
export const LABEL_HEIGHT = ofTile(0.32);
/** About the proportion of a tablet's app icons. */
export const TILE_CORNER_RADIUS = ofTile(0.225);
/** Space above the first row. */
export const MARGIN = ofTile(0.7);
/** The least space between two icons in a row, and between an icon and
 * the edge of the screen; the home screen spreads its columns wider to
 * fill its width. */
export const COLUMN_GAP = ofTile(0.45);
/** Space between the bottom of a label and the icon below. */
export const ROW_GAP = ofTile(0.3);
/** Space between the edge of a folder's panel and its icons. */
export const FOLDER_PADDING = ofTile(0.42);
/** At most this many icons in a row of a folder's panel. */
export const FOLDER_COLUMNS = 3;
/** The height of a folder's name above its panel. */
export const FOLDER_TITLE_HEIGHT = ofTile(0.7);

/** From one column to the next, and from one row to the next. */
const COLUMN_PITCH = f(TILE_SIZE + COLUMN_GAP);
const ROW_PITCH = f(f(TILE_SIZE + LABEL_HEIGHT) + ROW_GAP);

/** How many columns of icons fit in `available` logical pixels. */
function columnsIn(available: number): number {
  const space = Math.max(available, 0);
  return Math.floor(f(f(space + COLUMN_GAP) / COLUMN_PITCH));
}

/** The top-left corners of `count` icons on a screen `width` wide. As on
 * iOS's home screen, icons fill rows from the top left, in as many
 * columns as fit at least `COLUMN_GAP` apart and from the edges, and
 * the width left is spread evenly between the icons and the edges. */
export function gridPositions(
  width: number,
  count: number,
): [x: number, y: number][] {
  const columns = Math.max(columnsIn(f(width - f(2 * COLUMN_GAP))), 1);
  const icons = f(columns * TILE_SIZE);
  const gap = Math.max(f(f(width - icons) / (columns + 1)), 0);
  const pitch = f(TILE_SIZE + gap);
  return Array.from({ length: count }, (_, index) => {
    const row = Math.floor(index / columns);
    const column = index % columns;
    return [f(gap + f(column * pitch)), f(MARGIN + f(row * ROW_PITCH))];
  });
}

/** Where the tile of icon number `place` of `count` is on the home
 * screen, in a viewport `width` wide. */
export function homeTileRect(
  width: number,
  count: number,
  place: number,
): Rect {
  const [x, y] = gridPositions(width, count)[place] ?? [0, MARGIN];
  return rect(x, y, TILE_SIZE, TILE_SIZE);
}

/** How many icons the panel of a folder of `count` apps has in a row, in
 * a viewport `width` wide: up to `FOLDER_COLUMNS`, fewer on a narrow
 * screen. */
export function folderColumns(width: number, count: number): number {
  const most = Math.max(Math.min(FOLDER_COLUMNS, count), 1);
  const fit = columnsIn(f(width - f(2 * FOLDER_PADDING)));
  return Math.min(Math.max(fit, 1), most);
}

/** The panel of a folder of `count` apps, in the middle of the
 * viewport. */
export function folderPanel(
  [width, height]: ViewportSize,
  count: number,
): Rect {
  const columns = folderColumns(width, count);
  const rows = Math.max(Math.ceil(count / columns), 1);
  const padding = f(2 * FOLDER_PADDING);
  const panelWidth = f(
    f(padding + f(columns * TILE_SIZE)) + f((columns - 1) * COLUMN_GAP),
  );
  const panelHeight = f(
    f(padding + f(rows * f(TILE_SIZE + LABEL_HEIGHT))) +
      f((rows - 1) * ROW_GAP),
  );
  return rect(
    Math.max(f(f(width - panelWidth) / 2), 0),
    Math.max(f(f(height - panelHeight) / 2), FOLDER_TITLE_HEIGHT),
    panelWidth,
    panelHeight,
  );
}

/** Where the tile of icon number `position` of a folder of `count` apps
 * is in a viewport, while the folder is open. */
export function folderTileRect(
  viewport: ViewportSize,
  count: number,
  position: number,
): Rect {
  const panel = folderPanel(viewport, count);
  const columns = folderColumns(viewport[0], count);
  const row = Math.floor(position / columns);
  const column = position % columns;
  return rect(
    f(f(panel.x + FOLDER_PADDING) + f(column * COLUMN_PITCH)),
    f(f(panel.y + FOLDER_PADDING) + f(row * ROW_PITCH)),
    TILE_SIZE,
    TILE_SIZE,
  );
}

/** The transform that shrinks a layer with frame `from` onto `to`. */
export function fit(from: Rect, to: Rect): Transform {
  // Displays reject infinite scales, so an empty frame is treated as
  // tiny.
  const width = Math.max(from.width, 1);
  const height = Math.max(from.height, 1);
  return {
    scale: [f(to.width / width), f(to.height / height)],
    translate: [
      f(f(to.x + f(to.width / 2)) - f(from.x + f(width / 2))),
      f(f(to.y + f(to.height / 2)) - f(from.y + f(height / 2))),
      0,
    ],
  };
}

/** The home screen, filling a viewport, scaled by `scale` about the
 * center of `tile`. */
export function homeTransform(
  [width, height]: ViewportSize,
  tile: Rect,
  scale: number,
): Transform {
  return {
    scale: [scale, scale],
    anchor: [
      f(f(tile.x + f(tile.width / 2)) / Math.max(width, 1)),
      f(f(tile.y + f(tile.height / 2)) / Math.max(height, 1)),
    ],
  };
}
