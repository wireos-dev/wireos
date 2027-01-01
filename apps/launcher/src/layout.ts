// Where things are on the home screen: its measures, and the places of
// the icons on it and in a folder's panel.
//
// The home screen keeps the proportions of iOS's: everything is sized
// relative to the icon, whose label is about a sixth of its height. On
// an iPhone an icon is 60 points in a column about 87 wide, with the
// screen's width spread evenly between the icons and the edges, about
// half an icon each; a row is about 1.6 icons high, label included.
// On a phone held upright the home screen has four icons to a row, as
// iOS's has, sized to fit the width; elsewhere as many icons of 88 as
// fit. `metrics` says which measures a viewport has.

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

/** The share `share` of `tile`, the size of a tile. */
function share(share: number, tile: number): number {
  return f(f(share) * tile);
}

/** The share `share` of the size of a tile on a wide screen. */
function ofTile(fraction: number): number {
  return share(fraction, TILE_SIZE);
}

/** The size of a tile on a wide screen, in logical pixels: picked near
 * the app icon of an iPad Pro, 83.5 points. */
export const TILE_SIZE = 88;

// The measures below are shares of a tile's size, on every screen. None
// was measured on iOS; each was picked to keep the proportions described
// at the top of this file.

/** The height of a label on a wide screen: a line of its font,
 * `LABEL_FONT_SHARE`, twice its size. */
const LABEL_SHARE = 0.32;
/** The radius of a tile's corners: about the 22.5% of iOS's and iPadOS's
 * app icons. */
const CORNER_SHARE = 0.225;
/** The space above the first row. */
const MARGIN_SHARE = 0.7;
/** The least gap between two columns and at the edges: about half an
 * icon, as on iOS. */
const COLUMN_GAP_SHARE = 0.45;
/** The gap under a label, which makes a row about 1.6 icons high with
 * the label. */
const ROW_GAP_SHARE = 0.3;
/** The space between the edge of a folder's panel and its icons. */
const FOLDER_PADDING_SHARE = 0.42;
/** The height of a folder's name above its panel: one line of its font,
 * `FOLDER_TITLE_FONT_SIZE` in `launcher.ts`, about twice its size. */
const FOLDER_TITLE_SHARE = 0.7;

export const LABEL_HEIGHT = ofTile(LABEL_SHARE);
/** About the proportion of a tablet's app icons. */
export const TILE_CORNER_RADIUS = ofTile(CORNER_SHARE);
/** Space above the first row. */
export const MARGIN = ofTile(MARGIN_SHARE);
/** The least space between two icons in a row, and between an icon and
 * the edge of the screen; the home screen spreads its columns wider to
 * fill its width. */
export const COLUMN_GAP = ofTile(COLUMN_GAP_SHARE);
/** Space between the bottom of a label and the icon below. */
export const ROW_GAP = ofTile(ROW_GAP_SHARE);
/** Space between the edge of a folder's panel and its icons. */
export const FOLDER_PADDING = ofTile(FOLDER_PADDING_SHARE);
/** At most this many icons in a row of a folder's panel, as in iPadOS's
 * open folder. */
export const FOLDER_COLUMNS = 3;
/** The height of a folder's name above its panel. */
export const FOLDER_TITLE_HEIGHT = ofTile(FOLDER_TITLE_SHARE);

/** A phone held upright is narrower than this, in logical pixels: the
 * widest iPhone, a Pro Max, is 440 points wide, and Android counts a
 * screen as a tablet's from 600 dp (its `sw600dp` qualifier); 500 is
 * picked between the two. */
export const PHONE_WIDTH = 500;
/** On a phone held upright, as on iOS's, four icons to a row. */
export const PHONE_COLUMNS = 4;
/** The size of a phone's icon as a share of the screen's width: four
 * icons and five gaps of half an icon, so 60 on a 390-wide iPhone, as
 * iOS draws it. */
const PHONE_TILE_SHARE = 1 / (PHONE_COLUMNS + (PHONE_COLUMNS + 1) / 2);
/** A phone's label is larger for its icon than a tablet's, as on iOS: a
 * font of 12 under an icon of 60. */
const PHONE_LABEL_FONT_SHARE = 0.2;
/** The height of a phone's label as a share of its icon: a line of that
 * font, 1.7 times its size, picked so that a row is about 1.6 icons
 * high with the gap below, as on iOS. */
