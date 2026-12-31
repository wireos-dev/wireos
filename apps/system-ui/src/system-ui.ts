// The system UI: what WireOS draws over every app. Today that is the
// system menu of the app in front.
//
// An app describes its system menu as data, over its system channel, and the
// launcher service keeps it. When the user taps the menu button in the bar,
// the service shows this app's slot, which covers the screen below the bar,
// and sends the system menu; this app draws it as a panel under the button,
// over a scrim. The bar stays the service's: its Home button and its menu
// button work while the system menu is open. A tap on an item says which was
// picked, and a tap on the scrim, or Escape, closes the system menu. The
// service checks what is picked against the system menu before it tells the
// app, and hides the slot again: this app never talks to another app, and it
// does not decide when it is seen.
//
// The labels are the app's text. The panel says whose system menu it is, with
// the name and the color the registry gives the app, so that what an
// app writes is read as the app's and not as the system's.
//
// While the system menu is open this app has the keys: the arrows move a
// highlight over the items that can be picked, Enter or Space picks
// the one highlighted, and Escape closes the system menu.
//
// Under an app with tools, while a model is set, it also draws the
// prompt field, in a strip at the bottom of its viewport, and the app's
// conversation with the model above it; see prompt.ts. Its slot is then
// shown with the menu closed, and lets presses through what it leaves
// empty to the app.

import {
  type App,
  Button,
  type Commands,
  Column,
  HorizontalAlignment,
  Insets,
  Keyed,
  type KeyEvent,
  Keys,
  Label,
  Row,
  type ScrollPosition,
  ScrollView,
  Sizing,
  Stack,
  type Transition,
  type View,
  type ViewportSize,
  element,
  frosted,
  hex,
  rgba,
  scrollFades,
  shadow,
  unreachable,
} from "viewwire";
import {
  type Icon,
  type MenuEntry,
  type MenuItem,
  type MenuOwner,
  type ShortcutModifier,
  type SystemUiArea,
  type SystemUiEvent,
  isGroup,
} from "wireos";
import { CONVERSATION, PromptArea, type PromptMsg } from "./prompt.ts";
import { MenuRow, ROW_HEIGHT, type RowLooks } from "./row.ts";

/** What the system UI's widgets and the system send it. */
export type Msg =
  | { readonly kind: "event"; readonly event: SystemUiEvent }
  /** The user tapped an item that can be picked. */
  | { readonly kind: "pick"; readonly id: string }
  /** The user tapped the scrim, outside the panel. */
  | { readonly kind: "dismiss" }
  | { readonly kind: "key"; readonly event: KeyEvent }
  | { readonly kind: "prompt"; readonly message: PromptMsg }
  /** The service refused a prompt, for this reason. */
  | { readonly kind: "refused"; readonly why: string }
  /** The system menu's entries are scrolled to here. */
  | { readonly kind: "scrolled"; readonly position: ScrollPosition };

// The measures here are in logical pixels. Unless a comment says where
// one comes from, it was picked for the look, near macOS's menus, and
// nothing was measured for it.

/** The width of the panel, and the space around it. */
export const PANEL_WIDTH = 248;
export const PANEL_MARGIN = 8;
const PANEL_PADDING = 6;
/** The panel is frosted glass over the app: tinted enough that its
 * text reads over anything, and on a display that cannot blur. */
const PANEL_COLOR = rgba(0.2, 0.22, 0.27, 0.78);
export const PANEL_BLUR = 30;
/** The panel's corners: those of the built-in apps' sheets and the
 * launcher's notices, `SHEET_RADIUS` and `PANEL_RADIUS` there. */
const PANEL_RADIUS = 14;
/** The panel's shadow, which lifts it off the app. */
const PANEL_SHADOW = shadow(rgba(0, 0, 0, 0.45), 0, 10, 30);
/** The dimming of the app behind an open system menu: light, so that the
 * app stays readable. */
const SCRIM_COLOR = rgba(0, 0, 0, 0.18);
const TEXT_COLOR = hex(0xe6e9ef);
const DIM_COLOR = hex(0x6b7280);
const HEADING_COLOR = hex(0x8b93a1);
const RULE_COLOR = rgba(1, 1, 1, 0.08);
const HIGHLIGHT_COLOR = rgba(1, 1, 1, 0.12);
const LOOKS: RowLooks = {
  hover: rgba(1, 1, 1, 0.08),
  pressed: rgba(1, 1, 1, 0.16),
};
export const FONT_SIZE = 15;
/** The size of a group's heading and of the app's name, smaller than an
 * item's. */
