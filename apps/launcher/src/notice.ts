// The notice the home screen shows when the icon of an app that cannot
// be started is tapped: the app's name, why it cannot open and what to
// do, as the system said it in the list of apps, and OK. It is drawn as
// iOS draws an alert, as the launcher service draws the demo's notice
// (`service/notice.rs`), and a tap anywhere dismisses it.

import {
  Column,
  type Constraints,
  type EventCx,
  HorizontalAlignment,
  Insets,
  Label,
  type LayoutCx,
  Press,
  type Response,
  type Size,
  Sizing,
  type View,
  type WidgetPointer,
  type WidgetView,
  element,
  hex,
  rgba,
  size,
} from "viewwire";

/** What the notice sends when it is tapped. */
export interface DismissNotice {
  readonly kind: "dismissNotice";
}

/** An alert of iOS's: white, its label color, and its system blue, as
 * the launcher service's notice. */
const PANEL_COLOR = 0xffffff;
const TEXT_COLOR = 0x1c1c1e;
const BUTTON_COLOR = 0x007aff;
/** The dimming of the home screen behind the notice: the launcher
 * service's notice's, since nothing behind it can be used either. */
const SCRIM_COLOR = rgba(0, 0, 0, 0.55);
/** The widest panel, and the space around its contents and at least
 * between it and the edges of the viewport, in logical pixels: the
 * launcher service's notice's, so that the two look alike. */
export const PANEL_WIDTH = 360;
export const MARGIN = 16;
/** The space between the lines: picked. */
const GAP = 6;
/** The panel's corners, about those of iOS's alert: picked, as the
 * service's. */
const PANEL_RADIUS = 14;
/** The title and the body text of iOS's Human Interface Guidelines,
 * "Headline" and "Subheadline". */
const TITLE_FONT_SIZE = 17;
export const BODY_FONT_SIZE = 15;
/** The width of an average character, as a share of the font size:
 * the estimate ViewWire's labels make (`AVERAGE_ADVANCE` in its
 * `widgets/label.ts`), since only the display can measure text. */
const AVERAGE_ADVANCE = 0.55;

/** What the notice says: its title, and the text it wraps. */
export interface NoticeText {
  readonly title: string;
  readonly body: string;
}

/** The width of the panel in a viewport `width` wide. */
export function panelWidth(width: number): number {
  return Math.max(0, Math.min(PANEL_WIDTH, width - 2 * MARGIN));
}

/** `text` in lines of at most `width` logical pixels at `fontSize`, as
 * far as the estimate of a character's width tells, broken between
 * words; a word longer than a line has a line of its own. A text layer
 * does not wrap, so the lines are made here. */
export function wrap(text: string, width: number, fontSize: number): string[] {
  const most = Math.max(1, Math.floor(width / (AVERAGE_ADVANCE * fontSize)));
  const lines: string[] = [];
  let line = "";
  for (const word of text.split(/\s+/).filter((one) => one !== "")) {
    const longer = line === "" ? word : `${line} ${word}`;
    if ([...longer].length <= most || line === "") {
      line = longer;
    } else {
      lines.push(line);
      line = word;
    }
  }
  if (line !== "") {
    lines.push(line);
  }
  return lines;
}

/** Covers the screen and places its one child, the panel, in the
 * middle, as wide as `panelWidth` says. A tap anywhere sends
 * `dismissNotice`. */
export class NoticeScreen implements WidgetView<DismissNotice> {
  private readonly press = new Press();
  /** The panel's size, as it was last measured. */
  private panel: Size = size(0, 0);

  measure(cx: LayoutCx, constraints: Constraints): Size {
    const { width, height } = constraints.max;
    const across = panelWidth(width);
    const [panel] = cx.children;
    if (panel !== undefined) {
      this.panel = cx.measure(panel, {
        min: size(across, 0),
        max: size(across, height),
      });
    }
    return constraints.max;
  }

  place(cx: LayoutCx, { width, height }: Size): void {
    const [panel] = cx.children;
    if (panel !== undefined) {
      cx.place(
        panel,
        Math.round((width - this.panel.width) / 2),
        Math.round((height - this.panel.height) / 2),
      );
    }
  }

  pointer(cx: EventCx<DismissNotice>, event: WidgetPointer): Response {
    const change = this.press.pointer(event);
    if (change?.kind === "pressed") {
      return "capture";
    }
    if (change?.kind === "released") {
      if (change.tapped) {
        cx.send({ kind: "dismissNotice" });
      }
      return "handled";
    }
    return "ignored";
  }

  makeWidget(): NoticeScreen {
    return new NoticeScreen();
  }

  reconcileWidget(): void {}
}

/** The notice saying `text`, over a viewport `width` wide. */
export function notice(text: NoticeText, width: number): View<DismissNotice> {
  // Each line is as wide as the panel, centered in it, so that its
  // width never waits for the display's report of its text's: a label
  // as wide as its estimate cuts off a bold text that is wider.
  const label = (
    content: string,
    fontSize: number,
    weight = 400,
    color = TEXT_COLOR,
  ) =>
    element(
      new Label(content, {
        font: { family: "sans-serif", size: fontSize, weight },
        alignment: HorizontalAlignment.CENTER,
        color: hex(color),
      }),
      { sizing: { width: "fill", height: "fit" } },
    );
  const inside = panelWidth(width) - 2 * MARGIN;
  const lines = wrap(text.body, inside, BODY_FONT_SIZE);
  const ok = label("OK", TITLE_FONT_SIZE, 600, BUTTON_COLOR);
  const panel = element(
    new Column({ gap: GAP, padding: Insets.all(MARGIN), horizontal: "center" }),
    {
      style: { backgroundColor: hex(PANEL_COLOR), cornerRadius: PANEL_RADIUS },
      children: [
        label(text.title, TITLE_FONT_SIZE, 600),
        lines.map((line) => label(line, BODY_FONT_SIZE)),
        ok,
      ],
    },
  );
  return element(new NoticeScreen(), {
    sizing: Sizing.FILL,
    style: { backgroundColor: SCRIM_COLOR },
    children: panel,
  });
}
