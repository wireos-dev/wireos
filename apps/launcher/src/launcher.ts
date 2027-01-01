// The launcher app: the home screen, a grid of app icons. Tapping an
// icon asks the system to open the app, which the launcher service
// draws above the home screen, with its bar and the copy of the icon
// that grows into it.
//
// Apps that the system keeps in a folder are in one, as on a tablet:
// its icon shows a small tile for each app in it, and tapping it opens a
// panel with their icons over the dimmed home screen. A tap outside the
// panel closes it. The folder stays open under an app opened from it, so
// Home returns to it.
//
// While an app opens, the home screen comes toward the display and
// fades, centered on the app's icon, as if the display were flying into
// it, and it comes back when the app closes.
//
// Behind the icons is a photo of Mount Fuji over Lake Kawaguchi, by
// Justin Chuang under CC BY 4.0, which the server downloads (its
// `remote_images.rs` credits it). Nothing moves behind the icons: the
// glowing particles that drifted over the night sky of the photo before
// it are shown by the system UI now, and only while the AI agent works,
// rising out of its field.
//
// At the bottom right, over the photo, is a link to WireOS's source on
// GitHub, which the display opens in a new window of the browser. On a
// phone there is no room for it, and the Settings app's About has it.

import {
  type App,
  type CubicBezier,
  HorizontalAlignment,
  IDENTITY,
  Insets,
  Keyed,
  Label,
  type Rect,
  Sizing,
  Stack,
  type Style,
  type Transition,
  type View,
  type ViewportSize,
  element,
  frosted,
  hex,
  linearGradient,
  rgba,
  unreachable,
} from "viewwire";
import type { AppInfo, AppsArea, AppsEvent, OpenApp } from "wireos";
import { Icon, type IconMsg } from "./icon.ts";
import {
  type Item,
  appOf,
  folderIconRect,
  homeItems,
  tileRect,
} from "./items.ts";
import {
  type Metrics,
  fit,
  folderPanel,
  homeTransform,
  metrics,
  showsSourceLink,
} from "./layout.ts";
import {
  type CloseFolder,
  FolderPanel,
  FolderScreen,
  HomeScreen,
  Screen,
  SourceLinkCorner,
} from "./screens.ts";

/** The deep blue of the photo's sky, sampled at its top, so that the
 * screen does not change much when the photo comes. */
const BACKGROUND_COLOR = 0x2f5f9f;
/** The photo of Mount Fuji behind everything, which the display
 * downloads from the server; until it has, the background color shows. */
export const BACKGROUND_IMAGE = "/images/fuji.jpg";
/** How long the service takes to open and to close an app, which the
 * home screen moves with: the same as `OPEN_MS` and `CLOSE_MS` of the
 * launcher service's `service/mod.rs`. */
export const OPEN_MS = 420;
export const CLOSE_MS = 360;
/** Fast at first and settling gently, like something thrown into
 * place. */
const ZOOM_EASING: CubicBezier = { x1: 0.2, y1: 0.9, x2: 0.3, y2: 1.0 };
/** How much the home screen grows toward the display as an app opens:
 * picked to be seen without the icons leaving the screen. */
export const HOME_ZOOM = 1.15;
/** An open folder's panel: frosted white glass over the dimmed home
 * screen, which blurs the icons and the photo behind it. */
const FOLDER_PANEL_COLOR = rgba(1, 1, 1, 0.16);
/** The radius of the panel's blur, in logical pixels: picked so that the
 * icons behind it are shapes of color, as behind iPadOS's folder. */
export const FOLDER_PANEL_BLUR = 24;
/** The dimming of the home screen behind an open folder: picked so that
 * the panel stands out. */
const FOLDER_SCRIM_COLOR = rgba(0, 0, 0, 0.45);
/** The radius of a folder panel's corners and the size of its name's
 * font, as fractions of a tile's size: picked to look like iPadOS's
 * open folder. */
const FOLDER_PANEL_RADIUS = 0.36;
const FOLDER_TITLE_FONT_SIZE = 0.34;
/** How long a folder takes to open and to close: picked a little shorter
 * than opening an app, `OPEN_MS`, since less moves. */
export const FOLDER_MS = 320;
/** A shade over the top of the photo, black at `SCRIM_TOP_OPACITY` at
 * the top and clear at `SCRIM_END`, a share of the screen's height, so
 * that the white labels of the first rows stand out on the sky, as iOS
 * shades a bright wallpaper under its status bar. It replaces the dark
 * vignette that the night sky of the photo before had at its edges,
 * which made the corners of a daytime sky look dull. Picked by eye. */
