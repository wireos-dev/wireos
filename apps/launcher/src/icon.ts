// The icon of an app or of a folder: a glass tile with the app's glyphs,
// or small copies of the icons of the apps in the folder, and its name
// below.
//
// An icon that the pointer enters swells by a tenth and wobbles back
// like jelly, a timeline of keyframes that the display plays. Only a
// pointer over an icon lights its glass, a hovering mouse or a dragging
// finger, since the protocol reports both as movement: the light comes
// in from the pointer's side of the icon's center, at an angle that
// grows with the pointer's distance from it, and the dome's highlight
// moves to where a dome would reflect it. The display reports the
// pointer's movement and the app answers, so this lags by a round trip;
// the highlight glides toward each new place to hide the steps.

import {
  type EventCx,
  GLOSS_FOLLOW,
  type Gloss,
  HorizontalAlignment,
  Keyframes,
  type LayerId,
  Press,
  type Props,
  type Response,
  type SceneProxy,
  type Size,
  type WidgetPointer,
  type WidgetView,
  easing,
  hex,
  radialGradient,
  rect,
  rgba,
  size,
} from "viewwire";
import { ICON_OPACITY, SHINE_STAGGER_MS, glassTile } from "./glass.ts";
import type { AppInfo } from "wireos";
import { type Item, appColor, itemColor, itemName } from "./items.ts";
import { type Metrics, WIDE } from "./layout.ts";

/** White, as iOS and macOS draw the names under the icons on a
 * wallpaper, which reads on the photo's blue sky as a light gray
 * would not. */
const LABEL_COLOR = 0xffffff;
/** The soft dark shadow under a label, which keeps white text legible
 * on the bright parts of the photo, the snow and the haze near the
 * horizon, as iOS's and macOS's labels are shadowed. The protocol has no
 * shadow for text, only for a layer's frame, and draws that outside the
 * frame alone, so it is a radial gradient behind the text instead: black
 * at `LABEL_HALO_ALPHA` in the middle, clear at the label's edges, over
 * `LABEL_HALO_WIDTH` of the label's width, centered, and its whole
 * height. A blurred copy of the glyphs would hug them closer; this
 * reads as the same soft shadow at the size of a label. Picked by eye
 * on the photo. */
const LABEL_HALO_ALPHA = 0.26;
const LABEL_HALO_WIDTH = 0.85;
/** The measures of a tile's face, as fractions of the tile's size, the
 * same as the launcher service draws the copy of an icon with
 * (`icon_copy.rs`): the size of one glyph, and the size of each of four
 * glyphs and the space around the four. All three were picked for
 * the look, so that the glyphs fill the middle of the tile. */
const GLYPH_FONT_SIZE = 0.42;
const QUAD_FONT_SIZE = 0.27;
const QUAD_INSET = 0.21;
/** The glyphs of a face of three, each as its center and its font's
 * size, in fractions of a tile's size: one large, low on the left, and
 * two small at the right, as of gears that mesh, placed by eye. The
 * launcher service draws the copy of an icon with the same. */
export const TRIO: readonly (readonly [number, number, number])[] = [
  [0.42, 0.56, 0.6],
  [0.71, 0.33, 0.32],
  [0.72, 0.73, 0.26],
];
/** The small tiles on a folder's icon: their size and the space between
 * them, as fractions of the tile's size, two to a row, near the middle,
 * where the glass bends them least; picked so that four fit with room
 * around them, as on iOS's folder icon. */
const SMALL_TILE_SIZE = 0.26;
const SMALL_TILE_GAP = 0.08;
/** Opacity of a pressed icon, as a fraction of its usual opacity:
 * picked to be seen under a finger. */
export const PRESSED_OPACITY = 0.6;
/** How long the highlight takes to glide to the pointer's latest
 * position: about the time between two reports, so that it keeps moving
 * between them. */
export const HOVER_FOLLOW_MS = GLOSS_FOLLOW.durationMs;
/** How long an icon wobbles when the mouse enters it, and the scales it
 * passes through on the way back to its size: twice back and forth,
 * less each time. Picked for the feel: long enough to be seen, short
 * enough to be over before the pointer leaves. */
export const JELLY_MS = 700;
export const JELLY_KEYFRAMES: readonly (readonly [number, number])[] = [
  [0.18, 1.1],
  [0.42, 0.95],
  [0.66, 1.05],
  [0.85, 0.98],
];

/** Opacity of the icon of an app that cannot be started, its name
 * included, as a fraction of its usual opacity: picked so that it reads
 * as out of use, as a disabled control does, and can still be read. */
