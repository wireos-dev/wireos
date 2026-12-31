import { expect, test } from "bun:test";
import {
  DEFAULT_MAX_ITEMS,
  DEFAULT_MAX_LENGTH,
  type Schema,
  invalid,
  published,
} from "../../src/mcp/schema.ts";

const EVENT: Schema = {
  type: "object",
  properties: {
    id: { type: "string", format: "uuid" },
    title: { type: "string", minLength: 1, maxLength: 10 },
    start: { type: "string", format: "date-time" },
    day: { type: "string", format: "date" },
    minutes: { type: "integer", minimum: 0, maximum: 1440 },
    weight: { type: "number" },
    done: { type: "boolean" },
    kind: { type: "string", enum: ["event", "task"] },
    tags: { type: "array", items: { type: "string" }, maxItems: 2 },
  },
  required: ["title"],
};

test("arguments that fit pass", () => {
  expect(
    invalid(EVENT, {
      id: "123e4567-e89b-42d3-a456-426614174000",
      title: "Lunch",
      start: "2026-12-29T12:30:00+08:00",
      day: "2028-02-29",
      minutes: 90,
      weight: 0.5,
      done: false,
      kind: "task",
      tags: ["a", "b"],
    }),
  ).toBeUndefined();
  expect(invalid(EVENT, { title: "x" })).toBeUndefined();
});

test("each wrong argument is named by its path, never quoted", () => {
  const cases: [unknown, string][] = [
    [[], "/ must be an object"],
    [{}, "/title is required"],
    [{ title: "" }, "/title is too short"],
    [{ title: "much too long" }, "/title is too long"],
    [{ title: "x", secret: 1 }, "/secret is not a known property"],
    [{ title: "x", id: "not-a-uuid" }, "/id must be a uuid"],
    [{ title: "x", day: "2026-02-29" }, "/day must be a date"],
    [{ title: "x", start: "2026-12-29 12:30" }, "/start must be a date-time"],
    [
      { title: "x", start: "2026-12-29T24:00:00Z" },
      "/start must be a date-time",
    ],
    [{ title: "x", minutes: 1.5 }, "/minutes must be an integer"],
    [{ title: "x", minutes: -1 }, "/minutes must be at least 0"],
    [{ title: "x", weight: Number.NaN }, "/weight must be a number"],
    [{ title: "x", done: "yes" }, "/done must be a boolean"],
    [{ title: "x", kind: "other" }, "/kind must be one of event, task"],
    [{ title: "x", tags: ["a", 2] }, "/tags/1 must be a string"],
    [{ title: "x", tags: ["a", "b", "c"] }, "/tags has too many items"],
  ];
  for (const [value, wrong] of cases) {
    expect(invalid(EVENT, value)).toBe(wrong);
  }
});

test("a date-time is one that JavaScript reads as a time", () => {
  for (const start of [
    "2026-12-29T12:30:00+99:99",
    "2026-12-29T12:30:00+24:00",
    "2026-12-29T12:30:00-05:60",
    "2026-12-31T23:59:60Z",
  ]) {
    expect(invalid(EVENT, { title: "x", start }), start).toBe(
      "/start must be a date-time",
    );
  }
  for (const start of [
    "2026-12-29T12:30:00+23:59",
    "2026-12-29t12:30:00.123456789z",
    "0004-02-29T00:00:00Z",
  ]) {
    expect(invalid(EVENT, { title: "x", start }), start).toBeUndefined();
    expect(Number.isFinite(Date.parse(start)), start).toBe(true);
  }
  // The leap day of the year 0 is a day, which Date.UTC would read as
  // 1900's, which had none.
  expect(invalid(EVENT, { title: "x", day: "0000-02-29" })).toBeUndefined();
});

test("nothing is unbounded, and inherited names are not properties", () => {
  const free: Schema = {
    type: "object",
    properties: {
      text: { type: "string" },
      list: { type: "array", items: { type: "boolean" } },
    },
  };
  expect(
    invalid(free, { text: "x".repeat(DEFAULT_MAX_LENGTH) }),
  ).toBeUndefined();
  expect(invalid(free, { text: "x".repeat(DEFAULT_MAX_LENGTH + 1) })).toBe(
    "/text is too long",
  );
  const many = new Array(DEFAULT_MAX_ITEMS + 1).fill(true);
  expect(invalid(free, { list: many })).toBe("/list has too many items");
  const parsed: unknown = JSON.parse('{"toString": 1, "__proto__": 2}');
  expect(invalid(free, parsed)).toBe("/toString is not a known property");
});

test("a published schema says that unknown properties are refused", () => {
  const shown = published(EVENT);
  expect(shown).toMatchObject({ type: "object", additionalProperties: false });
  const open = published({
    type: "array",
    items: { type: "object", additionalProperties: true },
  });
  expect(open).toEqual({
    type: "array",
    items: { type: "object", additionalProperties: true },
  });
});