const PHONE_LABEL_SHARE = 0.34;
/** The size of a label's font on a wide screen, as a share of its icon:
 * about a sixth, as iPadOS draws it. */
const LABEL_FONT_SHARE = 0.16;

/** The measures of the home screen's icons on one viewport. */
export interface Metrics {
  /** The size of a tile, which is square. */
  readonly tile: number;
  readonly labelHeight: number;
  readonly labelFontSize: number;
  readonly cornerRadius: number;
  /** Space above the first row. */
  readonly margin: number;
  /** The least space between two icons in a row, and between an icon
   * and the edge of the screen. */
  readonly columnGap: number;
  /** Space between the bottom of a label and the icon below. */
  readonly rowGap: number;
  readonly folderPadding: number;
  readonly folderTitleHeight: number;
  /** How many icons a row of the home screen has, or `undefined` for as
   * many as fit. */
  readonly columns: number | undefined;
}

/** The measures for a tile of `tile`, everything else in proportion. */
function metricsOf(
  tile: number,
  labelShare: number,
  labelFontShare: number,
  columns: number | undefined,
): Metrics {
  return {
    tile,
    labelHeight: share(labelShare, tile),
    labelFontSize: share(labelFontShare, tile),
    cornerRadius: share(CORNER_SHARE, tile),
    margin: share(MARGIN_SHARE, tile),
    columnGap: share(COLUMN_GAP_SHARE, tile),
    rowGap: share(ROW_GAP_SHARE, tile),
    folderPadding: share(FOLDER_PADDING_SHARE, tile),
    folderTitleHeight: share(FOLDER_TITLE_SHARE, tile),
    columns,
  };
}

/** The measures on a screen that is not a phone held upright: as many
 * columns of tiles of `TILE_SIZE` as fit. */
export const WIDE: Metrics = metricsOf(
  TILE_SIZE,
  LABEL_SHARE,
  LABEL_FONT_SHARE,
  undefined,
);

/** Whether a viewport is a phone's held upright: taller than wide, and
 * narrower than `PHONE_WIDTH`. The viewport is all the display says of
 * the screen that counts here: a window as narrow on a computer is laid
 * out as a phone is, which suits it as well. */
export function isPhonePortrait([width, height]: ViewportSize): boolean {
  return width < height && width < PHONE_WIDTH;
}

/** The measures of the home screen on `viewport`: on a phone held
 * upright, four icons to a row, as many as iOS has, each sized to fit
 * the width; elsewhere `WIDE`. */
export function metrics(viewport: ViewportSize): Metrics {
  if (!isPhonePortrait(viewport)) {
    return WIDE;
  }
  const tile = Math.min(f(f(viewport[0]) * f(PHONE_TILE_SHARE)), TILE_SIZE);
  return metricsOf(
    tile,
    PHONE_LABEL_SHARE,
    PHONE_LABEL_FONT_SHARE,
    PHONE_COLUMNS,
  );
}

/** From one column to the next, at the least. */
function columnPitch(m: Metrics): number {
  return f(m.tile + m.columnGap);
}

/** From one row to the next. */
function rowPitch(m: Metrics): number {
  return f(f(m.tile + m.labelHeight) + m.rowGap);
}

/** How many columns of icons fit in `available` logical pixels. */
function columnsIn(available: number, m: Metrics): number {
  const space = Math.max(available, 0);
  return Math.floor(f(f(space + m.columnGap) / columnPitch(m)));
}

/** The top-left corners of `count` icons on a screen `width` wide, with
 * the measures `m`. As on iOS's home screen, icons fill rows from the
 * top left, in `m.columns` columns or else as many as fit at least
 * `m.columnGap` apart and from the edges, and the width left is spread
 * evenly between the icons and the edges. */
export function gridPositions(
  width: number,
  count: number,
  m: Metrics = WIDE,
): [x: number, y: number][] {
  const columns =
    m.columns ?? Math.max(columnsIn(f(width - f(2 * m.columnGap)), m), 1);
  const icons = f(columns * m.tile);
  const gap = Math.max(f(f(width - icons) / (columns + 1)), 0);
  const pitch = f(m.tile + gap);
  const row = rowPitch(m);
  return Array.from({ length: count }, (_, index) => {
    const line = Math.floor(index / columns);
    const column = index % columns;
    return [f(gap + f(column * pitch)), f(m.margin + f(line * row))];
  });
}

/** Where the tile of icon number `place` of `count` is on the home
 * screen, in a viewport `width` wide, with the measures `m`. */
