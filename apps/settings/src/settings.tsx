// The Settings app: every app's settings, and the system's, in one
// place (docs/unified-settings.md). At the left, the apps that declared
// settings; at the right, the settings of the one selected, each as a
// control: a toggle for a boolean, − and + and a slider for a number, a
// list of choices for a choice among few, a searchable list for a choice
// among many, a grid of cards for a choice whose choices have previews,
// the value alone for a choice of one, and a field for a string. A setting the user set has
// Reset, and each app's page ends with Restore Defaults. The system's
// page also takes the user's own OpenRouter API key, in a plain field,
// which the system keeps in memory for the connection and never says
// back; a choice that cannot be chosen now, as a model a public demo
// does not offer on the server's key, is shown grayed out with why.
//
// Below the apps is About: what WireOS is, and a link to its source on
// GitHub, which the display opens in a new window of the browser. The
// home screen shows the same link in its corner where the screen is wide
// enough; here it is on every screen.
//
// The app holds nothing of its own: it asks the system for each page,
// over the system channel with the permission settingsEditor, and asks
// again when it hears that a setting changed, whoever changed it.

import {
  type App,
  HorizontalAlignment,
  Insets,
  type View,
  type ViewportSize,
  hex,
  unreachable,
} from "viewwire";
import { views } from "viewwire/jsx";
import type {
  ApiKeyState,
  AppSettings,
  Preview,
  SettingInfo,
  SettingValue,
  SettingsApp,
  SettingsEditorArea,
} from "wireos";
import { Tap, previewView } from "./preview.tsx";
import { atFraction, fraction, shown, stepped } from "./values.ts";

export type Msg =
  | { readonly kind: "apps"; readonly apps: readonly SettingsApp[] }
  | { readonly kind: "select"; readonly app: string }
  | { readonly kind: "loaded"; readonly settings: AppSettings }
  | { readonly kind: "failed"; readonly why: string }
  | { readonly kind: "set"; readonly key: string; readonly value: SettingValue }
  | { readonly kind: "reset"; readonly key: string }
  | { readonly kind: "restore" }
  | { readonly kind: "changed"; readonly app: string }
  | { readonly kind: "draft"; readonly key: string; readonly text: string }
  | { readonly kind: "choose"; readonly key: string }
  | { readonly kind: "query"; readonly text: string }
  | { readonly kind: "page"; readonly page: Chooser["page"] }
  | { readonly kind: "more" }
  | { readonly kind: "closeChooser" }
  | { readonly kind: "back" }
  | { readonly kind: "about" }
  | { readonly kind: "keyDraft"; readonly text: string }
  | { readonly kind: "useKey" }
  | { readonly kind: "clearKey" };

/** The searchable list of a choice among many. */
interface Chooser {
  readonly key: string;
  readonly query: string;
  /** The choices that match, as far as they were fetched, and how many
   * match in all. */
  readonly page: {
    readonly choices: readonly string[];
    readonly total: number;
  };
}

const {
  Button,
  Column,
  Label,
  Row,
  Scroll,
  Slider,
  Stack,
  TextField,
  Toggle,
  Widget,
} = views<Msg>();

const WHITE = hex(0xffffff);
const TEXT = hex(0x1c1c1e);
const SECONDARY = hex(0x8e8e93);
const SEPARATOR = hex(0xe5e5ea);
const SIDEBAR = hex(0xf2f2f7);
const SELECTED = hex(0xdde8fb);
const ACCENT = hex(0x007aff);
const RED = hex(0xff3b30);
const FIELD = hex(0xeeeef2);
const PLAIN = {
  background: hex(0xf2f2f7),
  pressedBackground: hex(0xdcdce2),
  text: ACCENT,
};
const DANGER = { ...PLAIN, text: RED };
const ROW = { background: SIDEBAR, pressedBackground: SEPARATOR, text: TEXT };
const ROW_SELECTED = { ...ROW, background: SELECTED };
const UNAVAILABLE = {
  background: WHITE,
  pressedBackground: WHITE,
  text: SECONDARY,
};
const SEGMENT_SELECTED = {
  background: ACCENT,
  pressedBackground: hex(0x0062cc),
  text: WHITE,
};
const TOGGLE = { off: hex(0xe5e5ea), on: hex(0x34c759), knob: WHITE };
const SLIDER = { track: hex(0xe5e5ea), fill: ACCENT, knob: WHITE };

// The measures here are in logical pixels, picked near those of iOS's
// Settings app, which this one looks like; nothing was measured for
// them unless a comment says so.

