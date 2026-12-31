// The orchestrator: a home screen of cards, each of its own color.
//
// One card is maximized, on the stage, which takes most of the screen.
// The others are minimized, in a column at the left, each rotated about
// the vertical axis so that its right edge recedes, as the windows at
// the side are in macOS's Stage Manager; the design goes back to Sun's
// Project Looking Glass. Tapping a minimized card maximizes it, and the
// card that was maximized takes its slot in the column.
//
// It is a demo of a UI design. The cards show fake data, the input
// field below each is a placeholder that takes no input, and the
// orchestrator opens no app: it has no system channel.
//
// The cards are keyed and are the same widgets wherever they are, so a
// card that is swapped changes its transform and the opacity of its
// two faces, each with its own corners and shadow, and the display
// animates all of it: the orchestrator sends the new values once, and nothing while the
// animation plays.

import {
  type App,
  type Borrowed,
  Constraints,
  IDENTITY,
  Keyed,
  type LayoutCx,
  type Rect,
  type Size,
  Sizing,
  Stack,
  type Style,
  type Transition,
  type View,
  type ViewportSize,
  WidgetMut,
  type WidgetView,
  element,
  hex,
  linearGradient,
  rgba,
  shadow,
  size,
  unreachable,
} from "viewwire";
import { Card, type CardMsg } from "./card.ts";
import { CARDS, type CardData, cardOf } from "./cards.ts";
import { fieldView, fullFace, summaryFace } from "./face.ts";
import { type Desk, desk, minimizedTransform } from "./layout.ts";

/** What the orchestrator's widgets send it. */
export type Msg = CardMsg;

// The measures and times here, in logical pixels and milliseconds, were
// picked by eye for the demo; nothing was measured for them.

/** The background: the near black of the launcher service's bar,
 * `BAR_COLOR`. */
export const BACKGROUND_COLOR = 0x0d1015;
/** The color at the top left of the background, which grows darker
 * toward `BACKGROUND_COLOR` at the bottom right. */
const BACKGROUND_TOP_COLOR = 0x1c2233;
/** The corner radius of the maximized card, and of a minimized one as
 * it shows on the screen. */
export const STAGE_RADIUS = 20;
export const MINIMIZED_RADIUS = 12;
/** How long a card takes to swap. It starts at once and
 * settles gently. */
export const MOVE: Transition = {
  durationMs: 560,
  easing: { x1: 0.3, y1: 0, x2: 0.2, y2: 1 },
};
/** The summary face fades in over the full face as a card arrives in
 * the column, and the full face goes once it is covered. */
const FADE_IN: Transition = { durationMs: 240, delayMs: 220 };
const HIDE: Transition = { durationMs: 40, delayMs: 480 };
/** The summary face fades out as a card leaves the column, and shows
 * the full face under it, which is opaque at once. It is gone while
 * the card is still small: its text over the full face's, on a card
 * that has grown, is two texts to read at once. */
const FADE_OUT: Transition = { durationMs: 120 };
const SHADOW_COLOR = rgba(0, 0, 0, 0.5);
/** How much of its card's color an input field has, over the
 * background. */
const FIELD_TINT = 0.3;
const STAGE_SHADOW = shadow(SHADOW_COLOR, 0, 18, 48);
/** The shadow of a minimized card as it shows on the screen: its offset
 * down and its blur, smaller than the stage's for a smaller card. */
const MINIMIZED_SHADOW_Y = 6;
const MINIMIZED_SHADOW_BLUR = 16;
/**
 * How much the summary face is magnified on a minimized card, beyond
 * undoing the card's scale. A text that is rotated about the vertical
 * axis is narrower on the screen than it was rasterized, and the
 * display then draws it from a mipmap, which blurs it, and which its
 * two renderers make differently. Laid out this much smaller, the text
 * is never drawn smaller than it was rasterized: 1 / cos of the angle,
 * and a little more for the edge that recedes.
 */
export const SUMMARY_MAGNIFICATION = 1.3;

/**
 * Lays every card over the stage. It is as wide as twice the distance
 * to the middle of the column, so that the eye of its perspective is in
 * front of the minimized cards; the cards reach beyond its frame.
 */
export class Cards implements WidgetView<never> {
  constructor(readonly stage: Rect) {}

  measure(cx: LayoutCx, constraints: Constraints): Size {
    const { width, height } = this.stage;
    for (const card of cx.children) {
      cx.measure(card, Constraints.tight(size(width, height)));
    }
    return constraints.max;
  }

  place(cx: LayoutCx): void {
    for (const card of cx.children) {
      cx.place(card, this.stage.x, this.stage.y);
    }
  }

  edit(borrowed: Borrowed<Cards>): CardsMut {
    return new CardsMut(borrowed);
  }

  makeWidget(): Cards {
    return new Cards(this.stage);
  }

  reconcileWidget(_previous: Cards, widget: CardsMut): void {
    widget.setStage(this.stage);
  }
}

/** The cards' layout borrowed from its tree, to change it. */
export class CardsMut extends WidgetMut<Cards> {
  setStage(stage: Rect): void {
    const old = this.widget.stage;
    const same =
      old.x === stage.x &&
      old.y === stage.y &&
      old.width === stage.width &&
      old.height === stage.height;
    if (!same) {
      this.state.stage = stage;
      this.requestLayout();
    }
  }
}

