// The area `menu` of the system channel: an app describes its system menu as
// data, the system draws it, and the app hears which item the user
// picked. Also the system menu's types, which the system UI reads.

import type { Requester } from "./system-channel.ts";

/** An item the user can pick. */
export interface MenuItem {
  /** What the app is told when the item is picked: 1 to 64 ASCII
   * letters, digits, `.`, `_`, or `-`, and no two items alike. */
  readonly id: string;
  /** What is shown: 1 to 64 characters, none of them a control
   * character. */
  readonly label: string;
  /** Whether it shows a check mark, or in a radio group, the dot. */
  readonly checked?: boolean;
  /** Whether it can be picked; true unless it is false. */
  readonly enabled?: boolean;
  /** Keys that pick it when pressed with the modifier of the platform's
   * shortcuts, Command on a Mac and Control elsewhere: at most four,
   * each one character, as a W3C `key` value is, and none of them
   * another item's. The first is the one the system menu shows. */
  readonly shortcuts?: readonly string[];
}

/** A section under a heading, of items only. In a radio group at most
 * one item is checked. */
export interface MenuGroup {
  readonly label: string;
  readonly radio?: boolean;
  readonly items: readonly MenuItem[];
}

/** What a system menu holds at its top level. */
export type MenuEntry = MenuItem | MenuGroup;

/** The most items a system menu has, counting those in groups; the most groups;
 * and the longest label and id. The service refuses more. */
export const MAX_MENU_ITEMS = 64;
export const MAX_MENU_GROUPS = 16;
export const MAX_LABEL_CHARS = 64;
export const MAX_ID_LENGTH = 64;
export const MAX_SHORTCUTS = 4;

/** Whether an entry is a group. */
export function isGroup(entry: MenuEntry): entry is MenuGroup {
  return "items" in entry;
}

/** The area `menu`, as an app uses it: a `Menu`, or what stands in for
 * one in a test. */
export interface MenuArea {
  /** Gives the app this system menu, in place of the one it had; an empty one
   * takes it away. Rejected with a `RequestError` of code -32602 if the
   * system menu breaks a bound. */
  set(entries: readonly MenuEntry[]): Promise<void>;
  /** Has `handler` called with the id of each item the user picks. */
  onPicked(handler: (id: string) => void): void;
}

/** The area `menu` over a system channel. */
export class Menu implements MenuArea {
  constructor(private readonly channel: Requester) {}

  async set(entries: readonly MenuEntry[]): Promise<void> {
    await this.channel.request("menu.set", { items: entries });
  }

  /** An event whose parameters are not the area's is dropped. */
  onPicked(handler: (id: string) => void): void {
    this.channel.onEvent((method, params) => {
      const id = params["id"];
      if (method === "menu.picked" && typeof id === "string" && id !== "") {
        handler(id);
      }
    });
  }
}