/** The sizes of the text styles of iOS's Human Interface Guidelines: the
 * list's title, Title 2's 22; a pane's heading, Title 3's 20; a row,
 * Subheadline's 15; and smaller text, Caption 1's 12. */
const TITLE_FONT = { size: 22, weight: 700 } as const;
const HEADING_FONT = { size: 20, weight: 700 } as const;
const ROW_FONT = { size: 15 } as const;
const SMALL_FONT = { size: 12 } as const;

const FILL = { width: "fill", height: "fill" } as const;
const FILL_WIDTH = { width: "fill", height: "fit" } as const;
const SIDEBAR_WIDTH = 220;
/** The space around the list of apps, and between its title and the
 * list. */
const SIDEBAR_PADDING = 12;
const SIDEBAR_GAP = 8;
/** The space between two rows of the list of apps. */
const APP_ROW_GAP = 2;
/** The more space between the apps and About below them: picked to set
 * About apart, as iOS's Settings groups its rows. */
const ABOUT_GAP = 12;
/** The line between the two panes: a hairline. */
const PANE_SEPARATOR = 1;
/** The space between the parts of the settings' pane: the Back button,
 * the heading, an error, and the settings. */
const PANE_GAP = 10;
/** The space between two settings. */
const SETTING_GAP = 14;
/** The space between the lines of one setting, and under it. */
const SETTING_LINE_GAP = 6;
const SETTING_BOTTOM = 10;
/** The space between a setting's title and the controls beside it, and
 * between controls side by side. */
const CONTROL_GAP = 8;
const BUTTON_GAP = 6;
/** The width of a number's value between − and +: room for four digits
 * and a point of `ROW_FONT`. */
const VALUE_WIDTH = 56;
/** The corners of a text field. */
const FIELD_RADIUS = 8;
/** The space between a choice's title and the reason under it. */
const TITLE_GAP = 2;
/** The space between the lines of the chooser of a choice among many. */
const CHOOSER_GAP = 8;
/** The height of a row of the list of apps, and the space before its
 * name: a button's, with its padding of 8 above and below and 16 at the
 * sides. */
const APP_ROW_HEIGHT = 36;
export const APP_ROW_INSET = 16;
/** The widest the panel of the apps and their settings is: on a wider
 * screen it is centered on the backdrop, as the Calculator is, so that a
 * slider is not too long to drag. */
export const PANEL_WIDTH = 760;
const BACKDROP = hex(0xd1d1d6);
/** Narrower than this, one pane is shown at a time. */
export const NARROW = 640;
/** A choice among this many or fewer is a row of buttons, the one chosen
 * lit; one among this many more is listed; one among more is chosen from
 * a list with a search field. */
const SEGMENTED_CHOICES = 4;
const LISTED_CHOICES = 8;

/** Where WireOS's source is, which About links to: the same address as
 * `SOURCE_URL` of the launcher app's `launcher.ts`. */
export const SOURCE_URL = "https://github.com/wireos-dev/wireos";
/** The address as About shows it, without the scheme, as a browser's
 * address bar does. */
const SOURCE_TEXT = "github.com/wireos-dev/wireos";
/** What About says WireOS is, after the README's first sentence, in
 * lines that fit a phone's width: a label does not wrap. */
const ABOUT_LINES = [
  "WireOS runs apps in the cloud",
  "and shows them on your device.",
];

/** Whether `setting` is a choice of one, which has nothing to pick: it
 * shows its value, as the system's model does until others are tried. */
function onlyChoice(setting: SettingInfo): boolean {
  return setting.enum?.length === 1 && setting.enumPreviews === undefined;
}
const CHECK = "\u2713";
/** A list of choices: a rounded group of rows, as in iOS's Settings,
 * each this far from the group's edges, with a hairline between two
 * that starts where their text does. */
const GROUP_RADIUS = 10;
const GROUP = { backgroundColor: SIDEBAR, cornerRadius: GROUP_RADIUS } as const;
const GROUP_ROW_PADDING = Insets.symmetric(14, 10);
const GROUP_SEPARATOR = hex(0xd8d8de);
/** The height of the hairline between two rows of a group. */
const GROUP_SEPARATOR_HEIGHT = 1;
/** The check mark of the choice chosen: 17, semibold, iOS's Headline. */
const CHECK_FONT = { size: 17, weight: 600 } as const;
/** The padding of the settings' pane, on each side. */
const PANE_PADDING = 16;
/** The cards of choices with previews: none narrower than this, this
 * far apart, and the one chosen ringed this thick. */
