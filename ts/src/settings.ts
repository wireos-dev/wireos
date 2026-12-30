// The area `settings` of the system channel: an app's own settings,
// which it declared in a file that comes with it, read and set through
// the system, and heard of when they change, as
// docs/unified-settings.md describes them. Also the area as the
// Settings app uses it, on every app's settings.

import { InvalidResult } from "./apps.ts";
import type { Requester } from "./system-channel.ts";

/** What a setting holds: JSON scalars only. */
export type SettingValue = boolean | number | string;

/** An app's settings by key, each with the type of its default. */
export type SettingValues = Readonly<Record<string, SettingValue>>;

/** What is called when a setting changes, with its key and value. */
export type SettingsHandler<T extends SettingValues> = <K extends keyof T>(
  key: K,
  value: T[K],
) => void;

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isScalar(value: unknown): value is SettingValue {
  return (
    typeof value === "boolean" ||
    typeof value === "string" ||
    (typeof value === "number" && Number.isFinite(value))
  );
}

/** The settings of an app: each key of `defaults`, with the value the
 * system gives it, or the default. The system checks every value
 * against the app's declaration; what it sends is checked again here,
 * and a value of another type than the default, or of a key the app
 * does not know, is dropped. */
export class Settings<T extends SettingValues> {
  private values: { -readonly [K in keyof T]: T[K] };
  private readonly handlers: SettingsHandler<T>[] = [];

  private constructor(
    private readonly channel: Requester | undefined,
    private readonly defaults: T,
  ) {
    this.values = { ...defaults };
    channel?.onEvent((method, params) => {
      const key = params["key"];
      if (method === "settings.changed" && typeof key === "string") {
        this.take(key, params["value"]);
      }
    });
  }

  /** The settings over `channel`, read once and then kept as they are
   * told to change. Without a channel, or if they cannot be read, the
   * defaults, which `set` changes for this app alone: as the app is
   * started outside WireOS, or in a test. */
  static async load<T extends SettingValues>(
    channel: Requester | undefined,
    defaults: T,
  ): Promise<Settings<T>> {
    const settings = new Settings(channel, defaults);
    if (channel) {
      try {
        const result = await channel.request("settings.get");
        const values = isObject(result) ? result["values"] : undefined;
        if (isObject(values)) {
          for (const [key, value] of Object.entries(values)) {
            settings.take(key, value, false);
          }
        }
      } catch (error) {
        console.error(`the settings could not be read: ${String(error)}`);
      }
    }
    return settings;
  }

  /** The defaults, set only for this app: no system channel. */
  static local<T extends SettingValues>(defaults: T): Settings<T> {
    return new Settings(undefined, defaults);
  }

  /** The value of `key`. */
  get<K extends keyof T>(key: K): T[K] {
    return this.values[key];
  }

  /** Sets `key` to `value`, for the user: the system checks it against
   * the declaration, keeps it, and tells the app. Rejected with a
   * `RequestError` if the declaration does not admit it. */
  async set<K extends keyof T & string>(key: K, value: T[K]): Promise<void> {
    if (this.channel) {
      await this.channel.request("settings.set", { key, value });
    }
    this.take(key, value);
  }

  /** Has `handler` called with each setting that changes from now on, by
   * the user in the Settings app or by `set`. */
  onChange(handler: SettingsHandler<T>): void {
    this.handlers.push(handler);
  }

  /** Takes `value` for `key`, if it is a key of the app's and of the
   * type of its default, and tells the handlers if it changed. */
  private take(key: string, value: unknown, tell = true): void {
    if (!Object.hasOwn(this.defaults, key) || !isScalar(value)) {
      return;
    }
    const known = key as keyof T;
    if (typeof value !== typeof this.defaults[known]) {
      return;
    }
    if (this.values[known] === value) {
      return;
    }
    this.values[known] = value as T[keyof T];
    if (tell) {
      for (const handler of [...this.handlers]) {
        try {
          handler(known, value as T[keyof T]);
        } catch (error) {
          console.error(`the handler of the setting ${key} failed:`, error);
        }
      }
    }
  }
}

