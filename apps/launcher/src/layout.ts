// Where things are on the home screen: its measures, and the places of
// the icons on it.
//
// The home screen keeps a tablet's proportions: everything is sized
// relative to the icon, whose label is about a sixth of its height, and
// icons are about two thirds of an icon apart.

import { type Rect, rect } from "viewwire";

export const TILE_SIZE = 88;
export const LABEL_HEIGHT = 0.32 * TILE_SIZE;
/** About the proportion of a tablet's app icons. */
export const TILE_CORNER_RADIUS = 0.225 * TILE_SIZE;
/** Space left of the grid and above the first row. */
export const MARGIN = 0.7 * TILE_SIZE;
export const COLUMN_GAP = 0.65 * TILE_SIZE;
/** Space between the bottom of a label and the icon below. */
export const ROW_GAP = 0.4 * TILE_SIZE;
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