const HEADING_SIZE = 12;
/** A row's corners, its highlight's. */
const ROW_RADIUS = 6;
/** The space at each side of a row's contents. */
const ROW_PADDING = 8;
/** The column of an item's check mark, wide enough for one mark of
 * `FONT_SIZE`. */
const MARK_WIDTH = 20;
/** The space at the sides of the app's name and of a group's heading,
 * and above and below them. */
const HEADING_PADDING_X = 10;
const OWNER_PADDING_Y = 6;
const HEADING_PADDING_Y = 4;
/** The space between the app's color and its name. */
const OWNER_GAP = 8;
/** The dot of the app's color before its name, a circle:
 * picked to sit beside the name. */
const OWNER_DOT = 10;
/** The height of a rule between groups: one logical pixel, a hairline. */
const RULE_HEIGHT = 1;
/** The column of a shortcut's key, in which the key is centered, so that
 * the keys of the rows line up whatever the fonts measure; a key is one
 * character. */
export const KEY_WIDTH = 18;
/** The column of `⌘`, right of which the key's column begins after
 * `MODIFIER_GAP`. `Ctrl` is as wide as the display measures it. */
const COMMAND_WIDTH = 18;
/** The space between a modifier and the key's column. */
export const MODIFIER_GAP = 4;
/** The mark of a checked item, and of the item of a radio group that is
 * checked. */
export const CHECK = "\u2713";
export const DOT = "\u25cf";
/** How tall the fade is at an edge of the entries with more to scroll
 * to, and the color the rows fade into there. The glass shows the app
 * through its tint, so no color matches it over every app: this one is
 * the tint a little lighter and more opaque, which hides the rows' text
 * at the edge and leaves a band only a little darker than the glass
 * over a light app, and lighter over a dark one. */
export const FADE_HEIGHT = 28;
const FADE_COLOR = rgba(0.24, 0.26, 0.31, 0.88);

/** The panel fades in and grows a little from under the button, quickly,
 * as a menu should, with the launcher's easing of a thing thrown into
 * place. */
const ENTER: Transition = {
  durationMs: 140,
  easing: { x1: 0.2, y1: 0.9, x2: 0.3, y2: 1 },
};
/** The scale the panel grows from as it enters. */
const ENTER_SCALE = 0.96;

/** The system menu that is open. */
interface Open {
  readonly app: MenuOwner;
  readonly entries: readonly MenuEntry[];
  readonly anchor: Icon;
  /** What the shortcuts are pressed with, on the display's platform. */
  readonly shortcutModifier: ShortcutModifier;
  /** How many system menus were opened, counting this one: a new number is a
   * panel that enters anew. */
  readonly serial: number;
}

/** Keys that are shown as another character than the key itself: what
 * people know the key as, as a Mac's menus write it, though the item is
 * picked with the key the app named. `=` is the key with `+` on it. */
export const SHOWN_KEYS: Readonly<Record<string, string>> = {
  "=": "+",
  "-": "\u2212",
};

/** How a key of a shortcut is shown: as `SHOWN_KEYS` says, or else in
 * upper case, as a keyboard's keys are labeled. */
export function shownKey(key: string): string {
  return SHOWN_KEYS[key] ?? key.toUpperCase();
}

/** How an item's first shortcut is shown, if it has one: the modifier,
 * `⌘` on a Mac and `Ctrl` elsewhere, as those platforms write them, and
 * the key apart from it, each drawn in a column of its own. */
export function shortcutParts(
  item: MenuItem,
  modifier: ShortcutModifier,
): { readonly modifier: string; readonly key: string } | undefined {
  const key = item.shortcuts?.[0];
  if (key === undefined) {
    return undefined;
  }
  return {
    modifier: modifier === "meta" ? "\u2318" : "Ctrl",
    key: shownKey(key),
  };
}

/** The items that can be picked, in the order they are drawn. */
function pickable(entries: readonly MenuEntry[]): MenuItem[] {
  const items = entries.flatMap((entry) =>
    isGroup(entry) ? entry.items : [entry],
  );
  return items.filter((item) => item.enabled !== false);
}