/** The home screen, as a view of which card is maximized and which
 * card is in which slot of the column. */
export class Orchestrator implements App<Msg> {
  private viewport: ViewportSize = [0, 0];
  /** The ID of the maximized card. */
  private stage = CARDS[0]?.id ?? "";
  /** The IDs of the minimized cards, from the top of the column. */
  private column = CARDS.slice(1).map((card) => card.id);
  /** Whether the viewport changed since the last message: cards then go
   * to their new places at once. */
  private resized = true;

  /** The ID of the maximized card. */
  get maximized(): string {
    return this.stage;
  }

  /** The IDs of the minimized cards, from the top of the column. */
  get minimized(): readonly string[] {
    return this.column;
  }

  viewportChanged(viewport: ViewportSize): void {
    this.viewport = viewport;
    this.resized = true;
  }

  update(message: Msg): void {
    this.resized = false;
    switch (message.kind) {
      case "maximize": {
        // The two cards swap.
        const slot = this.column.indexOf(message.id);
        if (slot >= 0) {
          this.column = this.column.with(slot, this.stage);
          this.stage = message.id;
        }
        break;
      }
      default:
        unreachable(message.kind);
    }
  }

  /** The card of `data`: in slot number `slot` of the column, or on the
   * stage if `slot` is undefined. */
  private card(
    data: CardData,
    geometry: Desk,
    slot: number | undefined,
  ): View<Msg> {
    const { stage, scale, minimized } = geometry;
    const small = slot !== undefined;
    const still = this.resized;
    const [top, bottom] = data.colors;
    const surface: Style = {
      backgroundColor: hex(bottom),
      backgroundGradient: linearGradient(
        [0, 0],
        [1, 1],
        [0, hex(top)],
        [1, hex(bottom)],
      ),
    };
    // The summary face is over the full face, and one of the two is
    // always opaque, so that nothing shows through a card on its way.
    const full = element(new Stack(), {
      sizing: Sizing.FILL,
      style: {
        ...surface,
        cornerRadius: STAGE_RADIUS,
        shadow: STAGE_SHADOW,
        opacity: small ? 0 : 1,
      },
      animate: small && !still ? HIDE : undefined,
      children: fullFace(data, size(stage.width, stage.height)),
    });
    // The summary face is laid out smaller than it shows on the screen,
    // and scaled up by that and by as much as the minimized card is
    // scaled down, so that its text, its corners, and its shadow are
    // drawn at their own size.
    const magnify = SUMMARY_MAGNIFICATION;
    const summary = element(new Stack(), {
      sizing: Sizing.FILL,
      style: {
        ...surface,
        cornerRadius: MINIMIZED_RADIUS / magnify,
        shadow: shadow(
          SHADOW_COLOR,
          0,
          MINIMIZED_SHADOW_Y / magnify,
          MINIMIZED_SHADOW_BLUR / magnify,
        ),
        opacity: small ? 1 : 0,
        transform: {
          scale: [magnify / scale, magnify / scale],
          anchor: [0, 0],
        },
      },
      animate: still ? undefined : small ? FADE_IN : FADE_OUT,
      children: summaryFace(data, minimized, magnify),
    });
    const laidOut = size(minimized.width / magnify, minimized.height / magnify);
    // The input field belongs to its card, and comes and goes with the
    // full face: a minimized card has no room for it.
    const { red, green, blue } = hex(top);
    const field = element(new Stack(), {
      sizing: Sizing.FILL,
      style: {
        backgroundColor: rgba(red, green, blue, FIELD_TINT),
        cornerRadius: geometry.field.height / 2,
        opacity: small ? 0 : 1,
        pointerTransparent: true,
      },
      animate: still ? undefined : small ? FADE_OUT : FADE_IN,
      children: fieldView(data),
    });
    const poses = small
      ? {
          hover: minimizedTransform(geometry, slot, "hover"),
          pressed: minimizedTransform(geometry, slot, "pressed"),
        }
      : undefined;
    return element(new Card(data.id, laidOut, geometry.field, poses), {
      style: {
        transform: small ? minimizedTransform(geometry, slot) : IDENTITY,
      },
      animate: still ? undefined : MOVE,
      children: [full, summary, field],
    });
  }

  view(): View<Msg> {
    const geometry = desk(this.viewport, this.column.length);
    // Layers are drawn in tree order: the maximized card is last, over
    // the column, and over the card that leaves the stage.
    const order = [...this.column, this.stage];
    const cards = new Keyed<Msg>(
      order.map((id, index) => {
        const data = cardOf(id);
        const slot = index < this.column.length ? index : undefined;
        return [id, this.card(data, geometry, slot)];
      }),
    );
    const layout: View<Msg> = element(new Cards(geometry.stage), {
      sizing: { width: 2 * geometry.columnCenter, height: "fill" },
      style: { childPerspective: geometry.perspective },
      children: cards,
    });
    return element(new Stack({ horizontal: "start" }), {
      style: {
        backgroundColor: hex(BACKGROUND_COLOR),
        backgroundGradient: linearGradient(
          [0, 0],
          [1, 1],
          [0, hex(BACKGROUND_TOP_COLOR)],
          [1, hex(BACKGROUND_COLOR)],
        ),
      },
      children: layout,
    });
  }
}
