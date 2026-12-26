// The launcher app: the home screen, a grid of app icons. Tapping an
// icon asks the system to open the app, which the launcher service
// draws above the home screen, with its bar and the copy of the icon
// that grows into it.

import {
  type App,
  Sizing,
  type View,
  type ViewportSize,
  element,
  hex,
  radialGradient,
  rgba,
  unreachable,
} from "viewwire";
import type { AppInfo, AppsArea } from "wireos";
import { Icon, type IconMsg } from "./icon.ts";
import { type Item, homeItems } from "./items.ts";
import { HomeScreen, Screen } from "./screens.ts";

const BACKGROUND_COLOR = 0x161a21;
/** The Andromeda galaxy behind everything, which the display downloads
 * from the server; until it has, the background color shows. */
export const BACKGROUND_IMAGE = "/images/andromeda.jpg";

/** What the launcher app's widgets and the system send it. */
export type Msg =
  | IconMsg
  /** The system gave the apps a user can open. */
  | { readonly kind: "listed"; readonly apps: readonly AppInfo[] };

/** The home screen, as a view of which app is open. */
export class Launcher implements App<Msg> {
  private viewport: ViewportSize = [0, 0];
  /** The icons on the home screen; none until the system has listed the
   * apps. */
  private items: readonly Item[] = [];

  /** A launcher app that asks `area`, the area `apps` of the system
   * channel, for the apps and to open one. */
  constructor(private readonly area: AppsArea) {}

  connect(send: (message: Msg) => void): void {
    this.area.list().then(
      (apps) => send({ kind: "listed", apps }),
      (error: unknown) =>
        console.error(`launcher: cannot list the apps: ${error}`),
    );
  }

  viewportChanged(viewport: ViewportSize): void {
    this.viewport = viewport;
  }

  update(message: Msg): void {
    switch (message.kind) {
      case "listed":
        this.items = homeItems(message.apps);
        break;
      case "open":
      case "openFolder":
        break;
      default:
        unreachable(message);
    }
  }

  /** The home screen: the icons, in their grid. */
  private home(): View<Msg> {
    return element(new HomeScreen(), {
      sizing: Sizing.FILL,
      children: this.items.map((item, order) => new Icon(item, order)),
    });
  }

  view(): View<Msg> {
    return element(new Screen(), {
      style: {
        backgroundColor: hex(BACKGROUND_COLOR),
        backgroundImage: BACKGROUND_IMAGE,
        // Darker toward the edges, so that the galaxy stays behind the
        // icons and the particles.
        backgroundGradient: radialGradient(
          [0.5, 0.45],
          [0.8, 0.8],
          [0, rgba(0, 0, 0, 0.15)],
          [1, rgba(0, 0, 0, 0.6)],
        ),
      },
      children: [this.home()],
    });
  }
}