/** The system UI, as a view of the system menu that is open, if one is. */
export class SystemUi implements App<Msg> {
  private viewport: ViewportSize = [0, 0];
  private open: Open | undefined;
  private opened = 0;
  /** The item the keys highlight, by its id. */
  private highlighted: string | undefined;
  /** Where the open system menu's entries are scrolled, once heard. */
  private scrolled: ScrollPosition | undefined;
  /** The prompt field under the open app, if it has one. */
  readonly prompt = new PromptArea();
  private send: (message: Msg) => void = () => {};

  /** A system UI that hears the system menu from `area`, the area `systemUi`
   * of the system channel, and says there what the user picked. */
  constructor(private readonly area: SystemUiArea) {}

  /** The system menu that is open, if one is. */
  get menu(): Open | undefined {
    return this.open;
  }

  /** Which edges of the entries fade, since there is more to scroll to
   * beyond them. */
  get fades(): { readonly top: boolean; readonly bottom: boolean } {
    const { offset, range } = this.scrolled ?? { offset: 0, range: 0 };
    return { top: offset > 0, bottom: offset < range };
  }

  /** The id of the item the keys highlight, if any. */
  get highlight(): string | undefined {
    return this.highlighted;
  }

  connect(send: (message: Msg) => void): void {
    this.send = send;
    this.area.onEvent((event) => send({ kind: "event", event }));
  }

  viewportChanged(viewport: ViewportSize): void {
    this.viewport = viewport;
  }

  update(message: Msg, commands: Commands<Msg>): void {
    switch (message.kind) {
      case "event":
        this.follow(message.event);
        if (message.event.kind === "prompt") {
          // The newest of the conversation is at its end.
          commands.scrollTo(CONVERSATION, Number.MAX_SAFE_INTEGER);
        }
        break;
      case "prompt":
        this.promptMessage(message.message);
        break;
      case "refused":
        this.prompt.refusal = message.why;
        break;
      case "scrolled":
        this.scrolled = message.position;
        break;
      case "pick":
        this.pick(message.id);
        break;
      case "dismiss":
        this.dismiss();
        break;
      case "key":
        this.key(message.event);
        break;
      default:
        unreachable(message);
    }
  }

  private follow(event: SystemUiEvent): void {
    switch (event.kind) {
      case "opened":
        this.opened += 1;
        this.open = { ...event, serial: this.opened };
        this.highlighted = undefined;
        // A new panel's entries are at their start.
        this.scrolled = undefined;
        break;
      case "changed":
        if (this.open) {
          this.open = {
            ...this.open,
            entries: event.entries,
            anchor: event.anchor,
            shortcutModifier: event.shortcutModifier,
          };
          const ids = pickable(event.entries).map((item) => item.id);
          if (this.highlighted && !ids.includes(this.highlighted)) {
            this.highlighted = undefined;
          }
        }
        break;
      case "closed":
        this.open = undefined;
        break;
      case "prompt":
        this.prompt.follow(event.prompt, this.viewport[0]);
        break;
      default:
        unreachable(event);
    }
  }

  /** The system menu goes at once, before the service says so: the service
   * closes it after a pick, and hides this app's slot. */
  private pick(id: string): void {
    if (!this.open) {
      return;
    }
    this.open = undefined;
    this.area.pick(id).catch(() => {
      // The system menu closed or changed meanwhile: nothing was picked.
    });
  }

  private promptMessage(message: PromptMsg): void {
    switch (message.kind) {
      case "draft":
        this.prompt.draft = message.text;
        break;
      case "focus":
        this.prompt.focused = message.focused;
        break;
      case "submit": {
        const text = this.prompt.submit();
        if (text !== undefined) {
          this.area.prompt(text).catch((error: unknown) => {
            const why = error instanceof Error ? error.message : String(error);
            this.send({ kind: "refused", why });
          });
        }
        break;
      }
      case "collapse":
        this.prompt.expanded = false;
        break;
      case "expand":
        this.prompt.expanded = this.prompt.view !== undefined;
        break;
      case "undo":
        this.area.undo().catch(() => {
          // Nothing to undo any more: the service says what there is.
        });
        break;
      default:
        unreachable(message);
    }
  }

