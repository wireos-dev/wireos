// The apps of the system's registry, for tests.

import type { AppInfo } from "wireos";
import { homeItems } from "../src/items.ts";

/** The apps of the system's registry, as `apps.list` gives them. */
export const APPS: readonly AppInfo[] = [
  {
    id: "calculator",
    name: "Calculator",
    color: 0xff9f0a,
    face: ["+", "\u2212", "\u00d7", "\u00f7"],
  },
  { id: "cards", name: "Cards", color: 0x3d5a80, face: ["3D"], folder: "Demo" },
  {
    id: "controls",
    name: "Controls",
    color: 0x5e5ce6,
    face: ["\u2261"],
    folder: "Demo",
  },
  {
    id: "list",
    name: "List",
    color: 0x30a2c7,
    face: ["\u2195"],
    folder: "Demo",
  },
];

/** The icons on the home screen for `APPS`. */
export const ITEMS = homeItems(APPS);