const CARD_WIDTH = 150;
const CARD_GAP = 12;
const CARD_RING = 3;
/** The space between a card's preview and its title, and the more space
 * between two rows of cards than between two cards of a row, for the
 * title. */
const CARD_TITLE_GAP = 6;
const CARD_ROW_EXTRA = 4;
/** A card's corners: a group's. Its preview's corners are as much less as
 * the ring is thick, so that the ring is as thick at the corners. */
const CARD_RADIUS = GROUP_RADIUS;

export interface SettingsOptions {
  /** The app whose settings are shown first, as when the Settings app
   * is opened from an app's system menu. */
  readonly app?: string;
}

/** The Settings app over `editor`, the system's every setting. */
export class SettingsAppView implements App<Msg> {
  private apps: readonly SettingsApp[] = [];
  private selected: string | undefined;
  private settings: AppSettings | undefined;
  private error: string | undefined;
  /** What is typed in a string's field and not yet set. */
  private drafts = new Map<string, string>();
  private chooser: Chooser | undefined;
  /** The OpenRouter API key being typed. */
  private keyDraft = "";
  /** The width of the viewport; until the display says it, that of a
   * small tablet held sideways, picked so that the first frame has both
   * panes. */
  private width = 800;
  /** Which pane a narrow screen shows. */
  private pane: "apps" | "settings" = "apps";
  /** Whether About is shown in place of an app's settings. */
  private about = false;
  private send: (message: Msg) => void = () => {};

  constructor(
    readonly editor: SettingsEditorArea,
    options: SettingsOptions = {},
  ) {
    this.selected = options.app;
    if (options.app !== undefined) {
      this.pane = "settings";
    }
  }

  connect(send: (message: Msg) => void): void {
    this.send = send;
    this.editor.onChanged((app) => send({ kind: "changed", app }));
    this.ask(this.editor.apps(), (apps) => ({ kind: "apps", apps }));
    if (this.selected !== undefined) {
      this.load(this.selected);
    }
  }

  viewportChanged(viewport: ViewportSize): void {
    this.width = viewport[0];
  }

  /** Sends what `asked` gives, made a message by `then`, or the reason it
   * failed. */
  private ask<T>(
    asked: Promise<T>,
    then: (result: T) => Msg | undefined,
  ): void {
    asked.then(
      (result) => {
        const message = then(result);
        if (message !== undefined) {
          this.send(message);
        }
      },
      (error: unknown) =>
        this.send({
          kind: "failed",
          why: error instanceof Error ? error.message : String(error),
        }),
    );
  }

  private load(app: string): void {
    this.ask(this.editor.app(app), (settings) => ({
      kind: "loaded",
      settings,
    }));
  }

  private fetchChoices(chooser: Chooser, offset: number): void {
    const app = this.selected;
    if (app === undefined) {
      return;
    }
    this.ask(
      this.editor.choices(app, chooser.key, chooser.query, offset),
      (page) => {
        // A page of a query since replaced is not shown.
        if (
          this.chooser?.key !== chooser.key ||
          this.chooser.query !== chooser.query
        ) {
          return undefined;
        }
        const choices =
          offset === 0
            ? page.choices
            : [...this.chooser.page.choices, ...page.choices];
        return { kind: "page", page: { choices, total: page.total } };
      },
    );
  }

