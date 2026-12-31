// What is on the home screen: an icon for each app that is in no
// folder, and one for each folder, which holds the icons of its apps.

import type { Rect, ViewportSize } from "viewwire";
import type { AppInfo } from "wireos";
import { folderTileRect, homeTileRect, metrics } from "./layout.ts";

/** A gray glass, as a folder's tile is on a tablet. */
export const FOLDER_COLOR = 0x8a93a3;

/** The tile of an app that cannot be started: a cool gray, so that no
 * app's own color is taken for it. */
export const UNAVAILABLE_COLOR = 0x5a606b;

/** The color of an app's tile, as 0xrrggbb: gray if it cannot be
 * started. */
export function appColor(app: AppInfo): number {
  return app.unavailable === undefined ? app.color : UNAVAILABLE_COLOR;
}

/** The app `id` among `items`, on the home screen or in a folder. */
export function appOf(items: readonly Item[], id: string): AppInfo | undefined {
  for (const item of items) {
    const apps = item.kind === "app" ? [item.app] : item.apps;
    const found = apps.find((app) => app.id === id);
    if (found) {
      return found;
    }
  }
  return undefined;
}

/** What an icon stands for. */
export type Item =
  | { readonly kind: "app"; readonly app: AppInfo }
  | {
      readonly kind: "folder";
      readonly name: string;
      /** The apps in the folder, in order. */
      readonly apps: readonly AppInfo[];
    };

/** The name under an item's icon. */
export function itemName(item: Item): string {
  return item.kind === "app" ? item.app.name : item.name;
}

/** The color of an item's tile, as 0xrrggbb. */
export function itemColor(item: Item): number {
  return item.kind === "app" ? appColor(item.app) : FOLDER_COLOR;
}

/** The icons on the home screen for `apps`, in order: a folder is where
 * the first of its apps would be. */
export function homeItems(apps: readonly AppInfo[]): Item[] {
  const items: Item[] = [];
  const folders = new Map<string, AppInfo[]>();
  for (const app of apps) {
    if (app.folder === undefined) {
      items.push({ kind: "app", app });
      continue;
    }
    const inFolder = folders.get(app.folder);
    if (inFolder) {
      inFolder.push(app);
    } else {
      const first = [app];
      folders.set(app.folder, first);
      items.push({ kind: "folder", name: app.folder, apps: first });
    }
  }
  return items;
}

/** Where the tile of the icon of folder `name` is on the home screen. */
export function folderIconRect(
  viewport: ViewportSize,
  items: readonly Item[],
  name: string,
): Rect {
  const isFolder = (item: Item) => item.kind === "folder" && item.name === name;
  const place = items.findIndex(isFolder);
  return homeTileRect(viewport[0], items.length, place, metrics(viewport));
}

/** Where the tile of the icon of app `id` is in a viewport: on the home
 * screen, or in its folder's panel as it is while the folder is open.
 * `undefined` if no item has the app. */
export function tileRect(
  viewport: ViewportSize,
  items: readonly Item[],
  id: string,
): Rect | undefined {
  for (const [place, item] of items.entries()) {
    if (item.kind === "app") {
      if (item.app.id === id) {
        return homeTileRect(
          viewport[0],
          items.length,
          place,
          metrics(viewport),
        );
      }
      continue;
    }
    const position = item.apps.findIndex((app) => app.id === id);
    if (position >= 0) {
      return folderTileRect(viewport, item.apps.length, position);
    }
  }
  return undefined;
}