export function homeTileRect(
  width: number,
  count: number,
  place: number,
  m: Metrics = WIDE,
): Rect {
  const [x, y] = gridPositions(width, count, m)[place] ?? [0, m.margin];
  return rect(x, y, m.tile, m.tile);
}

/** How many icons the panel of a folder of `count` apps has in a row, in
 * a viewport `width` wide: up to `FOLDER_COLUMNS`, fewer on a narrow
 * screen. */
export function folderColumns(
  width: number,
  count: number,
  m: Metrics = WIDE,
): number {
  const most = Math.max(Math.min(FOLDER_COLUMNS, count), 1);
  const fit = columnsIn(f(width - f(2 * m.folderPadding)), m);
  return Math.min(Math.max(fit, 1), most);
}

/** The panel of a folder of `count` apps, in the middle of the
 * viewport. */
export function folderPanel(viewport: ViewportSize, count: number): Rect {
  const [width, height] = viewport;
  const m = metrics(viewport);
  const columns = folderColumns(width, count, m);
  const rows = Math.max(Math.ceil(count / columns), 1);
  const padding = f(2 * m.folderPadding);
  const panelWidth = f(
    f(padding + f(columns * m.tile)) + f((columns - 1) * m.columnGap),
  );
  const panelHeight = f(
    f(padding + f(rows * f(m.tile + m.labelHeight))) + f((rows - 1) * m.rowGap),
  );
  return rect(
    Math.max(f(f(width - panelWidth) / 2), 0),
    Math.max(f(f(height - panelHeight) / 2), m.folderTitleHeight),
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
  const m = metrics(viewport);
  const panel = folderPanel(viewport, count);
  const columns = folderColumns(viewport[0], count, m);
  const row = Math.floor(position / columns);
  const column = position % columns;
  return rect(
    f(f(panel.x + m.folderPadding) + f(column * columnPitch(m))),
    f(f(panel.y + m.folderPadding) + f(row * rowPitch(m))),
    m.tile,
    m.tile,
  );
}

/** The transform that shrinks a layer with frame `from` onto `to`. */
export function fit(from: Rect, to: Rect): Transform {
  // Displays reject infinite scales, so an empty frame is treated as
  // one logical pixel wide and high.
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

/** The height of the home screen's field and the space under it, at the
 * bottom of the screen, which the system UI draws over the home screen:
 * `HOME_PROMPT_HEIGHT` of the launcher service's `service/mod.rs`. */
export const HOME_FIELD_STRIP = 96;
/** The widest the field's pill is, and the least space at its sides:
 * `PILL_MAX_WIDTH` and `PILL_MARGIN` of the system UI's `prompt.ts`. */
const PILL_MAX_WIDTH = 640;
const PILL_MARGIN = 24;
/** The space between the link to WireOS's source and the edges of the
 * screen, and the field's strip: picked to sit in the corner as the
 * icons' column gap sits at the edge, a little less. */
export const SOURCE_LINK_MARGIN = 16;
/** Narrower than this, the home screen shows no link to WireOS's source,
 * and the Settings app's About has it: a phone's width, `PHONE_WIDTH`,
 * where the field's pill spans the screen and the owner asked for the
 * link to move to About rather than crowd the corner. */
export const SOURCE_LINK_LEAST_WIDTH = PHONE_WIDTH;

/** Whether the home screen shows the link to WireOS's source on
 * `viewport`. */
export function showsSourceLink([width]: ViewportSize): boolean {
  return width >= SOURCE_LINK_LEAST_WIDTH;
}

/** The top-left corner of the link to WireOS's source, `size` large, on
 * `viewport`: at the bottom right, beside the system UI's field where
 * there is room for it there, as on a computer's wide screen, and else
 * right above the field's strip. */
export function sourceLinkPosition(
  [width, height]: ViewportSize,
  [linkWidth, linkHeight]: readonly [number, number],
): [number, number] {
  const pill = Math.min(width - 2 * PILL_MARGIN, PILL_MAX_WIDTH);
  const beside = (width - pill) / 2;
  const x = f(width - SOURCE_LINK_MARGIN - linkWidth);
  if (beside >= linkWidth + 2 * SOURCE_LINK_MARGIN) {
    return [x, f(height - SOURCE_LINK_MARGIN - linkHeight)];
  }
  return [x, f(height - HOME_FIELD_STRIP - linkHeight)];
}
