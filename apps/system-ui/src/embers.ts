// Embers: small glows that rise out of a prompt field while the AI agent
// works on it, under an app or on the home screen, and stop when the work
// ends or fails (the field shows them only in the state "working").
//
// The home screen once had glowing particles drifting behind its icons
// all the time, made for a photo of the night sky. They were moved here,
// and shown only while something happens, so that a still home screen is
// still and the glow says that the agent is at work.
//
// Each ember is one layer, a radial gradient blended additively, as
// light is, which starts in the middle of the field and rises above it,
// drifting a little to one side, shrinking, and fading in and then out.
// They are drawn over the field and over the conversation's card, which
// opens above the field while the agent works and would hide them: they
// are small and faint, and pass in a few seconds. Every animation
// repeats forever on the display, each ember with a delay, a duration,
// and a path of its own, so the system UI sends nothing after setting
// them up. The widget lays out as the field's own size, and the embers
// leave it upward: it clips nothing, and lets presses through.

import {
  BlendMode,
  type Constraints,
  Keyframes,
  type LayerId,
  type LayoutCx,
  type SceneProxy,
  type Size,
  type Transition,
  type WidgetView,
  type Color,
  easing,
  radialGradient,
  rect,
  rgba,
  size,
} from "viewwire";

type Range = readonly [low: number, high: number];

/** How many embers rise at once: picked to read as a few sparks, not a
 * fountain, over a field as wide as the home screen's pill. */
export const EMBER_COUNT = 10;
/** How far above the field's middle an ember rises before it is gone,
 * in logical pixels: picked so that the highest pass the conversation's
 * card of a few lines, and none reaches the middle of a laptop's
 * screen. */
export const EMBER_RISE: Range = [80, 200];
/** How long an ember takes to rise, in milliseconds: picked slower than
 * the field's sheen, `SHEEN_MS`, so that they drift rather than shoot. */
export const EMBER_MS: Range = [2600, 4200];
/** How long the first embers wait, at most, before they rise, so that
 * they start one after another: the longest rise, so that every ember
 * is under way within one. */
const EMBER_DELAY_MS = EMBER_MS[1];
/** The diameter of an ember's glow, in logical pixels: picked to be
 * seen without hiding what is behind it. */
const EMBER_SIZE: Range = [14, 30];
/** How far an ember drifts to one side as it rises, at most, in logical
 * pixels: picked by eye. */
const EMBER_SWAY = 18;
/** The share of the field's width that embers start in, centered, so
 * that none starts in a rounded end. */
const EMBER_SPREAD = 0.84;
/** How bright an ember gets, at `EMBER_PEAK` of its rise, and how small
 * it ends, as a share of its size: picked to stay subtle over a bright
 * photo and over an app. */
const EMBER_PEAK_OPACITY = 0.75;
const EMBER_PEAK = 0.25;
const EMBER_END_SCALE = 0.4;
/** The stops of an ember's glow: a white core, its color, and a halo
 * that fades out; picked by eye, after the particles that ViewWire's
 * `Particles` draws, a little dimmer. */
const CORE = rgba(1, 1, 1, 0.85);
const CORE_STOP = 0.12;
const COLOR_STOP = 0.4;
const COLOR_ALPHA = 0.5;

/** A pseudo-random sequence (xorshift), so that the embers rise the
 * same way every time, which the screenshots rely on. */
class Random {
  constructor(private state: number) {}

  next(): number {
    let x = this.state;
    x ^= x << 13;
    x ^= x >>> 17;
    x ^= x << 5;
    this.state = x >>> 0;
    return (this.state >>> 8) / (1 << 24);
  }

  between([low, high]: Range): number {
    return low + (high - low) * this.next();
  }
}

/** One ember: its layer, and where and how it rises. */
interface Ember {
  readonly layer: LayerId;
  readonly size: number;
  /** Where it starts across the field, as a share of the field's
   * width. */
  readonly start: number;
  readonly rise: number;
  readonly sway: number;
  readonly durationMs: number;
  readonly delayMs: number;
}