/** An app with settings, as the Settings app lists it. */
export interface SettingsApp {
  readonly app: string;
  readonly name: string;
  /** `#rrggbb`. */
  readonly color: string;
}

/** An element of a preview: a rectangle, or a line of text whose box
 * has its top left corner at `at` and whose em size is `size`. x and
 * widths are fractions of the frame's width, y, heights, and sizes of
 * its height. Colors are `#rrggbb`. */
export type PreviewElement =
  | {
      readonly rect: readonly [number, number, number, number];
      readonly color: string;
    }
  | {
      readonly text: string;
      readonly at: readonly [number, number];
      readonly size: number;
      readonly font?: "monospace" | "sans-serif" | "serif";
      readonly color: string;
    };

/** The drawing a choice is shown with, in a frame of the aspect ratio
 * 4:3 (docs/unified-settings.md), as the system checked it. */
export type Preview = readonly PreviewElement[];

/** The width of a preview's frame over its height. */
export const PREVIEW_ASPECT = 4 / 3;

/** A setting as the Settings app shows it: its declaration, the value
 * it has, and whether the user set it. */
export interface SettingInfo {
  readonly key: string;
  readonly title: string;
  readonly description?: string;
  readonly type: "boolean" | "integer" | "number" | "string";
  readonly default: SettingValue;
  readonly value: SettingValue;
  readonly isSet: boolean;
  readonly minimum?: number;
  readonly maximum?: number;
  readonly step?: number;
  readonly maxLength?: number;
  /** The choices of a choice among few, with their titles. */
  readonly enum?: readonly string[];
  readonly enumTitles?: readonly string[];
  /** For each choice, the drawing it is shown with, if the app gave
   * them: the Settings app then shows the choices as cards. */
  readonly enumPreviews?: readonly Preview[];
  /** For a choice among many, which `choices` gives a page at a time:
   * how many there are, and the title of "". */
  readonly choiceCount?: number;
  readonly enumDefaultTitle?: string;
  /** The choices that are shown and cannot be chosen now, and why, as
   * the models a public demo does not offer on the server's key. */
  readonly unavailable?: readonly string[];
  readonly unavailableNote?: string;
}

/** Whose OpenRouter API key the model is asked with, as the system's
 * page says it: the user's own, for this connection, and whether the
 * server has one. Never the key itself. */
export interface ApiKeyState {
  readonly own: boolean;
  readonly server: boolean;
}

/** An app's settings. */
export interface AppSettings extends SettingsApp {
  readonly settings: readonly SettingInfo[];
  /** On the system's page only. */
  readonly apiKey?: ApiKeyState;
}

/** A page of the choices of a setting. */
export interface Choices {
  readonly choices: readonly string[];
  /** How many choices match the query in all. */
  readonly total: number;
}

const TYPES: ReadonlySet<string> = new Set([
  "boolean",
  "integer",
  "number",
  "string",
]);

function text(value: unknown, what: string): string {
  if (typeof value !== "string") {
    throw new InvalidResult(`${what} is not a string`);
  }
  return value;
}

function strings(value: unknown, what: string): readonly string[] {
  if (!Array.isArray(value) || !value.every((one) => typeof one === "string")) {
    throw new InvalidResult(`${what} is not a list of strings`);
  }
  return value as string[];
}

const COLOR = /^#[0-9a-fA-F]{6}$/;
const FONTS: ReadonlySet<unknown> = new Set([
  "monospace",
  "sans-serif",
  "serif",
]);

/** Whether `value` is `count` numbers from 0 to 1. */
function isFractions(value: unknown, count: number): boolean {
  return (
    Array.isArray(value) &&
    value.length === count &&
    value.every((one) => typeof one === "number" && one >= 0 && one <= 1)
  );
}