export const UNAVAILABLE_OPACITY = 0.5;

/** What an icon sends when it is tapped. */
export type IconMsg =
  | { readonly kind: "open"; readonly id: string }
  | { readonly kind: "openFolder"; readonly name: string };

/** The layers of a face's glyphs, white, within a square the size of a
 * tile, `tile`, at the origin of the layer they are put in: one text,
 * large, or four, in two rows of two, or three. */
function glyphLayers(
  ui: SceneProxy,
  face: readonly string[],
  tile: number,
): LayerId[] {
  const glyph = (content: string, fontSize: number, frame: Props["frame"]) =>
    ui.createLayer({
      frame,
      text: {
        content,
        font: { family: "sans-serif", size: fontSize, weight: 700 },
        horizontalAlignment: HorizontalAlignment.CENTER,
      },
      textColor: hex(0xffffff),
      pointerTransparent: true,
    });
  if (face.length === 3) {
    return face.map((content, index) => {
      // `TRIO` has three entries, so the fallback, the middle with no
      // size, never applies.
      const [x, y, font] = TRIO[index] ?? [0.5, 0.5, 0];
      // A square twice the font's size, centered on the glyph's center,
      // which the text is centered in.
      const side = 2 * font * tile;
      const frame = rect(x * tile - side / 2, y * tile - side / 2, side, side);
      return glyph(content, font * tile, frame);
    });
  }
  if (face.length !== 4) {
    const whole = rect(0, 0, tile, tile);
    return [glyph(face[0] ?? "", GLYPH_FONT_SIZE * tile, whole)];
  }
  const inset = QUAD_INSET * tile;
  const cell = (tile - 2 * inset) / 2;
  return face.map((text, index) => {
    const row = Math.floor(index / 2);
    const column = index % 2;
    const frame = rect(inset + column * cell, inset + row * cell, cell, cell);
    return glyph(text, QUAD_FONT_SIZE * tile, frame);
  });
}

/** How much smaller a small tile is than an app's own. */
export const SMALL_TILE_SCALE = SMALL_TILE_SIZE;

/**
 * The small tiles on a folder's icon, one for each app in the folder, two
 * to a row: each is the app's tile, in its color and with its glyphs,
 * laid out at full size and scaled down as one by its transform, so that
 * it looks like the icon it stands for, as NeXTSTEP drew a window's
 * miniature from its backing store. The display draws the text at the
 * size it ends up on screen, so it stays sharp.
 */
function smallTiles(
  ui: SceneProxy,
  apps: readonly AppInfo[],
  m: Metrics,
): LayerId[] {
  const size = m.tile;
  const small = SMALL_TILE_SIZE * size;
  const gap = SMALL_TILE_GAP * size;
  const inset = (size - 2 * small - gap) / 2;
  const pitch = small + gap;
  return apps.map((app, position) => {
    const row = Math.floor(position / 2);
    const column = position % 2;
    const tile = ui.createLayer({
      frame: rect(inset + column * pitch, inset + row * pitch, size, size),
      transform: {
        scale: [SMALL_TILE_SCALE, SMALL_TILE_SCALE],
        anchor: [0, 0],
      },
      backgroundColor: hex(appColor(app)),
      cornerRadius: m.cornerRadius,
      pointerTransparent: true,
    });
    ui.setChildren(tile, glyphLayers(ui, app.face, size));
    return tile;
  });
}

/** The icon of an app or of a folder. It sends `open` or `openFolder`
 * when tapped, and lights up and wobbles under the pointer. */
export class Icon implements WidgetView<IconMsg> {
  /** Made when the icon is mounted. */
  private layers: Gloss | undefined;
  private readonly press = new Press();
  /** Whether the pointer is over the tile, lighting it. */
  private hovered = false;

  /**
   * The icon of `item`, with the measures `metrics`. `order` is its
   * place among the icons shown with it, which staggers the band of
   * light that sweeps across them.
   */
  constructor(
    readonly item: Item,
    private readonly order: number,
    readonly metrics: Metrics = WIDE,
  ) {}

