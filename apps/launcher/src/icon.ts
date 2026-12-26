// The icon of an app or of a folder: a glass tile with the app's glyphs,
// or small tiles for the apps in the folder, and its name below.

import {
  type EventCx,
  HorizontalAlignment,
  type LayerId,
  Press,
  type Props,
  type Response,
  type SceneProxy,
  type Size,
  type WidgetPointer,
  type WidgetView,
  hex,
  rect,
  size,
} from "viewwire";
import {
  type GlassTile,
  ICON_OPACITY,
  SHINE_STAGGER_MS,
  glassTile,
} from "./glass.ts";
import { type Item, itemColor, itemName } from "./items.ts";
import { LABEL_HEIGHT, TILE_SIZE } from "./layout.ts";

const LABEL_COLOR = 0xc4cad4;
const LABEL_FONT_SIZE = 0.16 * TILE_SIZE;
const GLYPH_FONT_SIZE = 0.42 * TILE_SIZE;
/** The size of each of four glyphs on a tile, and the space around the
 * four. */
const QUAD_FONT_SIZE = 0.27 * TILE_SIZE;
const QUAD_INSET = 0.21 * TILE_SIZE;
/** The small tiles on a folder's icon: their size and the space between
 * them, two to a row, near the middle, where the glass bends them
 * least. */
const SMALL_TILE_SIZE = 0.26 * TILE_SIZE;
const SMALL_TILE_GAP = 0.08 * TILE_SIZE;
/** Opacity of a pressed icon, as a fraction of its usual opacity. */
export const PRESSED_OPACITY = 0.6;
/** What an icon sends when it is tapped. */
export type IconMsg =
  | { readonly kind: "open"; readonly id: string }
  | { readonly kind: "openFolder"; readonly name: string };

/** The layers of a face's glyphs, white, within a square the size of a
 * tile at the origin of the layer they are put in: one text, large, or
 * four, in two rows of two. */
function glyphLayers(ui: SceneProxy, face: readonly string[]): LayerId[] {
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
  if (face.length !== 4) {
    const whole = rect(0, 0, TILE_SIZE, TILE_SIZE);
    return [glyph(face[0] ?? "", GLYPH_FONT_SIZE, whole)];
  }
  const cell = (TILE_SIZE - 2 * QUAD_INSET) / 2;
  return face.map((text, index) => {
    const row = Math.floor(index / 2);
    const column = index % 2;
    const frame = rect(
      QUAD_INSET + column * cell,
      QUAD_INSET + row * cell,
      cell,
      cell,
    );
    return glyph(text, QUAD_FONT_SIZE, frame);
  });
}

/** The small tiles on a folder's icon, one for each app in the folder,
 * in its color, two to a row. */
function smallTiles(ui: SceneProxy, colors: readonly number[]): LayerId[] {
  const inset = (TILE_SIZE - 2 * SMALL_TILE_SIZE - SMALL_TILE_GAP) / 2;
  const pitch = SMALL_TILE_SIZE + SMALL_TILE_GAP;
  return colors.map((color, position) => {
    const row = Math.floor(position / 2);
    const column = position % 2;
    return ui.createLayer({
      frame: rect(
        inset + column * pitch,
        inset + row * pitch,
        SMALL_TILE_SIZE,
        SMALL_TILE_SIZE,
      ),
      backgroundColor: hex(color),
      cornerRadius: 0.225 * SMALL_TILE_SIZE,
      pointerTransparent: true,
    });
  });
}

/** The icon of an app or of a folder. It sends `open` or `openFolder`
 * when tapped. */
export class Icon implements WidgetView<IconMsg> {
  /** Made when the icon is mounted. */
  private layers: GlassTile | undefined;
  private readonly press = new Press();

  /**
   * The icon of `item`. `order` is its place among the icons shown with
   * it, which staggers the band of light that sweeps across them.
   */
  constructor(
    readonly item: Item,
    private readonly order: number,
  ) {}

  mount(ui: SceneProxy, layer: LayerId): void {
    const { item } = this;
    const content =
      item.kind === "app"
        ? glyphLayers(ui, item.app.face)
        : smallTiles(
            ui,
            item.apps.map((app) => app.color),
          );
    const delay = this.order * SHINE_STAGGER_MS;
    this.layers = glassTile(ui, itemColor(item), content, delay);
    const label = ui.createLayer({
      frame: rect(0, TILE_SIZE, TILE_SIZE, LABEL_HEIGHT),
      text: {
        content: itemName(item),
        font: { family: "sans-serif", size: LABEL_FONT_SIZE },
        horizontalAlignment: HorizontalAlignment.CENTER,
      },
      textColor: hex(LABEL_COLOR),
    });
    ui.setChildren(layer, [this.layers.tile, label]);
  }

  measure(): Size {
    return size(TILE_SIZE, TILE_SIZE + LABEL_HEIGHT);
  }

  pointer(cx: EventCx<IconMsg>, event: WidgetPointer): Response {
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

  makeWidget(): Icon {
    return new Icon(this.item, this.order);
  }

  /** An icon stands for the same item for as long as it is shown. */
  reconcileWidget(): void {}

  private get glass(): GlassTile {
    if (!this.layers) {
      throw new Error("the icon is not mounted");
    }
    return this.layers;
  }

  /** Shows the tile pressed or not. */
  private showPressed(ui: SceneProxy, pressed: boolean): void {
    const opacity = pressed ? PRESSED_OPACITY * ICON_OPACITY : ICON_OPACITY;
    ui.set(this.glass.tile, { opacity });
  }
}