function previewElement(value: unknown, what: string): PreviewElement {
  if (!isObject(value) || typeof value["color"] !== "string") {
    throw new InvalidResult(`${what} has no color`);
  }
  if (!COLOR.test(value["color"])) {
    throw new InvalidResult(`${what} has the color ${value["color"]}`);
  }
  const color = value["color"];
  if (value["rect"] !== undefined) {
    if (!isFractions(value["rect"], 4)) {
      throw new InvalidResult(`${what} is not a rect in its frame`);
    }
    const [x, y, width, height] = value["rect"] as number[];
    return { rect: [x ?? 0, y ?? 0, width ?? 0, height ?? 0], color };
  }
  const size = value["size"];
  if (
    typeof value["text"] !== "string" ||
    !isFractions(value["at"], 2) ||
    typeof size !== "number" ||
    !(size > 0 && size <= 1) ||
    (value["font"] !== undefined && !FONTS.has(value["font"]))
  ) {
    throw new InvalidResult(`${what} is neither a rect nor a text`);
  }
  const [x, y] = value["at"] as number[];
  return {
    text: value["text"],
    at: [x ?? 0, y ?? 0],
    size,
    ...(value["font"] === undefined
      ? {}
      : { font: value["font"] as "monospace" | "sans-serif" | "serif" }),
    color,
  };
}

function previews(value: unknown, what: string): readonly Preview[] {
  if (!Array.isArray(value)) {
    throw new InvalidResult(`${what} is not a list`);
  }
  return value.map((preview, index) => {
    if (!Array.isArray(preview)) {
      throw new InvalidResult(`preview ${index + 1} of ${what} is not a list`);
    }
    return preview.map((element, at) =>
      previewElement(
        element,
        `element ${at + 1} of preview ${index + 1} of ${what}`,
      ),
    );
  });
}

function settingsApp(value: unknown): SettingsApp {
  if (!isObject(value)) {
    throw new InvalidResult("an app is not an object");
  }
  return {
    app: text(value["app"], "an app's id"),
    name: text(value["name"], "an app's name"),
    color: text(value["color"], "an app's color"),
  };
}

function settingInfo(value: unknown): SettingInfo {
  if (!isObject(value)) {
    throw new InvalidResult("a setting is not an object");
  }
  const key = text(value["key"], "a setting's key");
  const type = text(value["type"], `the type of ${key}`);
  if (!TYPES.has(type)) {
    throw new InvalidResult(`the type of ${key} is ${type}`);
  }
  if (!isScalar(value["default"]) || !isScalar(value["value"])) {
    throw new InvalidResult(`the value or the default of ${key} is no value`);
  }
  if (typeof value["isSet"] !== "boolean") {
    throw new InvalidResult(`isSet of ${key} is not a boolean`);
  }
  const info: Record<string, unknown> = {
    key,
    title: text(value["title"], `the title of ${key}`),
    type,
    default: value["default"],
    value: value["value"],
    isSet: value["isSet"],
  };
  for (const name of ["description", "enumDefaultTitle", "unavailableNote"]) {
    if (value[name] !== undefined) {
      info[name] = text(value[name], `${name} of ${key}`);
    }
  }
  for (const name of [
    "minimum",
    "maximum",
    "step",
    "maxLength",
    "choiceCount",
  ]) {
    const bound = value[name];
    if (bound !== undefined) {
      if (typeof bound !== "number" || !Number.isFinite(bound)) {
        throw new InvalidResult(`${name} of ${key} is not a number`);
      }
      info[name] = bound;
    }
  }
  for (const name of ["enum", "enumTitles", "unavailable"]) {
    if (value[name] !== undefined) {
      info[name] = strings(value[name], `${name} of ${key}`);
    }
  }
  if (value["enumPreviews"] !== undefined) {
    const enumPreviews = previews(
      value["enumPreviews"],
      `enumPreviews of ${key}`,
    );
    const choices = info["enum"] as readonly string[] | undefined;
    if (choices?.length !== enumPreviews.length) {
      throw new InvalidResult(`enumPreviews of ${key} is not as long as enum`);
    }
    info["enumPreviews"] = enumPreviews;
  }
  return info as unknown as SettingInfo;
}

