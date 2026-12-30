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
  | { readonly kind: "closed" }
  /** The prompt field under the open app, or `undefined` when no field
   * is shown. */
  | { readonly kind: "prompt"; readonly prompt: PromptView | undefined };

/** One prompt the user typed under an app, and what came of it. */
export interface PromptExchange {
  readonly prompt: string;
  /** The model's words, so far while it works. */
  readonly reply: string;
  /** What is being done now, while the agent works. */
  readonly doing?: string;
  /** How far the agent is, while it works, as it says once a second. */
  readonly working?: PromptWorking;
  /** The titles of the tools that changed something. */
  readonly done: readonly string[];
  /** Whether the prompt failed; the reply says why. */
  readonly failed: boolean;
  /** What the system adds after the exchange, such as that another
   * model may do better when writing an app failed. */
  readonly hint?: string;
}

/** How far the agent is with a prompt: the tokens so far, those of
 * the request that streams estimated if `approximate`, since OpenRouter
 * reports them only at its end, and the whole seconds since it began. */
export interface PromptWorking {
  readonly tokens: number;
  readonly approximate: boolean;
  readonly seconds: number;
}

/** Where an app's conversation stands: nothing runs, the agent works,
 * or the model asked the user something and waits for a reply. */
export type PromptState = "idle" | "working" | "asking";

/** What a prompt cost, as OpenRouter reported it. */
export interface PromptUsage {
  /** The model's name, such as "Claude Sonnet 5.6". */
  readonly model: string;
  readonly tokens: number;
  /** In US dollars. */
  readonly cost: number;
  /** The tokens of the prompts sent, summed over the requests, and of
   * those, how many the provider read from its cache. */
  readonly promptTokens: number;
  readonly cachedTokens: number;
  /** How many times the model was asked. */
  readonly requests: number;
}

/** The prompt field under the open app, as the service describes it. */
export interface PromptView {
  /** The open app, as the registry names it. */
  readonly app: MenuOwner;
  /** OpenRouter's ID of the model. */
  readonly model: string;
  /** The height of the field's strip, at the bottom of the viewport,
   * which the app's slot leaves free. */
  readonly height: number;
  readonly state: PromptState;
  /** The app's conversation, the newest last. */
  readonly exchanges: readonly PromptExchange[];
  /** What the last prompt cost, once one was answered. */
  readonly usage?: PromptUsage;
  /** What the connection's prompts cost in all. */
  readonly total: { readonly cost: number; readonly requests: number };
  /** `"home"` for the home screen's field, where the user describes an
   * app for a model to write (design decision 35); `"change"` for the
   * field under an AI-generated app, where the user asks for the app to
   * be changed (design decision 38); else the field is under an open
   * app that the model operates through its tools. */
  readonly place?: "home" | "change";
  /** Under an AI-generated app, whether a version before the one that
   * runs can be gone back to, with `undo`. */
  readonly canUndo?: boolean;
  /** Whether there is no OpenRouter API key: the field is then shown
   * grayed out, says so, and takes no prompt. */
  readonly keyMissing?: boolean;
  /** Whether the app asks the user before a change, in its own UI, such
   * as a confirmation dialog: a call of one of its tools that asks the
   * user first waits for the answer. The conversation is then closed,
   * so that it does not cover the question. */
  readonly appAsks?: boolean;
}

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
  /** Sends what the user typed in the prompt field under the open app.
   * Rejected if no field is shown, or a prompt of the app runs. */
  prompt(text: string): Promise<void>;
  /** Puts the version of the open AI-generated app before the one that
   * runs back in its place. Does nothing if there is none. */
  undo(): Promise<void>;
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

function isNumber(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value) && value >= 0;
}

function textOf(value: unknown, longest = 8192): string {
  if (typeof value !== "string" || value.length > longest) {
    throw new NotAMenu();
  }
  return value;
}

function exchangeOf(value: unknown): PromptExchange {
  if (!isObject(value) || !Array.isArray(value["done"])) {
    throw new NotAMenu();
  }
  const doing = value["doing"];
  const hint = value["hint"];
  const working = value["working"];
  return {
    prompt: textOf(value["prompt"]),
    reply: textOf(value["reply"]),
    ...(doing === undefined ? {} : { doing: textOf(doing, 400) }),
    ...(working === undefined ? {} : { working: workingOf(working) }),
    done: value["done"].map((done: unknown) => textOf(done, 400)),
    failed: value["failed"] === true,
    ...(hint === undefined ? {} : { hint: textOf(hint, 400) }),
  };
}

function workingOf(value: unknown): PromptWorking {
  if (
    !isObject(value) ||
    !isNumber(value["tokens"]) ||
    !isNumber(value["seconds"])
  ) {
    throw new NotAMenu();
  }
  return {
    tokens: value["tokens"],
    approximate: value["approximate"] === true,
    seconds: value["seconds"],
  };
}

function usageOf(value: unknown): PromptUsage | undefined {
  if (value === null || value === undefined) {
    return undefined;
  }
  if (
    !isObject(value) ||
    !isNumber(value["tokens"]) ||
    !isNumber(value["cost"]) ||
    !isNumber(value["requests"])
  ) {
    throw new NotAMenu();
  }
  const count = (key: string): number => {
    const found = value[key];
    return isNumber(found) && found > 0 ? found : 0;
  };
  return {
    model: textOf(value["model"], 200),
    tokens: value["tokens"],
    cost: value["cost"],
    promptTokens: count("promptTokens"),
    cachedTokens: count("cachedTokens"),
    requests: value["requests"],
  };
}

/** The prompt field of `systemUi.promptChanged`, or undefined for none. */
function promptOf(value: unknown): PromptView | undefined {
  if (value === null) {
    return undefined;
  }
  if (!isObject(value) || !Array.isArray(value["exchanges"])) {
    throw new NotAMenu();
  }
  const state = value["state"];
  if (state !== "idle" && state !== "working" && state !== "asking") {
    throw new NotAMenu();
  }
  const height = value["height"];
  const total = value["total"];
  if (
    !isNumber(height) ||
    height > MAX_EXTENT ||
    !isObject(total) ||
    !isNumber(total["cost"]) ||
    !isNumber(total["requests"])
  ) {
    throw new NotAMenu();
  }
  const usage = usageOf(value["usage"]);
  const place = value["place"];
  if (place !== undefined && place !== "home" && place !== "change") {
    throw new NotAMenu();
  }
  return {
    ...(place === undefined ? {} : { place }),
    app: ownerOf(value["app"]),
    model: textOf(value["model"], 200),
    height,
    state,
    exchanges: value["exchanges"].map(exchangeOf),
    ...(usage === undefined ? {} : { usage }),
    total: { cost: total["cost"], requests: total["requests"] },
    ...(value["keyMissing"] === true ? { keyMissing: true } : {}),
    ...(value["appAsks"] === true ? { appAsks: true } : {}),
    ...(place === "change" && value["canUndo"] === true
      ? { canUndo: true }
      : {}),
  };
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
      case "systemUi.promptChanged":
        return { kind: "prompt", prompt: promptOf(params["prompt"]) };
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

  async prompt(text: string): Promise<void> {
    await this.channel.request("systemUi.prompt", { text });
  }

  async undo(): Promise<void> {
    await this.channel.request("systemUi.undo");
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
