// Where things are on the home screen: its measures, and the places of
// the icons on it and in a folder's panel.
//
// The home screen keeps a tablet's proportions: everything is sized
// relative to the icon, whose label is about a sixth of its height, and
// icons are about two thirds of an icon apart.

import { type Rect, type Transform, type ViewportSize, rect } from "viewwire";

export const TILE_SIZE = 88;
export const LABEL_HEIGHT = 0.32 * TILE_SIZE;
/** About the proportion of a tablet's app icons. */
export const TILE_CORNER_RADIUS = 0.225 * TILE_SIZE;
/** Space left of the grid and above the first row. */
export const MARGIN = 0.7 * TILE_SIZE;
export const COLUMN_GAP = 0.65 * TILE_SIZE;
/** Space between the bottom of a label and the icon below. */
export const ROW_GAP = 0.4 * TILE_SIZE;
/** Space between the edge of a folder's panel and its icons. */
export const FOLDER_PADDING = 0.42 * TILE_SIZE;
/** At most this many icons in a row of a folder's panel. */
export const FOLDER_COLUMNS = 3;
/** The height of a folder's name above its panel. */
export const FOLDER_TITLE_HEIGHT = 0.7 * TILE_SIZE;

/** How many columns of icons fit in `available` logical pixels. */
function columnsIn(available: number): number {
  const space = Math.max(available, 0);
  return Math.floor((space + COLUMN_GAP) / (TILE_SIZE + COLUMN_GAP));
}

/** The top-left corners of `count` icons on a screen `width` wide. As on
 * a tablet's home screen, icons fill rows from the top left at fixed
 * spacing; a wider screen fits more columns rather than spreading them
 * apart. */
export function gridPositions(
  width: number,
  count: number,
): [x: number, y: number][] {
  const columns = Math.max(columnsIn(width - 2 * MARGIN), 1);
  return Array.from({ length: count }, (_, index) => {
    const row = Math.floor(index / columns);
    const column = index % columns;
    return [
      MARGIN + column * (TILE_SIZE + COLUMN_GAP),
      MARGIN + row * (TILE_SIZE + LABEL_HEIGHT + ROW_GAP),
    ];
  });
}

/** Where the tile of icon number `place` of `count` is on the home
 * screen, in a viewport `width` wide. */
export function homeTileRect(
  width: number,
  count: number,
  place: number,
): Rect {
  const [x, y] = gridPositions(width, count)[place] ?? [MARGIN, MARGIN];
  return rect(x, y, TILE_SIZE, TILE_SIZE);
}

/** How many icons the panel of a folder of `count` apps has in a row, in
 * a viewport `width` wide: up to `FOLDER_COLUMNS`, fewer on a narrow
 * screen. */
export function folderColumns(width: number, count: number): number {
  const most = Math.max(Math.min(FOLDER_COLUMNS, count), 1);
  return Math.min(Math.max(columnsIn(width - 2 * FOLDER_PADDING), 1), most);
}

/** The panel of a folder of `count` apps, in the middle of the
 * viewport. */
export function folderPanel(
  [width, height]: ViewportSize,
  count: number,
): Rect {
  const columns = folderColumns(width, count);
  const rows = Math.max(Math.ceil(count / columns), 1);
  const panelWidth =
    2 * FOLDER_PADDING + columns * TILE_SIZE + (columns - 1) * COLUMN_GAP;
  const panelHeight =
    2 * FOLDER_PADDING +
    rows * (TILE_SIZE + LABEL_HEIGHT) +
    (rows - 1) * ROW_GAP;
  return rect(
    Math.max((width - panelWidth) / 2, 0),
    Math.max((height - panelHeight) / 2, FOLDER_TITLE_HEIGHT),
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
    panel.x + FOLDER_PADDING + column * (TILE_SIZE + COLUMN_GAP),
    panel.y + FOLDER_PADDING + row * (TILE_SIZE + LABEL_HEIGHT + ROW_GAP),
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
    scale: [to.width / width, to.height / height],
    translate: [
      to.x + to.width / 2 - (from.x + width / 2),
      to.y + to.height / 2 - (from.y + height / 2),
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
      (tile.x + tile.width / 2) / Math.max(width, 1),
      (tile.y + tile.height / 2) / Math.max(height, 1),
    ],
  };
}