const SCRIM_TOP_OPACITY = 0.22;
const SCRIM_END = 0.55;

/** Where WireOS's source is, which the link at the bottom right opens:
 * the same address as `SOURCE_URL` of the Settings app's About. */
export const SOURCE_URL = "https://github.com/wireos-dev/wireos";
/** What the link says. */
export const SOURCE_LINK_TEXT = "GitHub";
/** The link's text: white, a little smaller than an icon's label on a
 * wide screen, 14, so that it does not compete with the icons. Picked
 * by eye. */
const SOURCE_LINK_FONT_SIZE = 12;
/** A dark, translucent capsule behind the link's text, so that it reads
 * on the reeds and the sky alike, and shows where to tap. Not frosted:
 * a blur costs the display an image of what is beneath, for a few
 * letters. Picked by eye. */
const SOURCE_LINK_BACKGROUND = rgba(0, 0, 0, 0.45);
/** The space around the link's text inside its capsule. Picked so that
 * the capsule is about 28 high, a target that a finger can still hit. */
const SOURCE_LINK_PADDING = Insets.symmetric(12, 6);
/** A radius larger than half the capsule's height, which the display
 * draws as half of it, so that the ends are round whatever the height
 * (protocol.md, "Corner radius"). */
const CAPSULE_RADIUS = 1000;

/** What the launcher app's widgets and the system send it. */
export type Msg =
  | IconMsg
  | CloseFolder
  /** The system gave the apps a user can open, and which is open. */
  | {
      readonly kind: "listed";
      readonly apps: readonly AppInfo[];
      readonly open?: OpenApp | undefined;
    }
  /** The system would not open the app that was asked for. */
  | { readonly kind: "refused"; readonly asked: Asked }
  /** What became of an app. */
  | { readonly kind: "event"; readonly event: AppsEvent };

/** A request to open an app that is not answered yet, or was refused. */
export interface Asked {
  /** Which app. */
  readonly id: string;
  /** Whether the system has said, since it was asked, that the app
   * opened. */
  opened: boolean;
}

/** The apps of `item` that cannot be started, by their ids. */
function unavailableIds(item: Item): string {
  const apps = item.kind === "app" ? [item.app] : item.apps;
  const unavailable = apps.filter((app) => app.unavailable !== undefined);
  return unavailable.map((app) => app.id).join(",");
}

function zoom(durationMs: number): Transition {
  return { durationMs, easing: ZOOM_EASING };
}

/** The home screen, as a view of which app is open. */
export class Launcher implements App<Msg> {
  private viewport: ViewportSize = [0, 0];
  /** The icons on the home screen; none until the system has listed the
   * apps. */
  private items: readonly Item[] = [];
  /** The app that is open, and whether it is shrinking back into its
   * icon. An app counts as open from the moment its icon is tapped. */
  private slot: { readonly id: string; readonly closing: boolean } | undefined;
  /** The last app opened: the home screen zooms about its icon, also
   * after it closes. */
  private last: string | undefined;
  /** The folder that is open, if one is. It stays open under an app
   * opened from it, so that Home returns to it. */
  private openFolder: string | undefined;
  /** The requests to open an app that are not answered yet, or whose
   * refusal is not handled yet. */
  private readonly asked = new Set<Asked>();
  /** Whether the last message undid an opening that the system
   * refused: what had begun to fly returns as it does when an app
   * closes. */
  private undone = false;
  /** What the system said became of an app before the list was
   * answered; `undefined` once it is. */
  private early: AppsEvent[] | undefined = [];
  private send: (message: Msg) => void = () => {};

  /** A launcher app that asks `area`, the area `apps` of the system
   * channel, for the apps and to open one. */
  constructor(private readonly area: AppsArea) {}

  /** The app that is open and not closing, if any. */
  get running(): string | undefined {
    return this.slot && !this.slot.closing ? this.slot.id : undefined;
  }

  /** Whether an app is shrinking back into its icon. */
  get closing(): boolean {
    return this.slot?.closing ?? false;
  }

  /** The folder that is open, if one is. */
  get folder(): string | undefined {
    return this.openFolder;
  }

  connect(send: (message: Msg) => void): void {
    this.send = send;
    this.area.onEvent((event) => send({ kind: "event", event }));
    this.list();
  }

  /** Asks the system for the apps, again when they changed. */
  private list(): void {
    this.area.list().then(
      ({ apps, open }) => this.send({ kind: "listed", apps, open }),
      (error: unknown) =>
        console.error(`launcher: cannot list the apps: ${error}`),
    );
  }

  viewportChanged(viewport: ViewportSize): void {
    this.viewport = viewport;
    this.tellIcon();
  }

