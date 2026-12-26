// The apps of the system's registry, for tests.

import { readFileSync } from "node:fs";
import { type AppInfo, Apps } from "wireos";
import { homeItems } from "../src/items.ts";

/** What the launcher service answers `apps.list` with, as `apps`. A
 * test of the service fails when the file is not its registry's list. */
const listed: unknown = JSON.parse(
  readFileSync(new URL("./apps.json", import.meta.url), "utf8"),
);

/** The apps of the system's registry, as the launcher app gets them
 * over the system channel. */
export const APPS: readonly AppInfo[] = (
  await new Apps({
    request: () => Promise.resolve({ apps: listed }),
    onEvent() {},
  }).list()
).apps;

/** The icons on the home screen for `APPS`. */
export const ITEMS = homeItems(APPS);
