// The preview of a choice, drawn: an app gives each choice of a setting
// a small drawing as data, rectangles and lines of text in fractions of
// a frame of 4:3 (docs/unified-settings.md), and this turns any such
// drawing into widgets. Nothing here knows what the drawing is of.
//
// And the box that a card of a choice is tapped in.

import {
  type Borrowed,
  type Constraints,
  type EventCx,
  type LayoutCx,
  Press,
  type Response,
  type Size,
  Stack,
  type View,
  WidgetMut,
  type WidgetPointer,
  type WidgetView,
  hex,
} from "viewwire";
import { views } from "viewwire/jsx";
import type { Preview, PreviewElement } from "wireos";

const { Label, Stack: StackView } = views<unknown>();

/** A preview's height for its width: 4:3, the frame that WireOS's
 * design decision 33 gives a preview. */
const PREVIEW_ASPECT = 3 / 4;

/** `#rrggbb` as a color; the system checked its form. */
function color(text: string) {
  return hex(Number.parseInt(text.slice(1), 16));
}

/** One element of a drawing in a frame `width` by `height`, placed by
 * the padding of a stack the size of the frame. Edges are rounded to
 * whole logical pixels, which every renderer draws alike. */
function drawn<Msg>(
  element: PreviewElement,
  width: number,
  height: number,
): View<Msg> {
  const [x, y] = "rect" in element ? element.rect : element.at;
  const left = Math.round(x * width);
  const top = Math.round(y * height);
  const content =
    "rect" in element ? (
      <StackView
        sizing={{
          width: Math.round((x + element.rect[2]) * width) - left,
          height: Math.round((y + element.rect[3]) * height) - top,
        }}
        style={{ backgroundColor: color(element.color) }}
      />
    ) : (
      <Label
        font={{
          size: Math.max(element.size * height, 1),
          family: element.font ?? "sans-serif",
        }}
        color={color(element.color)}
        // To the frame's right edge: a label's own width is an estimate,
        // narrower than some fonts draw, and would clip the text.
        sizing={{ width: width - left, height: "fit" }}
      >
        {element.text}
      </Label>
    );
  return (
    <StackView
      sizing={{ width, height }}
      padding={{ left, top, right: 0, bottom: 0 }}
      horizontal="start"
      vertical="start"
      style={{ pointerTransparent: true }}
    >
      {content}
    </StackView>
  );
}

/** The drawing `preview` in a frame `width` wide, of 4:3 to the nearest
 * logical pixel, with corners
 * rounded by `radius`; what reaches out of the frame is clipped. */
export function previewView<Msg>(
  preview: Preview,
  width: number,
  radius: number,
): View<Msg> {
  const height = Math.round(width * PREVIEW_ASPECT);
  return (
    <StackView
      sizing={{ width, height }}
      style={{
        clipsChildren: true,
        cornerRadius: radius,
        backgroundColor: hex(0xffffff),
      }}
    >
      {preview.map((element) => drawn<Msg>(element, width, height))}
    </StackView>
  );
}

/**
 * Lays its children out as a stack does, from its top left corner, and
 * sends `onTap` when tapped: pressed with one pointer and released over
 * it.
 */
export class Tap<Msg> implements WidgetView<Msg> {
  readonly stack = new Stack({ horizontal: "start", vertical: "start" });
  onTap: Msg;
  private readonly press = new Press();

  constructor(onTap: Msg) {
    this.onTap = onTap;
  }

  measure(cx: LayoutCx, constraints: Constraints): Size {
    return this.stack.measure(cx, constraints);
  }

  place(cx: LayoutCx, size: Size): void {
    this.stack.place(cx, size);
  }

  pointer(cx: EventCx<Msg>, event: WidgetPointer): Response {
    const change = this.press.pointer(event);
    if (change?.kind === "pressed") {
      return "capture";
    }
    if (change?.kind === "released" && change.tapped) {
      cx.send(this.onTap);
    }
    return change || this.press.isPressed ? "handled" : "ignored";
  }

  edit(borrowed: Borrowed<Tap<Msg>>): TapMut<Msg> {
    return new TapMut(borrowed);
  }

  makeWidget(): Tap<Msg> {
    return new Tap(this.onTap);
  }

  reconcileWidget(_previous: Tap<Msg>, widget: TapMut<Msg>): void {
    widget.follow(this);
  }
}

/** A tap box borrowed from its tree, to change it. */
export class TapMut<Msg> extends WidgetMut<Tap<Msg>> {
  /** Takes what `view` sends. */
  follow(view: Tap<Msg>): void {
    this.state.onTap = view.onTap;
  }
}
