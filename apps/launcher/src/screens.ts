// The widgets that lay out the home screen their own way: the screen,
// the grid of icons, the corner with the link to WireOS's source, and a
// folder's screen and panel.

import {
  Constraints,
  type EventCx,
  type LayoutCx,
  Press,
  type Response,
  type Size,
  type WidgetPointer,
  type WidgetView,
  size,
} from "viewwire";
import {
  folderPanel,
  folderTileRect,
  gridPositions,
  metrics,
  sourceLinkPosition,
} from "./layout.ts";

/** Fills the viewport, and lays every child over all of it. */
export class Screen implements WidgetView<never> {
  measure(cx: LayoutCx, constraints: Constraints): Size {
    for (const child of cx.children) {
      cx.measure(child, Constraints.tight(constraints.max));
    }
    return constraints.max;
  }

  place(cx: LayoutCx): void {
    for (const child of cx.children) {
      cx.place(child, 0, 0);
    }
  }

  makeWidget(): Screen {
    return new Screen();
  }

  reconcileWidget(): void {}
}

/** The home screen: icons in rows from the top left, as `gridPositions`
 * places them. */
export class HomeScreen implements WidgetView<never> {
  measure(cx: LayoutCx, constraints: Constraints): Size {
    for (const child of cx.children) {
      cx.measure(child, Constraints.loose(constraints.max));
    }
    return constraints.max;
  }

  place(cx: LayoutCx, { width, height }: Size): void {
    const icons = cx.children;
    const m = metrics([width, height]);
    const positions = gridPositions(width, icons.length, m);
    for (const [index, icon] of icons.entries()) {
      const [x, y] = positions[index] ?? [0, 0];
      cx.place(icon, x, y);
    }
  }

  makeWidget(): HomeScreen {
    return new HomeScreen();
  }

  reconcileWidget(): void {}
}

/** Fills the screen and lets presses through, and places its one child,
 * the link to WireOS's source, where `sourceLinkPosition` says. */
export class SourceLinkCorner implements WidgetView<never> {
  measure(cx: LayoutCx, constraints: Constraints): Size {
    for (const child of cx.children) {
      cx.measure(child, Constraints.loose(constraints.max));
    }
    return constraints.max;
  }

  place(cx: LayoutCx, { width, height }: Size): void {
    for (const child of cx.children) {
      const measured = cx.size(child);
      const [x, y] = sourceLinkPosition(
        [width, height],
        [measured.width, measured.height],
      );
      cx.place(child, x, y);
    }
  }

  makeWidget(): SourceLinkCorner {
    return new SourceLinkCorner();
  }

  reconcileWidget(): void {}
}

/** What a folder's screen sends when it is tapped outside its panel. */
export interface CloseFolder {
  readonly kind: "closeFolder";
}

/** Covers the home screen while a folder of `count` apps is open: its
 * children are the folder's name and its panel, which it places in the
 * middle. A tap outside the panel sends `closeFolder`. */
export class FolderScreen implements WidgetView<CloseFolder> {
  private readonly press = new Press();

  constructor(readonly count: number) {}

  measure(cx: LayoutCx, constraints: Constraints): Size {
    const { width, height } = constraints.max;
    const panel = folderPanel([width, height], this.count);
    const titleHeight = metrics([width, height]).folderTitleHeight;
    const [title, body] = cx.children;
    if (title !== undefined && body !== undefined) {
      cx.measure(title, Constraints.tight(size(width, titleHeight)));
      cx.measure(body, Constraints.tight(size(panel.width, panel.height)));
    }
    return constraints.max;
  }

  place(cx: LayoutCx, { width, height }: Size): void {
    const panel = folderPanel([width, height], this.count);
    const titleHeight = metrics([width, height]).folderTitleHeight;
    const [title, body] = cx.children;
    if (title !== undefined && body !== undefined) {
      cx.place(title, 0, Math.fround(panel.y - titleHeight));
      cx.place(body, panel.x, panel.y);
    }
  }

  pointer(cx: EventCx<CloseFolder>, event: WidgetPointer): Response {
    const change = this.press.pointer(event);
    if (change?.kind === "pressed") {
      return "capture";
    }
    if (change?.kind === "released") {
      const panel = folderPanel(cx.ui.viewport, this.count);
      const inside =
        event.x >= panel.x &&
        event.x < panel.x + panel.width &&
        event.y >= panel.y &&
        event.y < panel.y + panel.height;
      if (change.tapped && !inside) {
        cx.send({ kind: "closeFolder" });
      }
      return "handled";
    }
    return "ignored";
  }

  makeWidget(): FolderScreen {
    return new FolderScreen(this.count);
  }

  reconcileWidget(): void {}
}

/** A folder's panel: the icons of its apps in rows, as `folderTileRect`
 * places them on the screen. */
export class FolderPanel implements WidgetView<never> {
  measure(cx: LayoutCx, constraints: Constraints): Size {
    for (const child of cx.children) {
      cx.measure(child, Constraints.loose(constraints.max));
    }
    return constraints.max;
  }

  place(cx: LayoutCx): void {
    const viewport = cx.ui.viewport;
    const icons = cx.children;
    const panel = folderPanel(viewport, icons.length);
    for (const [position, icon] of icons.entries()) {
      const tile = folderTileRect(viewport, icons.length, position);
      // Rounded as the protocol carries it, as the launcher in Rust
      // computed it; see `layout.ts`.
      cx.place(
        icon,
        Math.fround(tile.x - panel.x),
        Math.fround(tile.y - panel.y),
      );
    }
  }

  makeWidget(): FolderPanel {
    return new FolderPanel();
  }

  reconcileWidget(): void {}
}
