// The area `apps` of the system channel, for the launcher app: listing
// the apps a user can open, opening one, and hearing what becomes of it.

import type { Requester } from "./system-channel.ts";

/** An app a user can open, as `apps.list` gives it. */
export interface AppInfo {
  /** What the app is opened by: the name of its program. */
  readonly id: string;
  /** The name to show. */
  readonly name: string;
  /** The color of its icon, as 0xrrggbb. */
  readonly color: number;
  /** What its icon shows: one text; three, one large and two small; or
   * four, in two rows of two. */
  readonly face:
    | readonly [string]
    | readonly [string, string, string]
    | readonly [string, string, string, string];
  /** The folder its icon is kept in, if it is in one. */
  readonly folder?: string;
  /** Why it cannot be started here, if it cannot, for the administrator
   * and with what to do, as when its container image is not built:
   * opening it is refused with this. */
  readonly unavailable?: string;
}

/** The app in the slot when the list was made. */
export interface OpenApp {
  /** Which app. */
  readonly id: string;
  /** Whether it is shrinking back into its icon. */
  readonly closing: boolean;
}

/** What `apps.list` gives. */
export interface AppList {
  /** The apps a user can open, in the registry's order. */
  readonly apps: AppInfo[];
  /** The app that is open or closing, if one is: what an app that was
   * started after that app opened was not told by an event. */
  readonly open?: OpenApp;
}

/** Where an app's icon is, in the coordinates of the launcher app's own
 * viewport. */
export interface Icon {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

/**
 * What became of an app:
 *
 * - `"opened"`: it has started to grow out of its icon.
 * - `"closing"`: it has started to shrink back into its icon, because
 *   the user pressed Home or the app ended by itself.
 * - `"closed"`: it is gone.
 * - `"changed"`: the list of apps changed, as when a model generated an
 *   app (design decision 35): `id` is the app added or replaced, and
 *   the list is to be asked for again.
 */
export interface AppsEvent {
  readonly kind: "opened" | "closing" | "closed" | "changed";
  /** Which app. */
  readonly id: string;
}

/** The area `apps`, as the launcher app uses it: an `Apps`, or what
 * stands in for one in a test. */
export interface AppsArea {
  /** The apps a user can open, and which of them is open. */
  list(): Promise<AppList>;
  /** Opens an app, which grows out of `icon`. Rejected with a
   * `RequestError` of code -32000 if another app is open, or if the app
   * is `unavailable`. */
  open(id: string, icon: Icon): Promise<void>;
  /** Says where the icon of the app that is open is now, as after the
   * viewport changed size. */
  setIcon(id: string, icon: Icon): Promise<void>;
  /** Has `handler` called for every event of the area from now on. */
  onEvent(handler: (event: AppsEvent) => void): void;
}

/** The service sent a result that is not what the method gives. */
export class InvalidResult extends Error {
  constructor(what: string) {
    super(`the service's result is invalid: ${what}`);
    this.name = "InvalidResult";
  }
}

/** The most apps a list may have, and the longest text in one, in
 * UTF-16 code units: more is a service gone wrong. */
const MAX_APPS = 1000;
const MAX_TEXT_LENGTH = 200;

/** The area's events, by method. A map, and not an object: the method
 * is whatever the service sent, and an object answers to names such as
 * `constructor` too. */
const EVENTS: ReadonlyMap<string, AppsEvent["kind"]> = new Map([
  ["apps.opened", "opened"],
  ["apps.closing", "closing"],
  ["apps.closed", "closed"],
  ["apps.changed", "changed"],
]);

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** `value` if it is a text that is not too long, and not empty unless
 * it may be. */
function text(value: unknown, what: string, mayBeEmpty = false): string {
  if (
    typeof value !== "string" ||
    value.length > MAX_TEXT_LENGTH ||
    (value === "" && !mayBeEmpty)
  ) {
    throw new InvalidResult(what);
  }
  return value;
}

/** One app of a list, checked field by field. */
function appInfo(value: unknown): AppInfo {
  if (!isObject(value)) {
    throw new InvalidResult("an app is not an object");
  }
  const id = text(value["id"], "an app's id");
  const name = text(value["name"], `the name of ${id}`, true);
  const color = value["color"];
  if (typeof color !== "string" || !/^#[0-9a-f]{6}$/.test(color)) {
    throw new InvalidResult(`the color of ${id}`);
  }
  const face = value["face"];
  if (!Array.isArray(face) || ![1, 3, 4].includes(face.length)) {
    throw new InvalidResult(`the face of ${id}`);
  }
  const texts = face.map((one) => text(one, `the face of ${id}`, true));
  const info = {
    id,
    name,
    color: Number.parseInt(color.slice(1), 16),
    face: texts as unknown as AppInfo["face"],
  };
  const folder = value["folder"];
  const unavailable = value["unavailable"];
  return {
    ...info,
    ...(folder === undefined
      ? {}
      : { folder: text(folder, `the folder of ${id}`) }),
    ...(unavailable === undefined
      ? {}
      : { unavailable: text(unavailable, `why ${id} is unavailable`) }),
  };
}

/** The area `apps` over a system channel. */
export class Apps implements AppsArea {
  constructor(private readonly channel: Requester) {}

  async list(): Promise<AppList> {
    const result = await this.channel.request("apps.list");
    const apps = isObject(result) ? result["apps"] : undefined;
    if (!isObject(result) || !Array.isArray(apps) || apps.length > MAX_APPS) {
      throw new InvalidResult("apps is not a list");
    }
    const list = apps.map(appInfo);
    const ids = new Set(list.map((app) => app.id));
    if (ids.size !== list.length) {
      throw new InvalidResult("two apps have the same id");
    }
    const open = result["open"];
    if (open === undefined) {
      return { apps: list };
    }
    // The app that is open is one of the list.
    if (
      !isObject(open) ||
      typeof open["id"] !== "string" ||
      !ids.has(open["id"]) ||
      typeof open["closing"] !== "boolean"
    ) {
      throw new InvalidResult("open is not an app of the list");
    }
    return { apps: list, open: { id: open["id"], closing: open["closing"] } };
  }

  async open(id: string, icon: Icon): Promise<void> {
    await this.channel.request("apps.open", { id, icon: rectangle(icon) });
  }

  async setIcon(id: string, icon: Icon): Promise<void> {
    await this.channel.request("apps.setIcon", { id, icon: rectangle(icon) });
  }

  /** An event whose parameters are not the area's is dropped. */
  onEvent(handler: (event: AppsEvent) => void): void {
    this.channel.onEvent((method, params) => {
      const kind = EVENTS.get(method);
      const id = params["id"];
      if (kind !== undefined && typeof id === "string" && id !== "") {
        handler({ kind, id });
      }
    });
  }
}

/** Only the four sides, whatever else the object has. */
function rectangle({ x, y, width, height }: Icon): Icon {
  return { x, y, width, height };
}
