// The launcher app on the display's real scene, with what stands in for
// the system.

import { Bench, type Drawn } from "viewwire/testing";
import type { Icon } from "wireos";
import { tileRect } from "../src/items.ts";
import { Launcher } from "../src/launcher.ts";
import { ITEMS } from "./apps.ts";
import { FakeApps } from "./system.ts";

/** The launcher app with its bench and the system it asks. */
export class Harness {
  readonly system = new FakeApps();
  readonly launcher = new Launcher(this.system);
  readonly bench: Bench;

  constructor(
    private width = 800,
    private height = 600,
  ) {
    this.bench = new Bench(this.launcher, width, height);
  }

  /** Gives the display a viewport of another size. */
  resize(width: number, height: number): void {
    this.width = width;
    this.height = height;
    this.bench.resize(width, height);
  }

  /** A harness whose launcher app has its list, with animations over. */
  static async listed(width = 800, height = 600): Promise<Harness> {
    const harness = new Harness(width, height);
    await harness.system.answerList();
    harness.rest();
    return harness;
  }

  /** Lets animations finish. */
  rest(): void {
    this.bench.now += 1000;
  }

  /** What is drawn now, or at `time`. */
  draw(time = this.bench.now): Drawn[] {
    return this.bench.display.draw(time);
  }

  /** The centers on the screen of the drawn texts equal to `content`. */
  findText(content: string, time = this.bench.now): [number, number][] {
    return this.draw(time)
      .filter((one) => one.kind === "text" && one.text === content)
      .map(({ rect }) => {
        const [x, y, width, height] = rect ?? [0, 0, 0, 0];
        return [x + width / 2, y + height / 2];
      });
  }

  /** Presses and releases at a point, and lets animations finish. */
  tapAt([x, y]: readonly [number, number]): void {
    this.bench.pointer("down", x, y);
    this.bench.pointer("up", x, y);
    this.rest();
  }

  /** Taps the one text equal to `content`. */
  tapText(content: string): void {
    const found = this.findText(content);
    if (found.length !== 1 || !found[0]) {
      throw new Error(`"${content}" is drawn ${found.length} times`);
    }
    this.tapAt(found[0]);
  }

  /** Where the tile of app `id`'s icon is. */
  tile(id: string): Icon {
    const tile = tileRect([this.width, this.height], ITEMS, id);
    if (!tile) {
      throw new Error(`${id} has no icon`);
    }
    return tile;
  }

  /** Taps the folder's icon on the home screen. */
  openFolder(): void {
    this.tapText("Demo");
  }

  /** Lets the service's events for closing app `id` arrive: it shrinks,
   * and is gone. */
  close(id: string): void {
    this.system.emit("closing", id);
    this.rest();
    this.system.emit("closed", id);
    this.rest();
  }
}
