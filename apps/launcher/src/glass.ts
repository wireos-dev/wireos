// The glass over each icon: its tile of layers, the band of light that
// sweeps across it, and where a dome reflects the pointer's light.
//
// A lens magnifies the icon's face, a gradient lights the dome and
// darkens its rim, and every half minute a band of light sweeps across
// it, from one icon to the next. The display runs all of it; the app
// sends nothing while it plays.

import {
  BlendMode,
  type Color,
  type Gradient,
  type LayerId,
  type Props,
  type SceneProxy,
  brighter,
  easing,
  hex,
  lens,
  linearGradient,
  radialGradient,
  rect,
  rgba,
} from "viewwire";
import { TILE_CORNER_RADIUS, TILE_SIZE } from "./layout.ts";

/** How much the glass magnifies the middle of an icon: 1 / (1 -
 * strength). */
export const LENS_STRENGTH = 0.2;
/** Opacity of an icon, glass and all, so that the glowing particles
 * behind it show through a little. */
export const ICON_OPACITY = 0.8;
/** How often the band of light sweeps across each icon. */
export const SHINE_PERIOD_MS = 30_000;
/** How long the band takes to cross an icon. */
const SHINE_SWEEP_MS = 350;
/** How much later the band crosses each next icon. */
export const SHINE_STAGGER_MS = 80;
/** Where the band's center starts and ends crossing an icon, in
 * fractions of its width: just outside it on either side. */
const SHINE_ENTER = -0.3;
const SHINE_EXIT = 1.3;
/** How bright the band's middle is, as a multiple of SDR white, for HDR
 * screens; others show it as white. */
const SHINE_INTENSITY = 2.5;
/** How high above the icon the pointer's light is, in icon sizes: the
 * lower, the lower the angle its light comes in at near the edges, and
 * the further out the highlight moves. */
const HOVER_LIGHT_HEIGHT = 0.25;
/** Where the dome's highlight is when nothing hovers, in fractions of
 * the icon's size. */
export const DOME_LIGHT: readonly [number, number] = [0.35, 0.25];
/** How much further from the center than the highlight, on the other
 * side, the light that the dome focuses gathers. */
const CAUSTIC_REACH = 1.4;

type Point = readonly [x: number, y: number];

/**
 * Where a glass dome over the icon reflects the pointer's light toward
 * the display, in fractions of the icon's size, with the pointer at
 * (`u`, `v`).
 *
 * The light shines from `HOVER_LIGHT_HEIGHT` above the pointer, so its
 * direction from the icon's center leans toward the pointer, the more
 * the further the pointer is from the center. The display looks straight
 * down, so the highlight is where the dome's normal is halfway between
 * the light and the display; on a dome as wide as the icon, that point
 * lies the half vector's sideways part times the radius from the
 * center.
 */
export function reflection(u: number, v: number): [number, number] {
  const light = normalize([u - 0.5, v - 0.5, HOVER_LIGHT_HEIGHT]);
  const half = normalize([light[0], light[1], light[2] + 1]);
  return [0.5 + 0.5 * half[0], 0.5 + 0.5 * half[1]];
}

function normalize([x, y, z]: readonly [number, number, number]) {
  const length = Math.hypot(x, y, z);
  return [x / length, y / length, z / length] as const;
}

/** The layers of an icon's tile that change after it is made. */
export interface GlassTile {
  /** The tile itself. */
  readonly tile: LayerId;
  /** The dome's reflection of the light, which follows a hovering
   * pointer. */
  readonly dome: LayerId;
  /** The light the dome focuses on the far side, which moves with it. */
  readonly caustic: LayerId;
}

/**
 * An icon's tile in `color`, with the layers of `content` on it: its
 * face under a lens, the edge that glass reflects more of, the light the
 * dome focuses on the far side, the dome's reflection of the light, and
 * the band of light, which sweeps across `delayMs` after the first
 * icon's.
 */
