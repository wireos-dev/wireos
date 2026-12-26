// The orchestrator on the display's real scene.

import { type Rect, hex } from "viewwire";
import { Bench, type Drawn } from "viewwire/testing";
import { cardOf } from "../src/cards.ts";
import { type Desk, desk, slotCenter } from "../src/layout.ts";
import { Orchestrator } from "../src/orchestrator.ts";

/** `[x, y, width, height]` on the screen. */
export type Box = [number, number, number, number];

/** Whether `box` is `rect`, as closely as the display, which computes
 * in 32-bit floats, says where things are. */
export function isAt(box: Box, rect: Rect): boolean {
  const { x, y, width, height } = rect;
  return box.every((at, index) => {
    return Math.abs(at - ([x, y, width, height][index] ?? NaN)) < 0.01;
  });
}

/** The orchestrator with its bench. */
export class Harness {
  readonly app = new Orchestrator();
  readonly bench: Bench;

  constructor(
    public width = 700,
    public height = 525,
  ) {
    this.bench = new Bench(this.app, width, height);
    this.rest();
  }

  /** Lets animations finish. */
  rest(): void {
    this.bench.now += 2000;
  }

  /** The geometry of the screen as it is. */
  get desk(): Desk {
    return desk([this.width, this.height], this.app.minimized.length);
  }

  /** Gives the display a viewport of another size. */
  resize(width: number, height: number): void {
    this.width = width;
    this.height = height;
    this.bench.resize(width, height);
  }

  /** The middle of slot number `slot` of the column. */
  slot(slot: number): [number, number] {
    return slotCenter(this.desk, slot);
  }

  /** Taps the minimized card in slot number `slot`, and lets animations
   * finish. */
  tapSlot(slot: number): void {
    this.bench.tap(...this.slot(slot));
    this.rest();
  }

  /** What is drawn now. */
  draw(): Drawn[] {
    return this.bench.draw();
  }

  /**
   * Where the surface of card `id` that shows is drawn: its gradient,
   * which begins with the card's color. The box runs from where the
   * top left corner is on the screen to where the bottom right one is.
   */
  surface(id: string): Box {
    const { red, green, blue } = hex(cardOf(id).colors[0]);
    const close = (a: number | undefined, b: number) =>
      Math.abs((a ?? NaN) - b) < 0.01;
    const found = this.draw().filter(
      ({ kind, color }) =>
        kind === "gradient" &&
        close(color?.[0], red) &&
        close(color?.[1], green) &&
        close(color?.[2], blue),
    );
    const box = found[0]?.rect;
    if (found.length !== 1 || !box) {
      throw new Error(`${found.length} surfaces of ${id} are drawn`);
    }
    return box;
  }

  /** The texts drawn inside `box`, with where each is. */
  textsIn([x, y, width, height]: Box): Drawn[] {
    return this.draw().filter(({ kind, rect }) => {
      if (kind !== "text" || !rect) {
        return false;
      }
      const [left, top] = rect;
      return left >= x && left < x + width && top >= y && top < y + height;
    });
  }
}
