// The area `apps` of the system channel, for the launcher app: listing
// the apps a user can open.

import type { Requester } from "./system-channel.ts";

/** An app a user can open, as `apps.list` gives it. */
export interface AppInfo {
  /** What the app is opened by: the name of its program. */
  readonly id: string;
  /** The name to show. */
  readonly name: string;
  /** The color of its icon, as 0xrrggbb. */
  readonly color: number;
  /** What its icon shows: one text, or four, in two rows of two. */
  readonly face: readonly [string] | readonly [string, string, string, string];
  /** The folder its icon is kept in, if it is in one. */
  readonly folder?: string;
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
  if (!Array.isArray(face) || (face.length !== 1 && face.length !== 4)) {
    throw new InvalidResult(`the face of ${id}`);
  }
  const texts = face.map((one) => text(one, `the face of ${id}`, true));
  const info = {
    id,
    name,
    color: Number.parseInt(color.slice(1), 16),
    face: texts as unknown as AppInfo["face"],
  };
  if (value["folder"] === undefined) {
    return info;
  }
  return { ...info, folder: text(value["folder"], `the folder of ${id}`) };
}

/** The area `apps` over a system channel. */
export class Apps {
  constructor(private readonly channel: Requester) {}

  async list(): Promise<AppInfo[]> {
    const result = await this.channel.request("apps.list");
    const apps = isObject(result) ? result["apps"] : undefined;
    if (!Array.isArray(apps) || apps.length > MAX_APPS) {
      throw new InvalidResult("apps is not a list");
    }
    const list = apps.map(appInfo);
    if (new Set(list.map((app) => app.id)).size !== list.length) {
      throw new InvalidResult("two apps have the same id");
    }
    return list;
  }
}
