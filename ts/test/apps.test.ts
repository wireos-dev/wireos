import { expect, test } from "bun:test";
import {
  Apps,
  type AppsEvent,
  InvalidResult,
  RequestError,
  SystemChannel,
} from "../src/index.ts";
import { Service } from "./service.ts";

function open(): [Service, Apps] {
  const service = new Service();
  return [service, new Apps(new SystemChannel(service.connect))];
}

const CALCULATOR = {
  id: "calculator",
  name: "Calculator",
  color: "#ff9f0a",
  face: ["+", "\u2212", "\u00d7", "\u00f7"],
};
const CARDS = {
  id: "cards",
  name: "Cards",
  color: "#3d5a80",
  face: ["3D"],
  folder: "Demo",
};

/** What `list` gives for a result of `apps.list`. */
function listed(result: unknown): Promise<unknown> {
  const [service, apps] = open();
  const list = apps.list();
  expect(service.received()).toMatchObject([{ id: 1, method: "apps.list" }]);
  service.send({ id: 1, result });
  return list;
}

test("the list has each app, with its color as a number", async () => {
  expect(await listed({ apps: [CALCULATOR, CARDS] })).toEqual({
    apps: [
      { ...CALCULATOR, color: 0xff9f0a },
      { ...CARDS, color: 0x3d5a80 },
    ],
  });
  expect(await listed({ apps: [] })).toEqual({ apps: [] });
  // What a newer service adds is left out.
  const more = { ...CARDS, version: 2 };
  expect(await listed({ apps: [more], more: true })).toEqual({
    apps: [{ ...CARDS, color: 0x3d5a80 }],
  });
});

test("an app that cannot be started says why", async () => {
  const why =
    "Terminal's image is not built: run scripts/make-ports.sh linux-ports/ghostty.";
  const terminal = { ...CALCULATOR, id: "ghostty", unavailable: why };
  expect(await listed({ apps: [CALCULATOR, terminal] })).toEqual({
    apps: [
      { ...CALCULATOR, color: 0xff9f0a },
      { ...terminal, color: 0xff9f0a },
    ],
  });
});

test("a face is one text, three, or four", async () => {
  const gear = "\u2699";
  const settings = { ...CARDS, id: "settings", face: [gear, gear, gear] };
  expect(await listed({ apps: [settings] })).toEqual({
    apps: [{ ...settings, color: 0x3d5a80 }],
  });
});

test("the list says which app is open or closing, if one is", async () => {
  const apps = [CALCULATOR, CARDS];
  for (const closing of [false, true]) {
    const open = { id: "cards", closing };
    const list = await listed({ apps, open: { ...open, since: 5 } });
    expect(list).toMatchObject({ open });
    expect(Object.keys((list as { open: object }).open).length).toBe(2);
  }
  const invalid: unknown[] = [
    null,
    "cards",
    ["cards"],
    {},
    { id: "cards" },
    { closing: false },
    { id: "cards", closing: 0 },
    { id: "cards", closing: "false" },
    { id: 1, closing: false },
    // Not an app of the list, also by a name every object has.
    { id: "list", closing: false },
    { id: "", closing: false },
    { id: "constructor", closing: false },
  ];
  for (const open of invalid) {
    const error = await listed({ apps, open }).catch((thrown) => thrown);
    expect(error, JSON.stringify(open)).toBeInstanceOf(InvalidResult);
  }
});

test("a list that is not one is refused, field by field", async () => {
  const invalid: unknown[] = [
    null,
    [],
    "apps",
    {},
    { apps: null },
    { apps: {} },
    // More apps than a list may have, though the message is not too long.
    {
      apps: Array.from({ length: 1001 }, (_, index) => ({
        id: String(index),
        name: "",
        color: "#000000",
        face: [""],
      })),
    },
    { apps: [null] },
    { apps: ["calculator"] },
    { apps: [[CALCULATOR]] },
    { apps: [CALCULATOR, CALCULATOR] },
  ];
  const fields: Record<string, unknown>[] = [
    { id: undefined },
    { id: 5 },
    { id: "" },
    { id: "x".repeat(201) },
    { name: undefined },
    { name: null },
    { name: ["Calculator"] },
    { name: "x".repeat(201) },
    { color: undefined },
    { color: 0xff9f0a },
    { color: "ff9f0a" },
    { color: "#ff9f0" },
    { color: "#ff9f0a0" },
    { color: "#FF9F0A" },
    { color: "#gg9f0a" },
    { color: "orange" },
    { face: undefined },
    { face: "+" },
    { face: [] },
    { face: ["+", "-"] },
    { face: ["+", "-", "x", "/", "="] },
    { face: [1] },
    { face: ["+", "-", "x", null] },
    { face: ["x".repeat(201)] },
    { folder: 5 },
    { folder: "" },
    { folder: null },
    { folder: ["Demo"] },
    { unavailable: "" },
    { unavailable: null },
    { unavailable: true },
    { unavailable: "x".repeat(201) },
  ];
  for (const field of fields) {
    invalid.push({ apps: [CARDS, { ...CALCULATOR, ...field }] });
  }
  for (const result of invalid) {
    const error = await listed(result).then(
      () => undefined,
      (thrown: unknown) => thrown,
    );
    expect(error, JSON.stringify(result)?.slice(0, 80)).toBeInstanceOf(
      InvalidResult,
    );
  }
});

test("an app is opened from its icon, and its icon moved", async () => {
  const [service, apps] = open();
  const icon = { x: 62, y: 61.5, width: 88, height: 88 };
  // Only the four sides are sent.
  const opened = apps.open("calculator", { ...icon, extra: 1 } as never);
  const moved = apps.setIcon("calculator", { ...icon, x: 100 });
  expect(service.received()).toEqual([
    {
      jsonrpc: "2.0",
      id: 1,
      method: "apps.open",
      params: { id: "calculator", icon },
    },
    {
      jsonrpc: "2.0",
      id: 2,
      method: "apps.setIcon",
      params: { id: "calculator", icon: { ...icon, x: 100 } },
    },
  ]);
  service.send({ id: 1, result: {} });
  expect(await opened).toBeUndefined();
  const error = { code: -32000, message: "apps.setIcon: the app is not open" };
  service.send({ id: 2, error });
  expect(await moved.catch((thrown: unknown) => thrown)).toBeInstanceOf(
    RequestError,
  );
});

test("the area's events are heard, and others are not", () => {
  const [service, apps] = open();
  const heard: AppsEvent[] = [];
  apps.onEvent((event) => heard.push(event));
  for (const method of ["apps.opened", "apps.closing", "apps.closed"]) {
    service.send({ method, params: { id: "cards" } });
  }
  expect(heard).toEqual([
    { kind: "opened", id: "cards" },
    { kind: "closing", id: "cards" },
    { kind: "closed", id: "cards" },
  ]);
  // Another area's, an event the area does not have, and ones without
  // an app.
  service.send({ method: "storage.changed", params: { id: "cards" } });
  service.send({ method: "apps.moved", params: { id: "cards" } });
  service.send({ method: "apps.toString", params: { id: "cards" } });
  service.send({ method: "apps.closed", params: { id: 5 } });
  service.send({ method: "apps.closed", params: { id: "" } });
  service.send({ method: "apps.closed" });
  // And methods that are names every object answers to.
  for (const method of ["constructor", "toString", "__proto__", "valueOf"]) {
    service.send({ method, params: { id: "cards" } });
  }
  expect(heard.length).toBe(3);
});