  /** Tells the system where the icon of the app in the slot is: the
   * service draws the copy of the icon where it was told. */
  private tellIcon(): void {
    const icon = this.slot && this.tile(this.slot.id);
    if (this.slot && icon) {
      this.area.setIcon(this.slot.id, icon).catch(() => {
        // The app has closed since: there is no icon to move.
      });
    }
  }

  /**
   * Takes up where the system is, when the list is answered. An app can
   * be open already, if this launcher app was started again under it:
   * the home screen is then as it is under an open app, with the folder
   * of the app open, and the system is told where the app's icon is.
   *
   * The events that came before the list are followed after it. Those
   * the system sent before the list lead to what the list says, and
   * those it sent after are newer: a response is handled later than an
   * event that arrived just behind it.
   */
  private adopt(open: OpenApp | undefined): void {
    if (open && this.tile(open.id)) {
      this.slot = open;
      this.last = open.id;
    }
    for (const event of this.early ?? []) {
      this.follow(event);
    }
    this.early = undefined;
    const id = this.slot?.id;
    const inFolder = (app: AppInfo) => app.id === id;
    for (const item of this.items) {
      if (item.kind === "folder" && item.apps.some(inFolder)) {
        this.openFolder = item.name;
      }
    }
    this.tellIcon();
  }

  update(message: Msg): void {
    this.undone = false;
    switch (message.kind) {
      case "listed":
        this.items = homeItems(message.apps);
        this.adopt(message.open);
        break;
      case "open":
        this.open(message.id);
        break;
      case "openFolder":
        this.openFolder = message.name;
        break;
      case "closeFolder":
        this.openFolder = undefined;
        break;
      case "refused":
        this.asked.delete(message.asked);
        // An app the system said opened is open, whoever asked: the
        // user may have opened it again from the copy of its icon,
        // which is the service's, as this request was on its way.
        if (!message.asked.opened && this.running === message.asked.id) {
          this.slot = undefined;
          this.undone = true;
        }
        break;
      case "event":
        if (this.early) {
          this.early.push(message.event);
        } else {
          this.follow(message.event);
        }
        break;
      default:
        unreachable(message);
    }
  }

  /** Asks the system to open app `id`, unless one is running, and takes
   * it for open at once. An app still closing goes at once: only one app
   * is open. */
  private open(id: string): void {
    const icon = this.tile(id);
    if (this.running !== undefined || !icon) {
      return;
    }
    // The system refuses it and shows why, over everything, the bar
    // and the system UI included, so it is not taken for open here.
    // The list is asked for again either way, since the app may have
    // become available, as when its image was built since: then the
    // system says it opened, and it is followed as any app is.
    const app = appOf(this.items, id);
    if (app?.unavailable !== undefined) {
      this.area.open(id, icon).then(
        () => this.list(),
        () => this.list(),
      );
      return;
    }
    this.slot = { id, closing: false };
    this.last = id;
    // Kept until the answer is handled here, in its turn after the
    // events that came before it.
    const asked: Asked = { id, opened: false };
    this.asked.add(asked);
    this.area.open(id, icon).then(
      () => this.asked.delete(asked),
      () => this.send({ kind: "refused", asked }),
    );
  }

  /** Follows what the system says became of an app. */
  private follow({ kind, id }: AppsEvent): void {
    switch (kind) {
      case "opened":
        for (const asked of this.asked) {
          asked.opened ||= asked.id === id;
        }
        if (this.tile(id)) {
          this.slot = { id, closing: false };
          this.last = id;
        }
        break;
      case "closing":
        if (this.slot?.id === id) {
          this.slot = { id, closing: true };
        }
        break;
      case "closed":
        // An app opened again since stays.
        if (this.slot?.id === id && this.slot.closing) {
          this.slot = undefined;
        }
        break;
      case "changed":
        // An app was added or replaced: the list says which are there.
        this.list();
        break;
      default:
        unreachable(kind);
    }
  }

  /** Where the tile of app `id`'s icon is. */
  private tile(id: string): Rect | undefined {
    return tileRect(this.viewport, this.items, id);
  }

  /** The transform that zooms a screen about the icon of the last app
   * opened, while an app runs. */
  private zoomed(): Style["transform"] {
    const tile = this.last === undefined ? undefined : this.tile(this.last);
    const scale = this.running === undefined ? 1 : HOME_ZOOM;
    return tile && homeTransform(this.viewport, tile, scale);
  }