  update(message: Msg): void {
    switch (message.kind) {
      case "apps":
        this.apps = message.apps;
        if (this.selected === undefined && message.apps[0] !== undefined) {
          this.selected = message.apps[0].app;
          this.load(this.selected);
        }
        break;
      case "select":
        this.about = false;
        this.selected = message.app;
        this.settings = undefined;
        this.chooser = undefined;
        this.drafts.clear();
        this.error = undefined;
        this.pane = "settings";
        this.load(message.app);
        break;
      case "loaded":
        if (message.settings.app === this.selected) {
          this.settings = message.settings;
        }
        break;
      case "failed":
        this.error = message.why;
        break;
      case "set":
        this.change((app) =>
          this.editor.setFor(app, message.key, message.value),
        );
        if (this.chooser?.key === message.key) {
          this.chooser = undefined;
        }
        this.drafts.delete(message.key);
        break;
      case "reset":
        this.drafts.delete(message.key);
        this.change((app) => this.editor.resetFor(app, message.key));
        break;
      case "restore":
        this.drafts.clear();
        this.change((app) => this.editor.resetApp(app));
        break;
      case "changed":
        if (message.app === this.selected) {
          this.load(message.app);
        }
        break;
      case "draft":
        this.drafts.set(message.key, message.text);
        break;
      case "choose": {
        const chooser = {
          key: message.key,
          query: "",
          page: { choices: [], total: 0 },
        };
        this.chooser = chooser;
        this.fetchChoices(chooser, 0);
        break;
      }
      case "query":
        if (this.chooser !== undefined) {
          this.chooser = { ...this.chooser, query: message.text };
          this.fetchChoices(this.chooser, 0);
        }
        break;
      case "page":
        if (this.chooser !== undefined) {
          this.chooser = { ...this.chooser, page: message.page };
        }
        break;
      case "more":
        if (this.chooser !== undefined) {
          this.fetchChoices(this.chooser, this.chooser.page.choices.length);
        }
        break;
      case "closeChooser":
        this.chooser = undefined;
        break;
      case "back":
        this.pane = "apps";
        break;
      case "about":
        this.about = true;
        this.chooser = undefined;
        this.pane = "settings";
        break;
      case "keyDraft":
        this.keyDraft = message.text;
        break;
      case "useKey": {
        const key = this.keyDraft.trim();
        this.keyDraft = "";
        if (key !== "") {
          this.error = undefined;
          this.ask(this.editor.setApiKey(key), () => ({
            kind: "changed",
            app: "system",
          }));
        }
        break;
      }
      case "clearKey":
        this.error = undefined;
        this.ask(this.editor.clearApiKey(), () => ({
          kind: "changed",
          app: "system",
        }));
        break;
      default:
        unreachable(message);
    }
  }

  /** Asks the system to change a setting of the app selected. What it
   * changed is heard as an event, which loads the page again. */
  private change(asked: (app: string) => Promise<void>): void {
    if (this.selected === undefined) {
      return;
    }
    this.error = undefined;
    this.ask(asked(this.selected), () => undefined);
  }

  /** The width of the panel: the screen's, up to `PANEL_WIDTH`. */
  private panelWidth(): number {
    return Math.min(this.width, PANEL_WIDTH);
  }

  view(): View<Msg> {
    const narrow = this.panelWidth() < NARROW;
    const panes = narrow
      ? [this.pane === "apps" ? this.appsPane(true) : this.settingsPane(true)]
      : [this.appsPane(false), this.settingsPane(false)];
    return (
      <Stack sizing={FILL} style={{ backgroundColor: BACKDROP }}>
        <Row
          sizing={{ width: this.panelWidth(), height: "fill" }}
          gap={PANE_SEPARATOR}
          style={{ backgroundColor: SEPARATOR }}
        >
          {panes}
        </Row>
      </Stack>
    );
  }

  private appsPane(narrow: boolean): View<Msg> {
    return (
      <Column
        sizing={{ width: narrow ? "fill" : SIDEBAR_WIDTH, height: "fill" }}
        gap={SIDEBAR_GAP}
        padding={Insets.all(SIDEBAR_PADDING)}
        horizontal="start"
        style={{ backgroundColor: SIDEBAR }}
      >
        <Label font={TITLE_FONT} color={TEXT} sizing={FILL_WIDTH}>
          Settings
        </Label>
        <Scroll sizing={FILL}>
          <Column sizing={FILL_WIDTH} gap={APP_ROW_GAP}>
            {this.apps.map((app) =>
              this.sidebarRow(
                app.name,
                app.app === this.selected && !this.about && !narrow,
                { kind: "select", app: app.app },
              ),
            )}
            <Stack sizing={{ width: "fill", height: ABOUT_GAP }} />
            {this.sidebarRow("About", this.about && !narrow, {
              kind: "about",
            })}
          </Column>
        </Scroll>
      </Column>
    );
  }

  /** A row of the list at the left, which sends `onTap`. A button
   * centers its text, and a list's rows read from the left: the name is
   * a label over a button of no text, which the label lets presses
   * through to. */
  private sidebarRow(name: string, selected: boolean, onTap: Msg): View<Msg> {
    return (
      <Stack sizing={FILL_WIDTH} horizontal="start" vertical="center">
        <Button
          colors={selected ? ROW_SELECTED : ROW}
          onTap={onTap}
          sizing={{ width: "fill", height: APP_ROW_HEIGHT }}
          text=""
        />
        <Row
          padding={Insets.symmetric(APP_ROW_INSET, 0)}
          style={{ pointerTransparent: true }}
        >
          <Label
            font={ROW_FONT}
            color={TEXT}
            style={{ pointerTransparent: true }}
          >
            {name}
          </Label>
        </Row>
      </Stack>
    );
  }

