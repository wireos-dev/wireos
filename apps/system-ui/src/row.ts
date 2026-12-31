// A row of a menu: a widget that lays its one child over its whole
// frame and sends a message when it is tapped. The display shows the
// row lit while a pointer is on it, and darker while it is pressed, by
// itself, without a round trip to the app.

import {
  type Borrowed,
  type Color,
  Constraints,
  type EventCx,
  type LayerId,
  type LayoutCx,
  Look,
  Press,
  type Response,
  type SceneProxy,
  type Size,
  type Transition,
  WidgetMut,
  type WidgetPointer,
  type WidgetView,
  easing,
  size,
} from "viewwire";

/** How high a row is, in logical pixels: picked near the rows of
 * macOS's menus, 22 points, with room for a finger. */
export const ROW_HEIGHT = 32;
/** How fast a row lights up under the pointer and fades back: picked so
 * that the light follows the pointer at once and leaves gently. */
const LOOK_IN: Transition = { durationMs: 80, easing: easing.EASE_OUT };
const LOOK_OUT: Transition = { durationMs: 160, easing: easing.EASE_OUT };

/** The background of a row under a pointer, and pressed. */
export interface RowLooks {
  readonly hover: Color;
  readonly pressed: Color;
}

/**
 * A row as wide as it is given and `ROW_HEIGHT` high. With a `message`
 * it is tapped, and lights up under a pointer; without one, as for an
 * item that cannot be picked, it does neither.
 */
export class MenuRow<Msg> implements WidgetView<Msg> {
  private readonly press = new Press();

  constructor(
    readonly message: Msg | undefined,
    readonly looks: RowLooks,
  ) {}

  mount(ui: SceneProxy, layer: LayerId): void {
    setLooks(ui, layer, this.message === undefined ? undefined : this.looks);
  }

  measure(cx: LayoutCx, constraints: Constraints): Size {
    const width = constraints.max.width;
    const height = Math.min(ROW_HEIGHT, constraints.max.height);
    for (const child of cx.children) {
      cx.measure(child, Constraints.tight(size(width, height)));
    }
    return size(width, height);
  }

  place(cx: LayoutCx): void {
    for (const child of cx.children) {
      cx.place(child, 0, 0);
    }
  }

  pointer(cx: EventCx<Msg>, event: WidgetPointer): Response {
    if (this.message === undefined && !this.press.isPressed) {
      return "ignored";
    }
    const change = this.press.pointer(event);
    if (change?.kind === "pressed") {
      return "capture";
    }
    if (change?.kind === "released") {
      if (change.tapped && this.message !== undefined) {
        cx.send(this.message);
      }
      return "handled";
    }
    return this.press.isPressed ? "handled" : "ignored";
  }

  edit(borrowed: Borrowed<MenuRow<Msg>>): MenuRowMut<Msg> {
    return new MenuRowMut(borrowed);
  }

  makeWidget(): MenuRow<Msg> {
    return new MenuRow(this.message, this.looks);
  }

  reconcileWidget(_previous: MenuRow<Msg>, widget: MenuRowMut<Msg>): void {
    widget.setMessage(this.message, this.looks);
  }
}

function setLooks(ui: SceneProxy, layer: LayerId, looks: RowLooks | undefined) {
  if (looks === undefined) {
    ui.setLooks(layer, undefined, undefined);
    return;
  }
  const hover = new Look({ backgroundColor: looks.hover }, LOOK_IN, LOOK_OUT);
  const pressed = new Look(
    { backgroundColor: looks.pressed },
    LOOK_IN,
    LOOK_OUT,
  );
  ui.setLooks(layer, hover, pressed);
}

/** A row borrowed from its tree, to change it. */
export class MenuRowMut<Msg> extends WidgetMut<MenuRow<Msg>> {
  setMessage(message: Msg | undefined, looks: RowLooks): void {
    const { widget } = this;
    const same =
      JSON.stringify([widget.message, widget.looks]) ===
      JSON.stringify([message, looks]);
    if (!same) {
      this.state.message = message;
      this.state.looks = looks;
      setLooks(this.ui, this.layer, message === undefined ? undefined : looks);
    }
  }
}
