// The two faces of a card, as views.
//
// The full face is what a maximized card shows: a header, a progress
// bar if the card has one, and its sections, each a panel of rows. It
// shows as many rows as fit its height. The summary face is what a
// minimized card shows: the title, two lines, and a few bars that
// stand for the content.
//
// A label is one line, and only the display can measure text, so every
// text here is given the width of its column and is short enough for
// the narrowest card.

import {
  type Color,
  Column,
  HorizontalAlignment,
  Insets,
  Label,
  Row,
  type Size,
  Sizing,
  Spacer,
  Stack,
  type View,
  element,
  hex,
  rgba,
} from "viewwire";
import type { CardData, Chip, Item, Progress, Section, Tone } from "./cards.ts";

/** A card narrower than this drops what its rows begin and end with. */
export const COMPACT_BELOW = 440;
const PADDING = 20;
const COMPACT_PADDING = 14;
/** Space between the header, the progress bar, and the sections. */
const GAP = 12;
const HEADER_HEIGHT = 48;
const PROGRESS_HEIGHT = 51;
const BAR_HEIGHT = 6;
const PANEL_PADDING_X = 14;
const PANEL_PADDING_Y = 10;
const PANEL_RADIUS = 12;
/** A section's title and the space below it. */
const SECTION_TITLE_HEIGHT = 14;
const ROW_HEIGHT = 34;
const ROW_GAP = 6;
const LEAD_WIDTH = 40;

const WHITE = hex(0xffffff);
const SOFT = rgba(1, 1, 1, 0.78);
const FAINT = rgba(1, 1, 1, 0.6);
const PANEL = rgba(0, 0, 0, 0.2);
const TRACK = rgba(1, 1, 1, 0.2);
const CHIPS: Record<Tone, { readonly fill: Color; readonly text: Color }> = {
  neutral: { fill: rgba(1, 1, 1, 0.18), text: WHITE },
  attention: { fill: hex(0xffd166), text: hex(0x3b2a00) },
  done: { fill: rgba(1, 1, 1, 0.09), text: SOFT },
};

const FILL_WIDTH: Sizing = { width: "fill", height: "fit" };

/** One line of text, as wide as the space it is given. */
function line(
  text: string,
  fontSize: number,
  color: Color,
  weight = 400,
  alignment: HorizontalAlignment = HorizontalAlignment.LEFT,
): View<never> {
  const font = { family: "sans-serif", size: fontSize, weight };
  return element(new Label(text, { font, color, alignment }), {
    sizing: FILL_WIDTH,
  });
}

/** A short status in a rounded rectangle. */
function chipView({ text, tone }: Chip): View<never> {
  const font = { family: "sans-serif", size: 11, weight: 600 };
  const label = new Label(text, {
    font,
    color: CHIPS[tone].text,
    alignment: HorizontalAlignment.CENTER,
  });
  // A label as wide as its text is estimated to be cuts off a short
  // word in bold letters, so the chip's is given more.
  const width = Math.ceil(text.length * font.size * 0.64) + 4;
  return element(new Stack({ padding: Insets.symmetric(8, 3) }), {
    style: { backgroundColor: CHIPS[tone].fill, cornerRadius: 10 },
    children: element(label, { sizing: { width, height: "fit" } }),
  });
}

/** The title and the subtitle, and the card's status at the right: of
 * both, or of the title alone on a compact card, where the subtitle
 * needs the whole width. */
function header(card: CardData, compact: boolean): View<never> {
  const title = line(card.title, 22, WHITE, 700);
  const subtitle = line(card.subtitle, 13, SOFT);
  const status = chipView(card.status);
  if (compact) {
    return element(new Column({ gap: 2, horizontal: "start" }), {
      sizing: { width: "fill", height: HEADER_HEIGHT },
      children: [
        element(new Row({ gap: 12 }), {
          sizing: FILL_WIDTH,
          children: [title, status],
        }),
        subtitle,
      ],
    });
  }
  const titles = element(new Column({ gap: 2, horizontal: "start" }), {
    sizing: FILL_WIDTH,
    children: [title, subtitle],
  });
  return element(new Row({ gap: 12 }), {
    sizing: { width: "fill", height: HEADER_HEIGHT },
    children: [titles, status],
  });
}

/** A panel with what the progress is of, how far it is, and a bar
 * `width` wide that is filled as far. */