  /** About: what WireOS is, and a row that links to its source, which
   * the display opens in a new window of the browser. */
  private aboutPane(narrow: boolean): View<Msg> {
    return (
      <Column
        sizing={FILL}
        gap={PANE_GAP}
        padding={Insets.all(PANE_PADDING)}
        horizontal="start"
        style={{ backgroundColor: WHITE }}
      >
        {narrow && (
          <Button colors={PLAIN} onTap={{ kind: "back" }}>
            ‹ Settings
          </Button>
        )}
        <Label font={HEADING_FONT} color={TEXT} sizing={FILL_WIDTH}>
          About
        </Label>
        <Column sizing={FILL_WIDTH} horizontal="start">
          {ABOUT_LINES.map((line) => (
            <Label font={ROW_FONT} color={SECONDARY} sizing={FILL_WIDTH}>
              {line}
            </Label>
          ))}
        </Column>
        <Row
          sizing={FILL_WIDTH}
          gap={CONTROL_GAP}
          padding={GROUP_ROW_PADDING}
          vertical="center"
          style={{ ...GROUP, link: SOURCE_URL }}
        >
          <Label font={ROW_FONT} color={TEXT} sizing={FILL_WIDTH}>
            Source Code
          </Label>
          <Label font={ROW_FONT} color={ACCENT}>
            {SOURCE_TEXT}
          </Label>
        </Row>
      </Column>
    );
  }

  private settingsPane(narrow: boolean): View<Msg> {
    if (this.about) {
      return this.aboutPane(narrow);
    }
    const settings = this.settings;
    const anySet = settings?.settings.some((setting) => setting.isSet) ?? false;
    const chosen = settings?.settings.find(
      (setting) => setting.key === this.chooser?.key,
    );
    const heading =
      settings?.name ??
      this.apps.find((app) => app.app === this.selected)?.name ??
      "";
    return (
      <Column
        sizing={FILL}
        gap={PANE_GAP}
        padding={Insets.all(PANE_PADDING)}
        horizontal="start"
        style={{ backgroundColor: WHITE }}
      >
        {narrow && (
          <Button colors={PLAIN} onTap={{ kind: "back" }}>
            ‹ Settings
          </Button>
        )}
        <Label font={HEADING_FONT} color={TEXT} sizing={FILL_WIDTH}>
          {heading}
        </Label>
        {this.error !== undefined && (
          <Label font={SMALL_FONT} color={RED} sizing={FILL_WIDTH}>
            {this.error}
          </Label>
        )}
        {settings !== undefined && chosen !== undefined && this.chooser ? (
          this.chooserView(chosen, this.chooser)
        ) : settings === undefined ? (
          <Label font={ROW_FONT} color={SECONDARY}>
            {this.selected === undefined ? "No App" : "Loading…"}
          </Label>
        ) : (
          <Scroll sizing={FILL}>
            <Column sizing={FILL_WIDTH} gap={SETTING_GAP} horizontal="start">
              {settings.settings.map((setting) => this.settingRow(setting))}
              {settings.apiKey !== undefined &&
                this.keyRow(settings.apiKey, settings.settings)}
              <Row sizing={FILL_WIDTH} horizontal="end">
                {anySet ? (
                  <Button colors={DANGER} onTap={{ kind: "restore" }}>
                    Restore Defaults
                  </Button>
                ) : (
                  <Label font={ROW_FONT} color={SECONDARY}>
                    Restore Defaults
                  </Label>
                )}
              </Row>
            </Column>
          </Scroll>
        )}
      </Column>
    );
  }

  /** A setting: its title and description, its control, and Reset. */
  private settingRow(setting: SettingInfo): View<Msg> {
    return (
      <Column
        sizing={FILL_WIDTH}
        gap={SETTING_LINE_GAP}
        horizontal="start"
        padding={{ left: 0, top: 0, right: 0, bottom: SETTING_BOTTOM }}
        style={{ backgroundColor: WHITE }}
      >
        <Row sizing={FILL_WIDTH} gap={CONTROL_GAP} vertical="center">
          <Label font={ROW_FONT} color={TEXT} sizing={FILL_WIDTH}>
            {setting.title}
          </Label>
          {setting.isSet && (
            <Button
              colors={PLAIN}
              font={SMALL_FONT}
              onTap={{ kind: "reset", key: setting.key }}
            >
              Reset
            </Button>
          )}
          {this.inlineControl(setting)}
        </Row>
        {setting.description !== undefined && (
          <Label font={SMALL_FONT} color={SECONDARY} sizing={FILL_WIDTH}>
            {setting.description}
          </Label>
        )}
        {this.blockControl(setting)}
      </Column>
    );
  }