  mount(ui: SceneProxy, layer: LayerId): void {
    const { item, metrics: m } = this;
    const content =
      item.kind === "app"
        ? glyphLayers(ui, item.app.face, m.tile)
        : smallTiles(ui, item.apps, m);
    const delay = this.order * SHINE_STAGGER_MS;
    this.layers = glassTile(ui, itemColor(item), content, delay, m);
    ui.set(this.layers.tile, { opacity: this.opacity });
    const label = ui.createLayer({
      frame: rect(0, m.tile, m.tile, m.labelHeight),
      text: {
        content: itemName(item),
        font: { family: "sans-serif", size: m.labelFontSize },
        horizontalAlignment: HorizontalAlignment.CENTER,
      },
      textColor: hex(LABEL_COLOR),
      opacity: this.unavailable ? UNAVAILABLE_OPACITY : 1,
    });
    const haloWidth = LABEL_HALO_WIDTH * m.tile;
    const halo = ui.createLayer({
      frame: rect((m.tile - haloWidth) / 2, m.tile, haloWidth, m.labelHeight),
      backgroundGradient: radialGradient(
        [0.5, 0.5],
        [0.5, 0.5],
        [0, rgba(0, 0, 0, LABEL_HALO_ALPHA)],
        [1, rgba(0, 0, 0, 0)],
      ),
      opacity: this.unavailable ? UNAVAILABLE_OPACITY : 1,
      pointerTransparent: true,
    });
    ui.setChildren(layer, [this.layers.tile, halo, label]);
  }

  measure(): Size {
    const { tile, labelHeight } = this.metrics;
    return size(tile, tile + labelHeight);
  }

  pointer(cx: EventCx<IconMsg>, event: WidgetPointer): Response {
    if (event.phase === "move") {
      // A hovering mouse or a dragging finger lights the glass.
      this.hoverAt(cx.ui, event.x, event.y);
      return "handled";
    }
    const change = this.press.pointer(event);
    if (change?.kind === "pressed") {
      this.showPressed(cx.ui, true);
      return "capture";
    }
    if (change?.kind === "released") {
      this.showPressed(cx.ui, false);
      if (change.tapped) {
        const { item } = this;
        cx.send(
          item.kind === "app"
            ? { kind: "open", id: item.app.id }
            : { kind: "openFolder", name: item.name },
        );
      }
      return "handled";
    }
    return "ignored";
  }

  hover(cx: EventCx<IconMsg>, inside: boolean): void {
    if (!inside) {
      this.unhover(cx.ui);
    }
  }

  makeWidget(): Icon {
    return new Icon(this.item, this.order, this.metrics);
  }

  /** An icon stands for the same item for as long as it is shown. */
  reconcileWidget(): void {}

  /** Whether the icon is of an app that cannot be started. */
  private get unavailable(): boolean {
    const { item } = this;
    return item.kind === "app" && item.app.unavailable !== undefined;
  }

  /** The tile's opacity when it is not pressed. */
  private get opacity(): number {
    return this.unavailable ? UNAVAILABLE_OPACITY * ICON_OPACITY : ICON_OPACITY;
  }

  private get glass(): Gloss {
    if (!this.layers) {
      throw new Error("the icon is not mounted");
    }
    return this.layers;
  }

  /** Shows the tile pressed or not. */
  private showPressed(ui: SceneProxy, pressed: boolean): void {
    const opacity = pressed ? PRESSED_OPACITY * this.opacity : this.opacity;
    ui.set(this.glass.tile, { opacity });
  }

  /** Lights the tile from a pointer at (`x`, `y`) in the icon's
   * coordinates if it is over the tile, swelling it as the pointer
   * enters; otherwise lets it settle. */
  private hoverAt(ui: SceneProxy, x: number, y: number): void {
    const { tile } = this.metrics;
    const within = (at: number) => at >= 0 && at < tile;
    if (!within(x) || !within(y)) {
      this.unhover(ui);
      return;
    }
    if (!this.hovered) {
      this.wobble(ui);
    }
    this.glass.lightFrom(ui, x / tile, y / tile);
    this.hovered = true;
  }

  /** Swells the tile and lets it wobble back to its size. */
  private wobble(ui: SceneProxy): void {
    const scale = (s: number): Props => ({ transform: { scale: [s, s] } });
    const keyframes = JELLY_KEYFRAMES.reduce(
      (frames, [offset, s]) => frames.at(offset, scale(s)),
      new Keyframes(),
    ).easeEach(easing.EASE_IN_OUT);
    ui.animateThrough(this.glass.tile, {}, keyframes, scale(1), {
      durationMs: JELLY_MS,
      easing: easing.LINEAR,
    });
  }

  /** Lets the tile settle back, if the pointer lit it. */
  private unhover(ui: SceneProxy): void {
    if (this.hovered) {
      this.hovered = false;
      this.glass.rest(ui);
    }
  }
}