/** What the system's page says of the key, if it says anything. */
function apiKeyState(value: unknown): ApiKeyState | undefined {
  if (value === undefined) {
    return undefined;
  }
  if (
    !isObject(value) ||
    typeof value["own"] !== "boolean" ||
    typeof value["server"] !== "boolean"
  ) {
    throw new InvalidResult("apiKey is not what is known of the key");
  }
  return { own: value["own"], server: value["server"] };
}

/** What the Settings app hears: `key` of `app` is `value` now. */
export type SettingsEditorHandler = (
  app: string,
  key: string,
  value: SettingValue,
) => void;

/** The area `settings` as the Settings app uses it: a `SettingsEditor`,
 * or what stands in for one in a test. */
export interface SettingsEditorArea {
  apps(): Promise<readonly SettingsApp[]>;
  app(app: string): Promise<AppSettings>;
  choices(
    app: string,
    key: string,
    query?: string,
    offset?: number,
  ): Promise<Choices>;
  setFor(app: string, key: string, value: SettingValue): Promise<void>;
  resetFor(app: string, key: string): Promise<void>;
  resetApp(app: string): Promise<void>;
  /** Gives the user's own OpenRouter API key, which the system keeps in
   * memory for this connection only. */
  setApiKey(apiKey: string): Promise<void>;
  /** Takes the user's own key back. */
  clearApiKey(): Promise<void>;
  onChanged(handler: SettingsEditorHandler): void;
}

/** The area `settings` as the Settings app uses it, with the permission
 * `settingsEditor`: every app's settings. Each result is checked, and a
 * promise is rejected with an `InvalidResult` for one that is not as it
 * must be. */
export class SettingsEditor implements SettingsEditorArea {
  constructor(private readonly channel: Requester) {}

  /** The apps that declared settings, the system first. */
  async apps(): Promise<readonly SettingsApp[]> {
    const result = await this.channel.request("settings.apps");
    if (!isObject(result) || !Array.isArray(result["apps"])) {
      throw new InvalidResult("the apps are not a list");
    }
    return result["apps"].map(settingsApp);
  }

  /** The settings of `app`. */
  async app(app: string): Promise<AppSettings> {
    const result = await this.channel.request("settings.app", { app });
    if (!isObject(result) || !Array.isArray(result["settings"])) {
      throw new InvalidResult("the settings are not a list");
    }
    const key = apiKeyState(result["apiKey"]);
    return {
      ...settingsApp(result),
      settings: result["settings"].map(settingInfo),
      ...(key === undefined ? {} : { apiKey: key }),
    };
  }

  /** A page of the choices of `key` of `app`, those that have `query`
   * in them, whatever the case, from the `offset`th. */
  async choices(
    app: string,
    key: string,
    query = "",
    offset = 0,
  ): Promise<Choices> {
    const result = await this.channel.request("settings.choices", {
      app,
      key,
      query,
      offset,
    });
    if (!isObject(result) || typeof result["total"] !== "number") {
      throw new InvalidResult("the choices are not a page");
    }
    return {
      choices: strings(result["choices"], "the choices"),
      total: result["total"],
    };
  }

  async setFor(app: string, key: string, value: SettingValue): Promise<void> {
    await this.channel.request("settings.setFor", { app, key, value });
  }

  async resetFor(app: string, key: string): Promise<void> {
    await this.channel.request("settings.resetFor", { app, key });
  }

  /** Restores the defaults of every setting of `app`. */
  async resetApp(app: string): Promise<void> {
    await this.channel.request("settings.resetApp", { app });
  }

  async setApiKey(apiKey: string): Promise<void> {
    await this.channel.request("settings.setApiKey", { apiKey });
  }

  async clearApiKey(): Promise<void> {
    await this.channel.request("settings.clearApiKey", {});
  }

  /** Has `handler` called with each change to any app's settings. */
  onChanged(handler: SettingsEditorHandler): void {
    this.channel.onEvent((method, params) => {
      const { app, key, value } = params;
      if (
        method === "settings.changed" &&
        typeof app === "string" &&
        typeof key === "string" &&
        isScalar(value)
      ) {
        handler(app, key, value);
      }
    });
  }
}