  /** The control at the end of a setting's row, for one that fits there. */
  private inlineControl(setting: SettingInfo): View<Msg> | false {
    const { key, value } = setting;
    if (setting.type === "boolean") {
      return (
        <Toggle
          on={value === true}
          colors={TOGGLE}
          onChange={(on) => ({ kind: "set", key, value: on })}
        />
      );
    }
    if (setting.type === "integer" || setting.type === "number") {
      const down = stepped(setting, false);
      const up = stepped(setting, true);
      return (
        <Row gap={BUTTON_GAP} vertical="center">
          <Button
            colors={PLAIN}
            onTap={
              down === undefined ? undefined : { kind: "set", key, value: down }
            }
          >
            −
          </Button>
          <Label
            font={ROW_FONT}
            color={TEXT}
            alignment={HorizontalAlignment.CENTER}
            sizing={{ width: VALUE_WIDTH, height: "fit" }}
          >
            {shown(setting, value)}
          </Label>
          <Button
            colors={PLAIN}
            onTap={
              up === undefined ? undefined : { kind: "set", key, value: up }
            }
          >
            +
          </Button>
        </Row>
      );
    }
    if (setting.enumPreviews !== undefined || onlyChoice(setting)) {
      return (
        <Label font={ROW_FONT} color={SECONDARY}>
          {shown(setting, value)}
        </Label>
      );
    }
    if (setting.choiceCount !== undefined) {
      return (
        <Button colors={PLAIN} onTap={{ kind: "choose", key }}>
          {`${shown(setting, value)} ›`}
        </Button>
      );
    }
    return false;
  }

  /** The control under a setting's row, for one that needs the width. */
  private blockControl(setting: SettingInfo): View<Msg> | false {
    const { key } = setting;
    if (setting.type === "integer" || setting.type === "number") {
      const at = fraction(setting);
      return (
        at !== undefined && (
          <Slider
            value={at}
            colors={SLIDER}
            onChange={(moved) => ({
              kind: "set",
              key,
              value: atFraction(setting, moved),
            })}
            sizing={FILL_WIDTH}
          />
        )
      );
    }
    if (setting.type !== "string" || onlyChoice(setting)) {
      return false;
    }
    if (setting.enum !== undefined && setting.enumPreviews !== undefined) {
      return this.cards(setting, setting.enum, setting.enumPreviews);
    }
    if (
      setting.enum !== undefined &&
      setting.enum.length <= SEGMENTED_CHOICES
    ) {
      return (
        <Row sizing={FILL_WIDTH} gap={BUTTON_GAP}>
          {setting.enum.map((choice) =>
            setting.unavailable?.includes(choice) === true &&
            setting.value !== choice ? (
              <Button colors={UNAVAILABLE} font={ROW_FONT}>
                {`${shown(setting, choice)} (${setting.unavailableNote ?? "unavailable"})`}
              </Button>
            ) : (
              <Button
                colors={setting.value === choice ? SEGMENT_SELECTED : PLAIN}
                font={ROW_FONT}
                onTap={{ kind: "set", key, value: choice }}
              >
                {shown(setting, choice)}
              </Button>
            ),
          )}
        </Row>
      );
    }
    if (setting.enum !== undefined && setting.enum.length <= LISTED_CHOICES) {
      return this.choiceGroup(setting, setting.enum);
    }
    if (setting.enum !== undefined || setting.choiceCount !== undefined) {
      return (
        setting.enum !== undefined && (
          <Button colors={PLAIN} onTap={{ kind: "choose", key }}>
            {`${shown(setting, setting.value)} ›`}
          </Button>
        )
      );
    }
    const draft = this.drafts.get(key);
    const text = draft ?? String(setting.value);
    return (
      <Row sizing={FILL_WIDTH} gap={BUTTON_GAP} vertical="center">
        <TextField
          text={text}
          font={ROW_FONT}
          color={TEXT}
          onChange={(typed) => ({ kind: "draft", key, text: typed })}
          onSubmit={(typed) => ({ kind: "set", key, value: typed })}
          sizing={FILL_WIDTH}
          style={{ backgroundColor: FIELD, cornerRadius: FIELD_RADIUS }}
        />
        {draft !== undefined && draft !== setting.value && (
          <Button colors={PLAIN} onTap={{ kind: "set", key, value: draft }}>
            Set
          </Button>
        )}
      </Row>
    );
  }

