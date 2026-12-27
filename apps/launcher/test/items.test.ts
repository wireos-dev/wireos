import { expect, test } from "bun:test";
import {
  FOLDER_COLOR,
  folderIconRect,
  homeItems,
  itemColor,
  itemName,
  tileRect,
} from "../src/items.ts";
import { folderTileRect, homeTileRect } from "../src/layout.ts";
import { APPS, ITEMS } from "./apps.ts";

test("a folder's icon is where the first of its apps would be", () => {
  expect(ITEMS.map(itemName)).toEqual(["Calculator", "Demo", "Terminal"]);
  expect(ITEMS.map(itemColor)).toEqual([0xff9f0a, FOLDER_COLOR, 0x3b4252]);
  const [, folder] = ITEMS;
  expect(folder?.kind === "folder" && folder.apps).toEqual(APPS.slice(1, 4));
  // An app after a folder, and a second folder, keep the registry's
  // order.
  const [calculator, cards] = APPS;
  const notes = { id: "notes", name: "Notes", color: 0, face: ["N"] } as const;
  const games = { ...notes, id: "chess", name: "Chess", folder: "Games" };
  const more = [cards, calculator, games, APPS[2], notes].flatMap((app) =>
    app ? [app] : [],
  );
  expect(homeItems(more).map(itemName)).toEqual([
    "Demo",
    "Calculator",
    "Games",
    "Notes",
  ]);
  expect(homeItems([])).toEqual([]);
});

test("an app's tile is on the home screen, or in its folder's panel", () => {
  const viewport = [800, 600] as const;
  expect(tileRect(viewport, ITEMS, "calculator")).toEqual(
    homeTileRect(800, 3, 0),
  );
  expect(tileRect(viewport, ITEMS, "controls")).toEqual(
    folderTileRect(viewport, 3, 1),
  );
  expect(tileRect(viewport, ITEMS, "Demo")).toBeUndefined();
  expect(tileRect(viewport, ITEMS, "launcher")).toBeUndefined();
  expect(folderIconRect(viewport, ITEMS, "Demo")).toEqual(
    homeTileRect(800, 3, 1),
  );
});
