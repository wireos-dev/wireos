// The widgets that lay out the home screen their own way.

import {
  Constraints,
  type LayoutCx,
  type Size,
  type WidgetView,
} from "viewwire";
import { gridPositions } from "./layout.ts";

/** The home screen: icons in rows from the top left, as `gridPositions`
 * places them. */
export class HomeScreen implements WidgetView<never> {
  measure(cx: LayoutCx, constraints: Constraints): Size {
    for (const child of cx.children) {
      cx.measure(child, Constraints.loose(constraints.max));
    }
    return constraints.max;
  }

  place(cx: LayoutCx, { width }: Size): void {
    const icons = cx.children;
    const positions = gridPositions(width, icons.length);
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