  /** The width the settings' pane has for what it shows. */
  private paneWidth(): number {
    const panel = this.panelWidth();
    const pane =
      panel < NARROW ? panel : panel - SIDEBAR_WIDTH - PANE_SEPARATOR;
    return Math.max(pane - 2 * PANE_PADDING, CARD_WIDTH);
  }

  /** The choices of a setting as cards, each its preview with its title
   * under it, as many in a row as the pane holds; the one chosen is
   * ringed. */
  private cards(
    setting: SettingInfo,
    choices: readonly string[],
    previews: readonly Preview[],
  ): View<Msg> {
    const width = this.paneWidth();
    const columns = Math.max(
      1,
      Math.floor((width + CARD_GAP) / (CARD_WIDTH + CARD_GAP)),
    );
    const card = Math.floor((width - CARD_GAP * (columns - 1)) / columns);
    const rows: View<Msg>[] = [];
    for (let start = 0; start < choices.length; start += columns) {
      rows.push(
        <Row sizing={FILL_WIDTH} gap={CARD_GAP}>
          {choices.slice(start, start + columns).map((choice, index) => {
            const chosen = setting.value === choice;
            return (
              <Widget
                widget={
                  new Tap<Msg>({ kind: "set", key: setting.key, value: choice })
                }
                sizing={{ width: card, height: "fit" }}
              >
                <Column
                  sizing={{ width: card, height: "fit" }}
                  gap={CARD_TITLE_GAP}
                >
                  <Stack
                    padding={Insets.all(CARD_RING)}
                    style={{
                      backgroundColor: chosen ? ACCENT : SEPARATOR,
                      cornerRadius: CARD_RADIUS,
                    }}
                  >
                    {previewView(
                      previews[start + index] ?? [],
                      card - 2 * CARD_RING,
                      CARD_RADIUS - CARD_RING,
                    )}
                  </Stack>
                  <Label
                    font={SMALL_FONT}
                    color={chosen ? ACCENT : TEXT}
                    alignment={HorizontalAlignment.CENTER}
                    sizing={FILL_WIDTH}
                  >
                    {shown(setting, choice)}
                  </Label>
                </Column>
              </Widget>
            );
          })}
        </Row>,
      );
    }
    return (
      <Column sizing={FILL_WIDTH} gap={CARD_GAP + CARD_ROW_EXTRA}>
        {rows}
      </Column>
    );
  }

  /** The user's own OpenRouter API key: whose key is used, and a field
   * to give one, or Remove for the one given. The field shows what is
   * typed, as any field does; once given, the key never comes back from
   * the system, and the row says only that it is in use. */
  private keyRow(
    state: ApiKeyState,
    settings: readonly SettingInfo[],
  ): View<Msg> {
    const locked = settings.some(
      (setting) => (setting.unavailable?.length ?? 0) > 0,
    );
    // Short lines, each a label, since a label does not wrap.
    const lines = [
      state.own
        ? "Your key is in use for this connection."
        : state.server
          ? "The server's key is in use."
          : "There is no key: the AI agent is off until you give one.",
      "Yours is kept in memory for this connection only:",
      "never saved, and gone when the page is reloaded.",
      ...(locked && !state.own ? ["With it, every model can be chosen."] : []),
    ];
    const draft = this.keyDraft;
    return (
      <Column
        sizing={FILL_WIDTH}
        gap={SETTING_LINE_GAP}
        horizontal="start"
        padding={{ left: 0, top: 0, right: 0, bottom: SETTING_BOTTOM }}
      >
        <Label font={ROW_FONT} color={TEXT} sizing={FILL_WIDTH}>
          Use My Own OpenRouter API Key
        </Label>
        {lines.map((line) => (
          <Label font={SMALL_FONT} color={SECONDARY} sizing={FILL_WIDTH}>
            {line}
          </Label>
        ))}
        {state.own ? (
          <Row sizing={FILL_WIDTH} gap={BUTTON_GAP} vertical="center">
            <Label font={ROW_FONT} color={SECONDARY} sizing={FILL_WIDTH}>
              Your own key
            </Label>
            <Button colors={DANGER} onTap={{ kind: "clearKey" }}>
              Remove
            </Button>
          </Row>
        ) : (
          <Row sizing={FILL_WIDTH} gap={BUTTON_GAP} vertical="center">
            <TextField
              text={draft}
              placeholder="sk-or-v1-…"
              font={ROW_FONT}
              color={TEXT}
              onChange={(typed) => ({ kind: "keyDraft", text: typed })}
              onSubmit={() => ({ kind: "useKey" })}
              sizing={FILL_WIDTH}
              style={{ backgroundColor: FIELD, cornerRadius: FIELD_RADIUS }}
            />
            {draft.trim() !== "" && (
              <Button colors={PLAIN} onTap={{ kind: "useKey" }}>
                Use
              </Button>
            )}
          </Row>
        )}
      </Column>
    );
  }