function progressView(progress: Progress, width: number): View<never> {
  const done = Math.min(Math.max(progress.done, 0), 1);
  const names = element(new Row({ gap: 8 }), {
    sizing: FILL_WIDTH,
    children: [
      line(progress.label, 13, WHITE, 600),
      line(progress.note, 12, SOFT, 400, HorizontalAlignment.RIGHT),
    ],
  });
  const filled = element(new Stack(), {
    sizing: Sizing.fixed(width * done, BAR_HEIGHT),
    style: { backgroundColor: WHITE, cornerRadius: BAR_HEIGHT / 2 },
  });
  const bar = element(new Stack({ horizontal: "start" }), {
    sizing: Sizing.fixed(width, BAR_HEIGHT),
    style: { backgroundColor: TRACK, cornerRadius: BAR_HEIGHT / 2 },
    children: filled,
  });
  const padding = Insets.symmetric(PANEL_PADDING_X, PANEL_PADDING_Y);
  return element(new Column({ gap: 8, padding, horizontal: "start" }), {
    sizing: { width: "fill", height: PROGRESS_HEIGHT },
    style: { backgroundColor: PANEL, cornerRadius: PANEL_RADIUS },
    children: [names, bar],
  });
}

/** A row: its title above its detail, with what it begins with at the
 * left and its chip at the right, unless the card is compact, where the
 * detail begins with what the row does. */
function rowView(item: Item, compact: boolean): View<never> {
  const { lead, chip } = item;
  const detail =
    compact && lead !== undefined ? `${lead}, ${item.detail}` : item.detail;
  const texts = element(new Column({ gap: 1, horizontal: "start" }), {
    sizing: FILL_WIDTH,
    children: [line(item.title, 14, WHITE, 500), line(detail, 12, SOFT)],
  });
  const begins =
    !compact &&
    lead !== undefined &&
    element(new Label(lead, { font: { size: 12, weight: 600 }, color: SOFT }), {
      sizing: { width: LEAD_WIDTH, height: "fit" },
    });
  return element(new Row({ gap: 10 }), {
    sizing: { width: "fill", height: ROW_HEIGHT },
    children: [begins, texts, !compact && chip && chipView(chip)],
  });
}

/** The height of a section's panel with `rows` rows. */
export function sectionHeight(rows: number): number {
  const count = Math.max(rows, 1);
  return (
    2 * PANEL_PADDING_Y + SECTION_TITLE_HEIGHT + count * (ROW_GAP + ROW_HEIGHT)
  );
}

/**
 * How many rows of each of `sections` a card shows in `height` pixels:
 * all of them if they fit, or else rows are left out one at a time from
 * the end of the section that shows the most, the later one of two that
 * show as many. A section left without rows is not shown, and takes no
 * space.
 */
export function rowsThatFit(
  sections: readonly Section[],
  height: number,
): number[] {
  const rows = sections.map((section) => section.items.length);
  const needed = () => {
    const shown = rows.filter((count) => count > 0);
    const panels = shown.reduce((sum, count) => sum + sectionHeight(count), 0);
    return panels + Math.max(shown.length - 1, 0) * GAP;
  };
  while (needed() > height && rows.some((count) => count > 0)) {
    const most = Math.max(...rows);
    rows[rows.lastIndexOf(most)] = most - 1;
  }
  return rows;
}

/** A section: its title and its first `rows` rows, on a panel. */
function sectionView(
  section: Section,
  rows: number,
  compact: boolean,
): View<never> {
  const padding = Insets.symmetric(PANEL_PADDING_X, PANEL_PADDING_Y);
  const title = element(
    new Label(section.title.toUpperCase(), {
      font: { size: 11, weight: 700 },
      color: FAINT,
    }),
    { sizing: { width: "fill", height: SECTION_TITLE_HEIGHT } },
  );
  const items = section.items.slice(0, rows);
  return element(new Column({ gap: ROW_GAP, padding, horizontal: "start" }), {
    sizing: { width: "fill", height: sectionHeight(rows) },
    style: { backgroundColor: PANEL, cornerRadius: PANEL_RADIUS },
    children: [title, items.map((item) => rowView(item, compact))],
  });
}

