// The apps the launcher app's tests are given: a list of their own,
// apart from the system's registry, whose apps and order may change.

import { readFileSync } from "node:fs";
import { type AppInfo, Apps } from "wireos";
import { homeItems } from "../src/items.ts";

/** A list as the launcher service answers `apps.list` with it, as
 * `apps`. A test of the service fails when its entries do not have the
 * fields that the service's have. */
const listed: unknown = JSON.parse(
  readFileSync(new URL("./apps.json", import.meta.url), "utf8"),
);

/** The apps, as the launcher app gets them over the system channel. */
export const APPS: readonly AppInfo[] = (
  await new Apps({
    request: () => Promise.resolve({ apps: listed }),
    onEvent() {},
  }).list()
).apps;

/** The icons on the home screen for `APPS`. */
export const ITEMS = homeItems(APPS);
