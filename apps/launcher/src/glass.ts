// The glass over each icon: the library's gloss, a tile's size, a little
// translucent, with its band of light crossing the icons one after
// another.
//
// A lens magnifies the icon's face, a gradient lights the dome and
// darkens its rim, and every half minute a band of light sweeps across
// it, from one icon to the next, at the moments when every band of
// ViewWire's sweeps, the rainbow through the system UI's field
// included, which follows the icons'. The display runs all of it; the
// app sends nothing while it plays.

import { Gloss, type LayerId, type SceneProxy, hex } from "viewwire";
import { type Metrics, WIDE } from "./layout.ts";

/** Opacity of an icon, glass and all, so that the photo behind it shows
 * through a little, as through glass: picked for that. */
export const ICON_OPACITY = 0.8;
/** How much later the band of light crosses each next icon: picked so
 * that the band is seen to travel along a row. The system UI's
 * FIELD_SHINE_DELAY_MS counts on it. */
export const SHINE_STAGGER_MS = 80;

/**
 * An icon's tile under glass in `color`, with the layers of `content` on
 * its face, whose band of light sweeps across `delayMs` after every
 * band's moment, sized by `m`.
 */
export function glassTile(
  ui: SceneProxy,
  color: number,
  content: readonly LayerId[],
  delayMs: number,
  m: Metrics = WIDE,
): Gloss {
  const options = {
    color: hex(color),
    cornerRadius: m.cornerRadius,
    shineDelayMs: delayMs,
  };
  const gloss = new Gloss(ui, options, [m.tile, m.tile]);
  ui.setChildren(gloss.face, content);
  ui.set(gloss.tile, { opacity: ICON_OPACITY });
  return gloss;
}