  /** The choices of a setting as a rounded group of rows. */
  private choiceGroup(
    setting: SettingInfo,
    choices: readonly string[],
  ): View<Msg> {
    const rows: View<Msg>[] = [];
    for (const [index, choice] of choices.entries()) {
      if (index > 0) {
        rows.push(
          <Row
            sizing={FILL_WIDTH}
            padding={{
              left: GROUP_ROW_PADDING.left,
              top: 0,
              right: 0,
              bottom: 0,
            }}
          >
            <Stack
              sizing={{ width: "fill", height: GROUP_SEPARATOR_HEIGHT }}
              style={{ backgroundColor: GROUP_SEPARATOR }}
            />
          </Row>,
        );
      }
      rows.push(this.choiceRow(setting, choice));
    }
    return (
      <Column sizing={FILL_WIDTH} style={GROUP}>
        {rows}
      </Column>
    );
  }

  /** A choice of a setting: its title at the start, and a check at the
   * end if it is the value; grayed out, with why under the title, and
   * nothing to tap, if it cannot be chosen now. */
  private choiceRow(setting: SettingInfo, choice: string): View<Msg> {
    const checked = setting.value === choice;
    const unavailable =
      setting.unavailable?.includes(choice) === true && !checked;
    const row = (
      <Row
        sizing={FILL_WIDTH}
        gap={CONTROL_GAP}
        vertical="center"
        padding={GROUP_ROW_PADDING}
      >
        <Column sizing={FILL_WIDTH} gap={TITLE_GAP} horizontal="start">
          <Label font={ROW_FONT} color={unavailable ? SECONDARY : TEXT}>
            {shown(setting, choice)}
          </Label>
          {unavailable && (
            <Label font={SMALL_FONT} color={SECONDARY}>
              {setting.unavailableNote ?? "unavailable"}
            </Label>
          )}
        </Column>
        {checked && (
          <Label font={CHECK_FONT} color={ACCENT}>
            {CHECK}
          </Label>
        )}
      </Row>
    );
    if (unavailable) {
      return row;
    }
    return (
      <Widget
        widget={new Tap<Msg>({ kind: "set", key: setting.key, value: choice })}
        sizing={FILL_WIDTH}
      >
        {row}
      </Widget>
    );
  }

  /** The list of a choice among many, with its search field. */
  private chooserView(setting: SettingInfo, chooser: Chooser): View<Msg> {
    const { choices, total } = chooser.page;
    return (
      <Column sizing={FILL} gap={CHOOSER_GAP} horizontal="start">
        <Label font={ROW_FONT} color={TEXT} sizing={FILL_WIDTH}>
          {`${setting.title}: ${shown(setting, setting.value)}`}
        </Label>
        <Row sizing={FILL_WIDTH} gap={BUTTON_GAP} vertical="center">
          <TextField
            text={chooser.query}
            placeholder="Search"
            font={ROW_FONT}
            color={TEXT}
            onChange={(typed) => ({ kind: "query", text: typed })}
            sizing={FILL_WIDTH}
            style={{ backgroundColor: FIELD, cornerRadius: FIELD_RADIUS }}
          />
          <Button colors={PLAIN} onTap={{ kind: "closeChooser" }}>
            Done
          </Button>
        </Row>
        <Label font={SMALL_FONT} color={SECONDARY}>
          {total === 1 ? "1 choice" : `${total} choices`}
        </Label>
        <Scroll sizing={FILL}>
          <Column sizing={FILL_WIDTH} gap={CHOOSER_GAP}>
            {this.choiceGroup(setting, choices)}
            {choices.length < total && (
              <Button colors={PLAIN} onTap={{ kind: "more" }}>
                {`Show More (${total - choices.length})`}
              </Button>
            )}
          </Column>
        </Scroll>
      </Column>
    );
  }
}