export function glassTile(
  ui: SceneProxy,
  color: number,
  content: readonly LayerId[],
  delayMs: number,
): GlassTile {
  const whole: Props = {
    frame: rect(0, 0, TILE_SIZE, TILE_SIZE),
    cornerRadius: TILE_CORNER_RADIUS,
  };
  const face = ui.createLayer({
    ...whole,
    backgroundColor: hex(color),
    subtreeEffect: lens(LENS_STRENGTH),
  });
  ui.setChildren(face, content);
  const rim = ui.createLayer({ ...whole, backgroundGradient: rimGradient() });
  const caustic = ui.createLayer({
    ...whole,
    backgroundGradient: causticGradient(DOME_LIGHT, hex(color), false),
    blendMode: BlendMode.ADD,
  });
  const dome = ui.createLayer({
    ...whole,
    backgroundGradient: domeGradient(DOME_LIGHT, false),
  });
  const shine = ui.createLayer({
    ...whole,
    backgroundGradient: shineGradient(SHINE_ENTER),
    blendMode: BlendMode.ADD,
  });
  // The band moves on at the same speed long after it has left the icon,
  // so that it crosses the icon once per period.
  const travel =
    ((SHINE_EXIT - SHINE_ENTER) * SHINE_PERIOD_MS) / SHINE_SWEEP_MS;
  ui.animate(
    shine,
    { backgroundGradient: shineGradient(SHINE_ENTER + travel) },
    {
      durationMs: SHINE_PERIOD_MS,
      easing: easing.LINEAR,
      delayMs,
      plays: "forever",
    },
  );
  const tile = ui.createLayer({ ...whole, opacity: ICON_OPACITY });
  ui.setChildren(tile, [face, rim, caustic, dome, shine]);
  return { tile, dome, caustic };
}

/**
 * The glass dome's reflection of the light: a small, sharp highlight at
 * `light`, in fractions of the icon's size, with a faint halo, and a
 * darker far rim. Only under the pointer's light, if `lit`, is there a
 * highlight, brighter than white on HDR screens. A broad, soft highlight
 * would look like plastic; glass reflects the light source itself.
 */
export function domeGradient(light: Point, lit: boolean): Gradient {
  const [alpha, intensity, halo] = lit ? [0.9, 2.4, 0.12] : [0, 1, 0];
  const core = brighter(rgba(1, 1, 1, alpha), intensity);
  return radialGradient(
    light,
    [0.95, 0.95],
    [0, core],
    [0.03, core],
    [0.1, rgba(1, 1, 1, halo)],
    [0.5, rgba(1, 1, 1, 0)],
    [0.75, rgba(0, 0, 0, 0)],
    [1, rgba(0, 0, 0, 0.3)],
  );
}

/** The light a dome focuses: a glow in the icon's own `color`,
 * lightened, on the far side of the center from the highlight at
 * `highlight`, near the rim, only under the pointer's light, if `lit`.
 * Drawn additively. */
export function causticGradient(
  highlight: Point,
  color: Color,
  lit: boolean,
): Gradient {
  const [alpha, intensity] = lit ? [0.27, 1.5] : [0, 1];
  const toward = (h: number) =>
    Math.min(Math.max(0.5 + (0.5 - h) * CAUSTIC_REACH, 0.1), 0.9);
  const light = (c: number) => ((c + 1) / 2) * intensity;
  const glow = (alpha: number) =>
    rgba(light(color.red), light(color.green), light(color.blue), alpha);
  return radialGradient(
    [toward(highlight[0]), toward(highlight[1])],
    [0.45, 0.45],
    [0, glow(alpha)],
    [1, glow(0)],
  );
}

/** Glass reflects more light where it is seen at a low angle, so the
 * dome's edge is lighter than its middle. */
function rimGradient(): Gradient {
  // Corners are furthest from the center, at a radius of 1.
  return radialGradient(
    [0.5, 0.5],
    [0.71, 0.71],
    [0, rgba(1, 1, 1, 0)],
    [0.6, rgba(1, 1, 1, 0)],
    [0.72, rgba(1, 1, 1, 0.12)],
    [1, rgba(1, 1, 1, 0.3)],
  );
}

/** A diagonal band of light centered `center` across the icon, in
 * fractions of its width. */
function shineGradient(center: number): Gradient {
  const clear = rgba(1, 1, 1, 0);
  return linearGradient(
    [center - 0.25, 0.375],
    [center + 0.25, 0.625],
    [0, clear],
    [0.35, clear],
    [0.5, brighter(rgba(1, 1, 1, 0.4), SHINE_INTENSITY)],
    [0.65, clear],
    [1, clear],
  );
}
