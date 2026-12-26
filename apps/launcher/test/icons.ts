// The icons of the registry's apps on a home screen, by themselves.

import { type App, Sizing, type View, element } from "viewwire";
import { Bench } from "viewwire/testing";
import { Icon, type IconMsg } from "../src/icon.ts";
import { homeTileRect } from "../src/layout.ts";
import { HomeScreen } from "../src/screens.ts";
import { ITEMS } from "./apps.ts";

/** Shows the icons, and keeps what they send. */
export class Icons implements App<IconMsg> {
  readonly sent: IconMsg[] = [];
  readonly bench = new Bench(this);

  update(message: IconMsg): void {
    this.sent.push(message);
  }

  view(): View<IconMsg> {
    return element(new HomeScreen(), {
      sizing: Sizing.FILL,
      children: ITEMS.map((item, order) => new Icon(item, order)),
    });
  }

  /** A point in the tile of icon number `place`, in fractions of its
   * size. */
  at(place: number, u: number, v: number): [x: number, y: number] {
    const tile = homeTileRect(800, ITEMS.length, place);
    return [tile.x + u * tile.width, tile.y + v * tile.height];
  }

  /** The opacity each icon's face is drawn with, glass included. */
  opacities(): number[] {
    const { display, now } = this.bench;
    return display.offscreens(now).map((one) => one.opacity ?? NaN);
  }
}