/** What a maximized card of size `card` shows. */
export function fullFace(data: CardData, card: Size): View<never> {
  const compact = card.width < COMPACT_BELOW;
  const padding = compact ? COMPACT_PADDING : PADDING;
  const width = card.width - 2 * padding;
  const progress = data.progress;
  const above = HEADER_HEIGHT + GAP + (progress ? PROGRESS_HEIGHT + GAP : 0);
  const rows = rowsThatFit(data.sections, card.height - 2 * padding - above);
  return element(
    new Column({ gap: GAP, padding: Insets.all(padding), horizontal: "start" }),
    {
      sizing: Sizing.FILL,
      children: [
        header(data, compact),
        progress && progressView(progress, width - 2 * PANEL_PADDING_X),
        data.sections.map((section, index) => {
          const shown = rows[index] ?? 0;
          return shown > 0 && sectionView(section, shown, compact);
        }),
      ],
    },
  );
}

/** The width of a minimized card that the measures of the summary face
 * are for; on a wider one they grow with it, up to `SUMMARY_GROWTH`. */
const SUMMARY_WIDTH = 124;
const SUMMARY_GROWTH = 1.4;
/** The bars at the bottom of the summary face, as shares of its width. */
const SUMMARY_BARS = [0.82, 0.58, 0.7];

/**
 * What a minimized card that is `card` large on the screen shows. It is
 * laid out `magnification` times smaller than that, for whoever shows
 * it to magnify: every measure here is divided by it.
 */
export function summaryFace(
  data: CardData,
  card: Size,
  magnification: number,
): View<never> {
  const grown = Math.min(
    Math.max(card.width / SUMMARY_WIDTH, 1),
    SUMMARY_GROWTH,
  );
  const unit = grown / magnification;
  const padding = 10 * unit;
  const width = Math.max(card.width / magnification - 2 * padding, 1);
  const height = card.height / magnification - 2 * padding;
  // The three lines with the gaps between them, and the three bars.
  const texts = (1.25 * (14 + 2 * 10.5) + 2 * 2) * unit;
  const bars = (3 * 5 + 2 * 4) * unit;
  const roomForBars = height >= texts + bars;
  const bar = (share: number) =>
    element(new Stack(), {
      sizing: Sizing.fixed(width * share, 5 * unit),
      style: { backgroundColor: TRACK, cornerRadius: 2.5 * unit },
    });
  return element(
    new Column({
      gap: 2 * unit,
      padding: Insets.all(padding),
      horizontal: "start",
    }),
    {
      sizing: Sizing.FILL,
      children: [
        line(data.title, 14 * unit, WHITE, 700),
        line(data.summary[0], 10.5 * unit, WHITE),
        line(data.summary[1], 10.5 * unit, SOFT),
        roomForBars && new Spacer(),
        roomForBars &&
          element(new Column({ gap: 4 * unit, horizontal: "start" }), {
            children: SUMMARY_BARS.map(bar),
          }),
      ],
    },
  );
}

const FIELD_FONT_SIZE = 14;
/** The round button at the right of an input field, and the space
 * around it. */
const SEND_SIZE = 30;
const SEND_INSET = 7;

/**
 * The input field of a card: a rounded rectangle in a tint of the
 * card's color, with what it says while it is empty and a button to
 * send. It is a placeholder for a text input, which ViewWire does not
 * have yet: it takes no input, and a press passes through all of it.
 */
export function fieldView(data: CardData): View<never> {
  const through = { pointerTransparent: true };
  const placeholder = element(
    new Label(data.placeholder, {
      font: { size: FIELD_FONT_SIZE },
      color: FAINT,
    }),
    { sizing: FILL_WIDTH, style: through },
  );
  const arrow = element(
    new Label("\u{2191}", {
      font: { size: 16, weight: 700 },
      color: WHITE,
      alignment: HorizontalAlignment.CENTER,
    }),
    { sizing: Sizing.fixed(SEND_SIZE, 20), style: through },
  );
  const send = element(new Stack(), {
    sizing: Sizing.fixed(SEND_SIZE, SEND_SIZE),
    style: {
      ...through,
      backgroundColor: hex(data.colors[0]),
      cornerRadius: SEND_SIZE / 2,
    },
    children: arrow,
  });
  const padding = { left: 18, top: 0, right: SEND_INSET, bottom: 0 };
  return element(new Row({ gap: 10, padding }), {
    sizing: Sizing.FILL,
    children: [placeholder, send],
  });
}