  private dismiss(): void {
    if (!this.open) {
      return;
    }
    this.open = undefined;
    this.area.dismiss().catch(() => {});
  }

  private key(event: KeyEvent): void {
    if (!this.open || event.phase !== "down") {
      return;
    }
    const items = pickable(this.open.entries);
    const at = items.findIndex((item) => item.id === this.highlighted);
    switch (event.key) {
      case "Escape":
        this.dismiss();
        break;
      case "ArrowDown":
        this.highlighted = items[at < 0 ? 0 : (at + 1) % items.length]?.id;
        break;
      case "ArrowUp":
        this.highlighted = items[at <= 0 ? items.length - 1 : at - 1]?.id;
        break;
      case "Enter":
      case " ":
        if (this.highlighted !== undefined) {
          this.pick(this.highlighted);
        }
        break;
      default:
        break;
    }
  }

  private row(
    item: MenuItem,
    radio: boolean,
    modifier: ShortcutModifier,
  ): View<Msg> {
    const enabled = item.enabled !== false;
    const shortcut = shortcutParts(item, modifier);
    const mark = item.checked ? (radio ? DOT : CHECK) : "";
    const color = enabled ? TEXT_COLOR : DIM_COLOR;
    const font = { size: FONT_SIZE };
    return element(
      new MenuRow<Msg>(
        enabled ? { kind: "pick", id: item.id } : undefined,
        LOOKS,
      ),
      {
        sizing: { width: "fill", height: ROW_HEIGHT },
        style: {
          cornerRadius: ROW_RADIUS,
          backgroundColor:
            this.highlighted === item.id ? HIGHLIGHT_COLOR : rgba(0, 0, 0, 0),
        },
        children: element(
          new Row({ padding: Insets.symmetric(ROW_PADDING, 0) }),
          {
            sizing: Sizing.FILL,
            style: { pointerTransparent: true },
            children: [
              element(
                new Label(mark, {
                  font,
                  color,
                  alignment: HorizontalAlignment.CENTER,
                }),
                {
                  sizing: { width: MARK_WIDTH, height: "fit" },
                  style: { pointerTransparent: true },
                },
              ),
              element(new Label(item.label, { font, color }), {
                sizing: { width: "fill", height: "fit" },
                style: { pointerTransparent: true },
              }),
              ...(shortcut === undefined
                ? []
                : this.shortcut(shortcut, enabled, modifier)),
            ],
          },
        ),
      },
    );
  }

  /** A shortcut's modifier and key, apart, at the size of the item's
   * label. */
  private shortcut(
    parts: { readonly modifier: string; readonly key: string },
    enabled: boolean,
    modifier: ShortcutModifier,
  ): View<Msg>[] {
    const font = { size: FONT_SIZE };
    const color = enabled ? HEADING_COLOR : DIM_COLOR;
    const style = { pointerTransparent: true };
    return [
      element(
        new Label(parts.modifier, {
          font,
          color,
          alignment: HorizontalAlignment.RIGHT,
        }),
        {
          sizing: {
            width: modifier === "meta" ? COMMAND_WIDTH : "fit",
            height: "fit",
          },
          style,
        },
      ),
      element(new Stack(), {
        sizing: { width: MODIFIER_GAP, height: 1 },
        style,
      }),
      element(
        new Label(parts.key, {
          font,
          color,
          alignment: HorizontalAlignment.CENTER,
        }),
        { sizing: { width: KEY_WIDTH, height: "fit" }, style },
      ),
    ];
  }

  private heading(text: string, color = HEADING_COLOR): View<Msg> {
    return element(
      new Label(text, { font: { size: HEADING_SIZE, weight: 600 }, color }),
      {
        sizing: { width: "fill", height: "fit" },
        style: { pointerTransparent: true },
      },
    );
  }

  private rule(): View<Msg> {
    return element(new Stack(), {
      sizing: { width: "fill", height: RULE_HEIGHT },
      style: { backgroundColor: RULE_COLOR, pointerTransparent: true },
    });
  }

