// Where things are on the orchestrator's screen: the stage, which the
// maximized card fills, and the column at the left, where the minimized
// cards are.
//
// Every card is laid out once, with the stage as its frame. A minimized
// card is that same card under a transform: scaled down, moved to its
// slot in the column, and rotated about the vertical axis. So a card
// that is maximized or minimized changes its transform only, which the
// display animates.

import {
  type Rect,
  type Size,
  type Transform,
  type ViewportSize,
  rect,
  size,
} from "viewwire";

/**
 * Rounds to the nearest 32-bit float, which is what the protocol
 * carries, so that every place here is a number the display gets as it
 * is.
 */
const f = Math.fround;

// The measures here are in logical pixels. Each was picked by eye for
// the demo, after macOS's Stage Manager, which nothing was measured of,
// unless a comment says where it comes from.

/** Space between the stage and the edges of the viewport. */
export const MARGIN = 16;
/** The height of the input field below a card, and the space between
 * the two. */
export const FIELD_HEIGHT = 40;
export const FIELD_GAP = 8;
/** Space between two minimized cards, one above the other. */
export const SLOT_GAP = 12;
/** Space left and right of a minimized card in the column. */
export const COLUMN_INSET = 14;
/** How much of the height of its slot a minimized card takes. The rest
 * is for its near edge, which the perspective draws larger. */
export const SLOT_FILL = 0.9;
/** A minimized card is at most this wide, however large the viewport. */
export const MAX_MINIMIZED_WIDTH = 200;
/** A viewport narrower than this is narrow: a phone in portrait. */
export const NARROW_BELOW = 560;
/** In a narrow viewport: the width of the column, in which only a strip
 * of each minimized card shows, the rest lying under the stage; and the
 * space left of the minimized cards and right of the stage. */
export const STRIP_WIDTH = 52;
export const NARROW_INSET = 8;

/** The perspective distance for the cards, as a multiple of the width
 * of a minimized card, so that minimized cards of every size are
 * foreshortened alike. The eye is in front of the middle of the column,
 * so that the width of the viewport does not change them either. */
export const PERSPECTIVE_WIDTHS = 6.5;
/** How far a minimized card is rotated about the vertical axis, in
 * degrees: its right edge recedes. */
export const MINIMIZED_ANGLE = 36;
/** A minimized card under a pointer turns toward the user, to this
 * angle, and grows by this factor. */
export const HOVER_ANGLE = 14;
export const HOVER_GROWTH = 1.06;
/** A pressed one stays turned and shrinks back a little. */
export const PRESSED_GROWTH = 1.02;

/** The geometry of the screen for one viewport. */
export interface Desk {
  /** The viewport. */
  readonly viewport: ViewportSize;
  /** Whether the viewport is narrow. */
  readonly narrow: boolean;
  /** The frame of every card: where the maximized card is. With the
   * card's input field below it, it is as high as the column. */
  readonly stage: Rect;
  /** A card's input field, in the card's coordinates: below it, and as
   * wide. */
  readonly field: Rect;
  /** The height of the column, in which the slots are. */
  readonly columnHeight: number;
  /** How much smaller a minimized card is than the stage. */
  readonly scale: number;
  /** The size of a minimized card before it is rotated. */
  readonly minimized: Size;
  /** The width of the column, from the left edge of the viewport to the
   * stage. */
  readonly columnWidth: number;
  /** The x of the centers of the minimized cards, and of the eye. */
  readonly columnCenter: number;
  /** The perspective distance for the cards. */
  readonly perspective: number;
  /** How many minimized cards the column holds. */
  readonly slots: number;
}

/** The geometry of a viewport whose column holds `slots` minimized
 * cards. */
