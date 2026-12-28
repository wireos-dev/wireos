import { expect, test } from "bun:test";
import {
  Menu,
  RequestError,
  SystemChannel,
  SystemUi,
  type SystemUiEvent,
  isGroup,
} from "../src/index.ts";
import { Service } from "./service.ts";

const ITEMS = [
  {
    label: "Theme",
    radio: true,
    items: [
      {
        id: "theme.ghostty",
        label: "Ghostty",
        checked: true,
        enabled: true,
        shortcuts: [],
      },
      {
        id: "theme.dracula",
        label: "Dracula",
        checked: false,
        enabled: true,
        shortcuts: [],
      },
    ],
  },
  {
    id: "larger",
    label: "Larger",
    checked: false,
    enabled: true,
    shortcuts: ["=", "+"],
  },
  {
    id: "about",
    label: "About",
    checked: false,
    enabled: false,
    shortcuts: [],
  },
];
const ANCHOR = { x: 736, y: 0, width: 64, height: 48 };

test("an app sets its menu and hears what is picked", async () => {
  const service = new Service();
  const menu = new Menu(new SystemChannel(service.connect));
  const picked: string[] = [];
  menu.onPicked((id) => picked.push(id));
  const set = menu.set([{ id: "font.larger", label: "Larger" }]);
  expect(service.received()).toEqual([
    {
      jsonrpc: "2.0",
      id: 1,
      method: "menu.set",
      params: { items: [{ id: "font.larger", label: "Larger" }] },
    },
  ]);
  service.send({ id: 1, result: {} });
  await set;
  // A refusal is the request's.
  const refused = menu.set([]);
  service.send({ id: 2, error: { code: -32602, message: "no" } });
  await expect(refused).rejects.toBeInstanceOf(RequestError);
  // Events of other areas, and picks that are not one, are dropped.
  service.send({ method: "menu.picked", params: { id: "font.larger" } });
  service.send({ method: "menu.picked", params: { id: 3 } });
  service.send({ method: "menu.picked", params: { id: "" } });
  service.send({ method: "apps.closed", params: { id: "x" } });
  expect(picked).toEqual(["font.larger"]);
  expect(isGroup(ITEMS[0] as never)).toBe(true);
  expect(isGroup(ITEMS[1] as never)).toBe(false);
});

function systemUi(): [Service, SystemUi, SystemUiEvent[]] {
  const service = new Service();
  const area = new SystemUi(new SystemChannel(service.connect));
  const events: SystemUiEvent[] = [];
  area.onEvent((event) => events.push(event));
  return [service, area, events];
}

test("the system UI hears the menu open, change, and close", () => {
  const [service, , events] = systemUi();
  const app = { name: "Terminal", color: "#3b4252" };
  service.send({
    method: "systemUi.menuOpened",
    params: { app, items: ITEMS, anchor: ANCHOR, shortcutModifier: "meta" },
  });
  service.send({
    method: "systemUi.menuChanged",
    params: { items: [], anchor: ANCHOR, shortcutModifier: "control" },
  });
  service.send({ method: "systemUi.menuClosed", params: {} });
  expect(events).toEqual([
    {
      kind: "opened",
      app: { name: "Terminal", color: 0x3b4252 },
      entries: ITEMS,
      anchor: ANCHOR,
      shortcutModifier: "meta",
    },
    {
      kind: "changed",
      entries: [],
      anchor: ANCHOR,
      shortcutModifier: "control",
    },
    { kind: "closed" },
  ]);
});

test("an event that is not as the service sends it is dropped", () => {
  const [service, , events] = systemUi();
  const app = { name: "Terminal", color: "#3b4252" };
  const item = ITEMS[1] as Record<string, unknown>;
  const many = Array.from({ length: 65 }, (_, n) => ({ ...item, id: `i${n}` }));
  const anchor = ANCHOR;
  const shortcutModifier = "control";
  for (const params of [
    { app, items: ITEMS, shortcutModifier },
    { app, items: ITEMS, anchor: { ...ANCHOR, x: "0" }, shortcutModifier },
    { app: { ...app, color: "red" }, items: ITEMS, anchor, shortcutModifier },
    { app, items: [{ ...item, checked: undefined }], anchor, shortcutModifier },
    { app, items: [{ ...item, label: "" }], anchor, shortcutModifier },
    {
      app,
      items: [{ ...item, label: "x".repeat(65) }],
      anchor,
      shortcutModifier,
    },
    { app, items: many, anchor, shortcutModifier },
    { app, items: [{ label: "g", items: [] }], anchor, shortcutModifier },
    { app, items: {}, anchor, shortcutModifier },
    {
      app,
      items: [{ ...item, shortcuts: undefined }],
      anchor,
      shortcutModifier,
    },
    { app, items: [{ ...item, shortcuts: ["ab"] }], anchor, shortcutModifier },
    { app, items: [{ ...item, shortcuts: [""] }], anchor, shortcutModifier },
    {
      app,
      items: [{ ...item, shortcuts: ["1", "2", "3", "4", "5"] }],
      anchor,
      shortcutModifier,
    },
    { app, items: ITEMS, anchor },
    { app, items: ITEMS, anchor, shortcutModifier: "command" },
  ]) {
    service.send({ method: "systemUi.menuOpened", params });
  }
  service.send({ method: "systemUi.other", params: {} });
  expect(events).toEqual([]);
});

test("the system UI picks an item and closes the menu", async () => {
  const [service, area] = systemUi();
  const picked = area.pick("theme.dracula");
  const dismissed = area.dismiss();
  expect(service.received()).toMatchObject([
    { id: 1, method: "systemUi.pick", params: { id: "theme.dracula" } },
    { id: 2, method: "systemUi.dismiss", params: {} },
  ]);
  service.send({ id: 1, result: {} });
  service.send({ id: 2, result: {} });
  await picked;
  await dismissed;
});