  /** The panel: whose system menu it is, then the entries, a group under its
   * heading and between rules. The entries scroll under the app's name
   * when they are taller than the screen leaves the panel, so that no
   * row is squeezed or left out. */
  private panel(open: Open): View<Msg> {
    const owner = element<Msg>(
      new Row({
        gap: OWNER_GAP,
        padding: Insets.symmetric(HEADING_PADDING_X, OWNER_PADDING_Y),
      }),
      {
        sizing: { width: "fill", height: "fit" },
        style: { pointerTransparent: true },
        children: [
          element(new Stack(), {
            sizing: { width: OWNER_DOT, height: OWNER_DOT },
            style: {
              backgroundColor: hex(open.app.color),
              cornerRadius: OWNER_DOT / 2,
            },
          }),
          this.heading(open.app.name, TEXT_COLOR),
        ],
      },
    );
    const children: View<Msg>[] = [];
    for (const entry of open.entries) {
      if (!isGroup(entry)) {
        children.push(this.row(entry, false, open.shortcutModifier));
        continue;
      }
      children.push(this.rule());
      children.push(
        element(
          new Stack({
            padding: Insets.symmetric(HEADING_PADDING_X, HEADING_PADDING_Y),
            horizontal: "start",
          }),
          {
            sizing: { width: "fill", height: "fit" },
            style: { pointerTransparent: true },
            children: this.heading(entry.label),
          },
        ),
      );
      for (const item of entry.items) {
        children.push(
          this.row(item, entry.radio === true, open.shortcutModifier),
        );
      }
    }
    return element(
      new Column({ padding: Insets.all(PANEL_PADDING), horizontal: "start" }),
      {
        sizing: { width: PANEL_WIDTH, height: "fit" },
        style: {
          ...frosted({ blur: PANEL_BLUR, tint: PANEL_COLOR }),
          cornerRadius: PANEL_RADIUS,
          shadow: PANEL_SHADOW,
          opacity: 1,
          transform: { scale: [1, 1], anchor: [1, 0] },
        },
        animate: ENTER,
        enterFrom: {
          opacity: 0,
          transform: { scale: [ENTER_SCALE, ENTER_SCALE], anchor: [1, 0] },
        },
        children: [owner, this.entries(children)],
      },
    );
  }

  /** The entries, which scroll when the panel has no room for them all,
   * with a fade over the rows at each edge beyond which there is more. */
  private entries(children: View<Msg>[]): View<Msg> {
    const scroll = element<Msg>(
      new ScrollView<Msg>("vertical", {
        onScroll: (position) => ({ kind: "scrolled", position }),
      }),
      {
        // As tall as the entries, or as the panel has room for.
        sizing: { width: "fill", height: "fit" },
        children: element(new Column({ horizontal: "start" }), {
          sizing: { width: "fill", height: "fit" },
          children,
        }),
      },
    );
    return scrollFades(scroll, this.scrolled, {
      color: FADE_COLOR,
      length: FADE_HEIGHT,
    });
  }

  view(): View<Msg> {
    const open = this.open;
    const [width] = this.viewport;
    const prompt = this.prompt.render<Msg>(width, (message) => ({
      kind: "prompt",
      message,
    }));
    if (!open) {
      return prompt;
    }
    const { anchor } = open;
    // Under the button, its right edge at the button's, and on the
    // screen.
    const right = Math.max(
      PANEL_MARGIN,
      width - (anchor.x + anchor.width) + PANEL_MARGIN / 2,
    );
    const top = Math.max(
      PANEL_MARGIN / 2,
      anchor.y + anchor.height + PANEL_MARGIN / 2,
    );
    // A tap anywhere but on the panel closes the system menu.
    const scrimStyle = {
      background: SCRIM_COLOR,
      pressedBackground: SCRIM_COLOR,
      text: SCRIM_COLOR,
    };
    const scrim = element<Msg>(
      new Button<Msg>("", scrimStyle, {
        onTap: { kind: "dismiss" },
        cornerRadius: 0,
      }),
      {
        sizing: Sizing.FILL,
      },
    );
    const place = element<Msg>(
      new Stack({
        padding: { left: PANEL_MARGIN, top, right, bottom: PANEL_MARGIN },
        horizontal: "end",
        vertical: "start",
      }),
      {
        sizing: Sizing.FILL,
        style: { pointerTransparent: true },
        children: new Keyed<Msg>([[String(open.serial), this.panel(open)]]),
      },
    );
    return element(
      new Keys<Msg>({ onKey: (event) => ({ kind: "key", event }) }),
      {
        sizing: Sizing.FILL,
        children: [prompt, scrim, place],
      },
    );
  }
}