export function desk(viewport: ViewportSize, slots: number): Desk {
  const [width, height] = viewport;
  const count = Math.max(slots, 1);
  const columnHeight = Math.max(height - 2 * MARGIN, 1);
  // A card and its input field together are as high as the column.
  const stageHeight = Math.max(columnHeight - FIELD_GAP - FIELD_HEIGHT, 1);
  // A minimized card is as high as its slot at most.
  const slotHeight = (columnHeight - (count - 1) * SLOT_GAP) / count;
  const byHeight = (SLOT_FILL * Math.max(slotHeight, 1)) / stageHeight;
  const narrow = width < NARROW_BELOW;
  if (narrow) {
    const stageWidth = Math.max(width - STRIP_WIDTH - NARROW_INSET, 1);
    const scale = Math.min(byHeight, MAX_MINIMIZED_WIDTH / stageWidth);
    const minimizedWidth = scale * stageWidth;
    return {
      viewport,
      narrow,
      stage: rect(STRIP_WIDTH, MARGIN, f(stageWidth), f(stageHeight)),
      field: fieldBelow(stageWidth, stageHeight),
      columnHeight: f(columnHeight),
      scale: f(scale),
      minimized: size(f(minimizedWidth), f(scale * stageHeight)),
      columnWidth: STRIP_WIDTH,
      columnCenter: f(NARROW_INSET + minimizedWidth / 2),
      perspective: f(PERSPECTIVE_WIDTHS * minimizedWidth),
      slots,
    };
  }
  // The stage takes what the column leaves, and the column is as wide
  // as a minimized card, which is the stage scaled down: with `rest`
  // for the two together, minimized = scale * (rest - minimized).
  const rest = Math.max(width - 2 * COLUMN_INSET - MARGIN, 1);
  const widest = Math.min(MAX_MINIMIZED_WIDTH, rest / 2);
  const scale = Math.min(byHeight, widest / (rest - widest));
  const minimizedWidth = (scale * rest) / (1 + scale);
  const columnWidth = minimizedWidth + 2 * COLUMN_INSET;
  return {
    viewport,
    narrow,
    stage: rect(
      f(columnWidth),
      MARGIN,
      f(rest - minimizedWidth),
      f(stageHeight),
    ),
    field: fieldBelow(rest - minimizedWidth, stageHeight),
    columnHeight: f(columnHeight),
    scale: f(scale),
    minimized: size(f(minimizedWidth), f(scale * stageHeight)),
    columnWidth: f(columnWidth),
    columnCenter: f(columnWidth / 2),
    perspective: f(PERSPECTIVE_WIDTHS * minimizedWidth),
    slots,
  };
}

/** The input field of a card `width` by `height`, in the card's
 * coordinates. */
function fieldBelow(width: number, height: number): Rect {
  return rect(0, f(height + FIELD_GAP), f(width), FIELD_HEIGHT);
}

/** The center of slot number `slot` of the column, from the top: where
 * the center of the minimized card in it is. */
export function slotCenter(desk: Desk, slot: number): [x: number, y: number] {
  const count = Math.max(desk.slots, 1);
  const pitch = (desk.columnHeight + SLOT_GAP) / count;
  const slotHeight = pitch - SLOT_GAP;
  return [desk.columnCenter, f(MARGIN + slotHeight / 2 + slot * pitch)];
}

/** How a minimized card is shown: at rest, under a pointer, or
 * pressed. */
export type Pose = "rest" | "hover" | "pressed";

/** The transform that takes a card from the stage to slot number `slot`
 * of the column, in `pose`. */
export function minimizedTransform(
  desk: Desk,
  slot: number,
  pose: Pose = "rest",
): Required<Transform> {
  const { stage } = desk;
  const [x, y] = slotCenter(desk, slot);
  const growth =
    pose === "hover" ? HOVER_GROWTH : pose === "pressed" ? PRESSED_GROWTH : 1;
  const scale = f(desk.scale * growth);
  return {
    translate: [
      f(x - (stage.x + stage.width / 2)),
      f(y - (stage.y + stage.height / 2)),
      0,
    ],
    rotateX: 0,
    rotateY: pose === "rest" ? MINIMIZED_ANGLE : HOVER_ANGLE,
    rotateZ: 0,
    scale: [scale, scale],
    anchor: [0.5, 0.5],
  };
}

/** Where a minimized card in slot number `slot` is on the screen before
 * it is rotated: the rectangle its transform scales the stage onto. */
export function minimizedRect(desk: Desk, slot: number): Rect {
  const [x, y] = slotCenter(desk, slot);
  const { width, height } = desk.minimized;
  return rect(f(x - width / 2), f(y - height / 2), width, height);
}
