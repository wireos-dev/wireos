// The launcher app on the display's real scene, with what stands in for
// the system.

import { Bench, type Drawn } from "viewwire/testing";
import { Launcher } from "../src/launcher.ts";
import { FakeApps } from "./system.ts";

/** The launcher app with its bench and the system it asks. */
export class Harness {
  readonly system = new FakeApps();
  readonly launcher = new Launcher(this.system);
  readonly bench: Bench;

  constructor(width = 800, height = 600) {
    this.bench = new Bench(this.launcher, width, height);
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
}