  /** The home screen, which comes toward the display as it fades while
   * an app runs, centered on the app's icon. */
  private home(): View<Msg> {
    const running = this.running !== undefined;
    const transform = this.zoomed();
    return element(new HomeScreen(), {
      sizing: Sizing.FILL,
      style: transform ? { transform, opacity: running ? 0 : 1 } : {},
      animate: zoom(running ? OPEN_MS : CLOSE_MS),
      children: this.icons(
        this.items.map((item, order) => [item, order] as const),
      ),
    });
  }

  /** The icons of `items`, each with its order, at the size the
   * viewport gives them. An icon is keyed by its size, so that icons
   * of another size, after the screen turned, are made anew, and by
   * which of its apps cannot be started, so that an icon is grayed out
   * or in color again when the list says so. */
  private icons(items: readonly (readonly [Item, number])[]): Keyed<Msg> {
    const m: Metrics = metrics(this.viewport);
    return new Keyed(
      items.map(([item, order]) => [
        `${m.tile}/${order}/${unavailableIds(item)}`,
        new Icon(item, order, m),
      ]),
    );
  }

  /**
   * An open folder, over the home screen, which it dims: its name, and
   * below it a panel with the icons of its apps, which grows out of the
   * folder's icon and shrinks back into it. While an app runs it comes
   * toward the display and fades as the home screen does, so that Home
   * returns to the open folder.
   */
  private folderScreen(name: string, apps: readonly AppInfo[]): View<Msg> {
    const running = this.running !== undefined;
    const open = this.openFolder === name;
    const style: Style = {
      backgroundColor: FOLDER_SCRIM_COLOR,
      opacity: open && !running ? 1 : 0,
      transform: open ? this.zoomed() : undefined,
    };
    const returning = this.slot !== undefined || this.undone;
    const duration = running ? OPEN_MS : returning ? CLOSE_MS : FOLDER_MS;
    const closed = fit(
      folderPanel(this.viewport, apps.length),
      folderIconRect(this.viewport, this.items, name),
    );
    const { tile } = metrics(this.viewport);
    const titleFont = FOLDER_TITLE_FONT_SIZE * tile;
    const title = new Label(name, {
      font: { family: "sans-serif", size: titleFont, weight: 600 },
      alignment: HorizontalAlignment.CENTER,
      color: hex(0xffffff),
    });
    const panel = element<Msg>(new FolderPanel(), {
      style: {
        ...frosted({ blur: FOLDER_PANEL_BLUR, tint: FOLDER_PANEL_COLOR }),
        cornerRadius: FOLDER_PANEL_RADIUS * tile,
        transform: open ? IDENTITY : closed,
      },
      animate: zoom(FOLDER_MS),
      children: this.icons(
        apps.map((app, order) => [{ kind: "app", app }, order] as const),
      ),
    });
    return element(new FolderScreen(apps.length), {
      sizing: Sizing.FILL,
      style,
      animate: zoom(duration),
      children: [title, panel],
    });
  }

  /** The link to WireOS's source at the bottom right, which fades with
   * the home screen while an app runs; none on a phone, and none until
   * the icons are drawn. */
  private sourceLink(): View<Msg> | false {
    if (!showsSourceLink(this.viewport) || this.items.length === 0) {
      return false;
    }
    const running = this.running !== undefined;
    const label = new Label(SOURCE_LINK_TEXT, {
      font: { family: "sans-serif", size: SOURCE_LINK_FONT_SIZE, weight: 500 },
      color: hex(0xffffff),
    });
    const capsule = element<Msg>(new Stack({ padding: SOURCE_LINK_PADDING }), {
      style: {
        backgroundColor: SOURCE_LINK_BACKGROUND,
        cornerRadius: CAPSULE_RADIUS,
        link: SOURCE_URL,
      },
      children: label,
    });
    return element(new SourceLinkCorner(), {
      sizing: Sizing.FILL,
      style: { pointerTransparent: true, opacity: running ? 0 : 1 },
      animate: zoom(running ? OPEN_MS : CLOSE_MS),
      children: capsule,
    });
  }

  /** The photo, shaded at the top, the icons, the link to WireOS's
   * source, and the open folder. */
  view(): View<Msg> {
    const folders = this.items.map(
      (item) =>
        item.kind === "folder" && this.folderScreen(item.name, item.apps),
    );
    return element(new Screen(), {
      style: {
        backgroundColor: hex(BACKGROUND_COLOR),
        backgroundImage: BACKGROUND_IMAGE,
        backgroundGradient: linearGradient(
          [0.5, 0],
          [0.5, SCRIM_END],
          [0, rgba(0, 0, 0, SCRIM_TOP_OPACITY)],
          [1, rgba(0, 0, 0, 0)],
        ),
      },
      children: [this.home(), this.sourceLink(), folders],
    });
  }
}
