// A card: a widget that lays its two faces over each other and says
// when it is tapped. `face.ts` makes the faces.
//
// The full face is what a maximized card shows, and the summary face
// what a minimized one shows. Both are there all the time, and one of
// them is transparent: the card is the same widget maximized and
// minimized, and only its transform and the opacity of its faces
// change, which the display animates.
//
// A minimized card turns toward the user and grows a little under a
// pointer, and shrinks back while it is pressed. These are looks, which
// the display shows by itself, without a round trip to the app.

import {
  type Borrowed,
  Constraints,
  type EventCx,
  type LayerId,
  type LayoutCx,
  Look,
  Press,
  type Rect,
  type Response,
  type SceneProxy,
  type Size,
  type Transform,
  type Transition,
  WidgetMut,
  type WidgetPointer,
  type WidgetView,
  easing,
  size,
} from "viewwire";

/** How long the display takes to show and to end a look: picked by eye,
 * slower than a menu's row, for a card that moves. */
const LOOK_IN: Transition = { durationMs: 160, easing: easing.EASE_OUT };
const LOOK_OUT: Transition = { durationMs: 260, easing: easing.EASE_OUT };
/** Opacity of a pressed card, as a fraction of its own: picked to be
 * seen without hiding the card. */
export const PRESSED_OPACITY = 0.85;

/** What a card sends when it is tapped while minimized. */
export interface CardMsg {
  readonly kind: "maximize";
  readonly id: string;
}

/** The transforms of a minimized card under a pointer and pressed. */
export interface Poses {
  readonly hover: Transform;
  readonly pressed: Transform;
}

function sameJson(a: unknown, b: unknown): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

/**
 * A card. Its children are its full face, which it gives its own size,
 * its summary face, which it gives the size `summary`, and its input
 * field, which it puts at `field`, below itself. Minimized, it has
 * `poses` and sends `maximize` when tapped; maximized, it has none and
 * sends nothing.
 */
export class Card implements WidgetView<CardMsg> {
  private readonly press = new Press();

  constructor(
    readonly id: string,
    readonly summary: Size,
    readonly field: Rect,
    readonly poses: Poses | undefined,
  ) {}

  mount(ui: SceneProxy, layer: LayerId): void {
    setLooks(ui, layer, this.poses);
  }

  measure(cx: LayoutCx, constraints: Constraints): Size {
    const [full, summary, field] = cx.children;
    if (full !== undefined) {
      cx.measure(full, Constraints.tight(constraints.max));
    }
    if (summary !== undefined) {
      cx.measure(summary, Constraints.tight(this.summary));
    }
    if (field !== undefined) {
      const { width, height } = this.field;
      cx.measure(field, Constraints.tight(size(width, height)));
    }
    return constraints.max;
  }

  place(cx: LayoutCx): void {
    const [full, summary, field] = cx.children;
    for (const face of [full, summary]) {
      if (face !== undefined) {
        cx.place(face, 0, 0);
      }
    }
    if (field !== undefined) {
      cx.place(field, this.field.x, this.field.y);
    }
  }

  pointer(cx: EventCx<CardMsg>, event: WidgetPointer): Response {
    if (this.poses === undefined && !this.press.isPressed) {
      return "ignored";
    }
    const change = this.press.pointer(event);
    if (change?.kind === "pressed") {
      return "capture";
    }
    if (change?.kind === "released") {
      if (change.tapped && this.poses !== undefined) {
        cx.send({ kind: "maximize", id: this.id });
      }
      return "handled";
    }
    return this.press.isPressed ? "handled" : "ignored";
  }

  edit(borrowed: Borrowed<Card>): CardMut {
    return new CardMut(borrowed);
  }

  makeWidget(): Card {
    return new Card(this.id, this.summary, this.field, this.poses);
  }

  reconcileWidget(_previous: Card, widget: CardMut): void {
    widget.setPlaces(this.summary, this.field);
    widget.setPoses(this.poses);
  }
}

/** Gives a card's layer the looks of `poses`, or none. */
function setLooks(ui: SceneProxy, layer: LayerId, poses: Poses | undefined) {
  if (poses === undefined) {
    ui.setLooks(layer, undefined, undefined);
    return;
  }
  const hover = new Look({ transform: poses.hover }, LOOK_IN, LOOK_OUT);
  const pressed = new Look(
    { transform: poses.pressed, opacity: PRESSED_OPACITY },
    LOOK_IN,
    LOOK_OUT,
  );
  ui.setLooks(layer, hover, pressed);
}

/** A card borrowed from its tree, to change it. */
export class CardMut extends WidgetMut<Card> {
  setPlaces(summary: Size, field: Rect): void {
    const { widget } = this;
    if (!sameJson([widget.summary, widget.field], [summary, field])) {
      this.state.summary = summary;
      this.state.field = field;
      this.requestLayout();
    }
  }

  setPoses(poses: Poses | undefined): void {
    if (!sameJson(this.widget.poses, poses)) {
      this.state.poses = poses;
      setLooks(this.ui, this.layer, poses);
    }
  }
}