/**
 * Embers in the colors of `palette`, in turn, that rise out of the area
 * the widget is laid out in, which is the field's. `seed`, a whole
 * number of 32 bits, picks their sizes, paths, and timing.
 *
 * Throws if `palette` is empty.
 */
export class Embers implements WidgetView<never> {
  readonly palette: readonly Color[];
  readonly seed: number;
  /** Made when the widget is mounted. */
  embers: readonly Ember[] = [];

  constructor(palette: readonly Color[], seed = 1) {
    if (palette.length === 0) {
      throw new Error("embers need at least one color");
    }
    this.palette = [...palette];
    this.seed = seed;
  }

  mount(ui: SceneProxy, layer: LayerId): void {
    const random = new Random(Math.max(this.seed >>> 0, 1));
    this.embers = Array.from({ length: EMBER_COUNT }, (_, index) => {
      const color = this.palette[index % this.palette.length] ?? CORE;
      const side = random.between(EMBER_SIZE);
      const glow = ui.createLayer({
        frame: rect(0, 0, side, side),
        backgroundGradient: radialGradient(
          [0.5, 0.5],
          [0.5, 0.5],
          [0, CORE],
          [CORE_STOP, { ...color, alpha: 1 }],
          [COLOR_STOP, { ...color, alpha: COLOR_ALPHA }],
          [1, { ...color, alpha: 0 }],
        ),
        blendMode: BlendMode.ADD,
        opacity: 0,
        pointerTransparent: true,
      });
      return {
        layer: glow,
        size: side,
        start: (1 - EMBER_SPREAD) / 2 + EMBER_SPREAD * random.next(),
        rise: random.between(EMBER_RISE),
        sway: random.between([-EMBER_SWAY, EMBER_SWAY]),
        durationMs: Math.trunc(random.between(EMBER_MS)),
        delayMs: Math.trunc(random.between([0, EMBER_DELAY_MS])),
      };
    });
    ui.set(layer, { pointerTransparent: true });
    ui.setChildren(
      layer,
      this.embers.map((ember) => ember.layer),
    );
  }

  measure(_cx: LayoutCx, constraints: Constraints): Size {
    const bounded = (max: number) => (Number.isFinite(max) ? max : 0);
    return size(
      bounded(constraints.max.width),
      bounded(constraints.max.height),
    );
  }

  /** Starts every ember rising from the middle of the field, `area`. */
  place(cx: LayoutCx, area: Size): void {
    for (const ember of this.embers) {
      const x = ember.start * area.width - ember.size / 2;
      const y = area.height / 2 - ember.size / 2;
      const rising: Transition = {
        durationMs: ember.durationMs,
        delayMs: ember.delayMs,
        plays: "forever",
      };
      const from = rect(x, y, ember.size, ember.size);
      const to = rect(x + ember.sway, y - ember.rise, ember.size, ember.size);
      // Slowing as it goes up, as a spark does.
      cx.ui.animateFrom(
        ember.layer,
        { frame: from },
        { frame: to },
        { ...rising, easing: easing.EASE_OUT },
      );
      cx.ui.animateFrom(
        ember.layer,
        { transform: {} },
        { transform: { scale: [EMBER_END_SCALE, EMBER_END_SCALE] } },
        rising,
      );
      cx.ui.animateThrough(
        ember.layer,
        { opacity: 0 },
        new Keyframes([[EMBER_PEAK, { opacity: EMBER_PEAK_OPACITY }]]),
        { opacity: 0 },
        rising,
      );
    }
  }

  makeWidget(): Embers {
    return new Embers(this.palette, this.seed);
  }

  reconcileWidget(): void {
    // Keyed by the field's state, so mounted afresh when work begins;
    // nothing about them changes while it goes on.
  }
}
