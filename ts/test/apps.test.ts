import { expect, test } from "bun:test";
import { Apps, InvalidResult, SystemChannel } from "../src/index.ts";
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
  expect(await listed({ apps: [CALCULATOR, CARDS] })).toEqual([
    { ...CALCULATOR, color: 0xff9f0a },
    { ...CARDS, color: 0x3d5a80 },
  ]);
  expect(await listed({ apps: [] })).toEqual([]);
  // What a newer service adds is left out.
  const more = { ...CARDS, version: 2 };
  expect(await listed({ apps: [more], more: true })).toEqual([
    { ...CARDS, color: 0x3d5a80 },
  ]);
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
