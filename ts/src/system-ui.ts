// The area `systemUi` of the system channel, for the system UI: the
// service opens the system menu of the app in front and says what it holds;
// the system UI draws it and says what the user picked, or that the
// user closed it.
//
// What the service sends is checked as any input is: an event that is
// not what the area sends is dropped.

import type { Icon } from "./apps.ts";
import {
  MAX_ID_LENGTH,
  MAX_LABEL_CHARS,
  MAX_MENU_GROUPS,
  MAX_MENU_ITEMS,
  MAX_SHORTCUTS,
  type MenuEntry,
  type MenuItem,
} from "./menu.ts";
import type { Requester } from "./system-channel.ts";

/** The app whose system menu is open, as the registry names it. */
export interface MenuOwner {
  readonly name: string;
  /** Its color, as 0xrrggbb. */
  readonly color: number;
}

/**
 * What the service says of the menu:
 *
 * - `"opened"`: the user pressed the menu button of `app`, which is at
 *   `anchor`, in the coordinates of the system UI's viewport.
 * - `"changed"`: the system menu that is open has new entries, or its button
 *   moved.
 * - `"closed"`: the system menu is closed, whoever closed it.
 */
export type SystemUiEvent =
  | {
      readonly kind: "opened";
      readonly app: MenuOwner;
      readonly entries: readonly MenuEntry[];
      readonly anchor: Icon;
      readonly shortcutModifier: ShortcutModifier;
    }
  | {
      readonly kind: "changed";
      readonly entries: readonly MenuEntry[];
      readonly anchor: Icon;
      readonly shortcutModifier: ShortcutModifier;
    }
  | { readonly kind: "closed" };

/** The modifier that the shortcuts of the system menu are pressed with, the
 * one of the display's platform: Command on a Mac, Control elsewhere. */
export type ShortcutModifier = "control" | "meta";

/** The area `systemUi`, as the system UI uses it: a `SystemUi`, or what
 * stands in for one in a test. */
export interface SystemUiArea {
  /** Says the user picked item `id`. Rejected if no system menu is open, or it
   * has no such item that can be picked. */
  pick(id: string): Promise<void>;
  /** Says the user closed the system menu without picking anything. */
  dismiss(): Promise<void>;
  /** Has `handler` called for every event of the area from now on. */
  onEvent(handler: (event: SystemUiEvent) => void): void;
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isText(value: unknown, longest: number): value is string {
  return (
    typeof value === "string" && value !== "" && [...value].length <= longest
  );
}

/** Throws for what is not a system menu as the service sends it. */
class NotAMenu extends Error {}

/** A system menu as the service sends it, with every field, checked. */
function entriesOf(value: unknown): MenuEntry[] {
  let items = 0;
  let groups = 0;
  const item = (value: unknown): MenuItem => {
    items += 1;
    if (
      !isObject(value) ||
      !isText(value["id"], MAX_ID_LENGTH) ||
      !isText(value["label"], MAX_LABEL_CHARS) ||
      typeof value["checked"] !== "boolean" ||
      typeof value["enabled"] !== "boolean" ||
      items > MAX_MENU_ITEMS
    ) {
      throw new NotAMenu();
    }
    const { id, label, checked, enabled } = value;
    return {
      id,
      label,
      checked,
      enabled,
      shortcuts: shortcutsOf(value["shortcuts"]),
    };
  };
  if (!Array.isArray(value) || value.length > MAX_MENU_ITEMS) {
    throw new NotAMenu();
  }
  return value.map((entry: unknown): MenuEntry => {
    if (!isObject(entry) || !("items" in entry)) {
      return item(entry);
    }
    groups += 1;
    const { label, radio, items: inside } = entry;
    if (
      !isText(label, MAX_LABEL_CHARS) ||
      typeof radio !== "boolean" ||
      !Array.isArray(inside) ||
      groups > MAX_MENU_GROUPS
    ) {
      throw new NotAMenu();
    }
    return { label, radio, items: inside.map(item) };
  });
}

/** The keys of an item's shortcuts, as the service sends them. */
function shortcutsOf(value: unknown): string[] {
  if (
    !Array.isArray(value) ||
    value.length > MAX_SHORTCUTS ||
    !value.every((key: unknown) => isText(key, 1))
  ) {
    throw new NotAMenu();
  }
  return value as string[];
}

function modifierOf(value: unknown): ShortcutModifier {
  if (value !== "control" && value !== "meta") {
    throw new NotAMenu();
  }
  return value;
}

/** The extent of a rectangle the service sends, as `apps` has it. */
const MAX_EXTENT = 100_000;

function anchorOf(value: unknown): Icon {
  if (!isObject(value)) {
    throw new NotAMenu();
  }
  const side = (name: string, least: number): number => {
    const side = value[name];
    if (typeof side !== "number" || side < least || side > MAX_EXTENT) {
      throw new NotAMenu();
    }
    return side;
  };
  return {
    x: side("x", -MAX_EXTENT),
    y: side("y", -MAX_EXTENT),
    width: side("width", 0),
    height: side("height", 0),
  };
}

function ownerOf(value: unknown): MenuOwner {
  if (!isObject(value) || !isText(value["name"], 200)) {
    throw new NotAMenu();
  }
  const color = value["color"];
  if (typeof color !== "string" || !/^#[0-9a-f]{6}$/.test(color)) {
    throw new NotAMenu();
  }
  return { name: value["name"], color: Number.parseInt(color.slice(1), 16) };
}

/** The event of `method` with `params`, or undefined if it is not one of
 * the area's or not as the area sends it. */
export function systemUiEvent(
  method: string,
  params: Readonly<Record<string, unknown>>,
): SystemUiEvent | undefined {
  try {
    switch (method) {
      case "systemUi.menuOpened":
        return {
          kind: "opened",
          app: ownerOf(params["app"]),
          entries: entriesOf(params["items"]),
          anchor: anchorOf(params["anchor"]),
          shortcutModifier: modifierOf(params["shortcutModifier"]),
        };
      case "systemUi.menuChanged":
        return {
          kind: "changed",
          entries: entriesOf(params["items"]),
          anchor: anchorOf(params["anchor"]),
          shortcutModifier: modifierOf(params["shortcutModifier"]),
        };
      case "systemUi.menuClosed":
        return { kind: "closed" };
      default:
        return undefined;
    }
  } catch (error) {
    if (error instanceof NotAMenu) {
      return undefined;
    }
    throw error;
  }
}

/** The area `systemUi` over a system channel. */
export class SystemUi implements SystemUiArea {
  constructor(private readonly channel: Requester) {}

  async pick(id: string): Promise<void> {
    await this.channel.request("systemUi.pick", { id });
  }

  async dismiss(): Promise<void> {
    await this.channel.request("systemUi.dismiss");
  }

  onEvent(handler: (event: SystemUiEvent) => void): void {
    this.channel.onEvent((method, params) => {
      const event = systemUiEvent(method, params);
      if (event !== undefined) {
        handler(event);
      }
    });
  }
}
