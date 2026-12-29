import { expect, test } from "bun:test";
import { NARROW_ADVANCE, isWide, widthOf, wrap } from "../src/wrap.ts";

const SIZE = 10;
/** The width of `n` narrow characters. */
const narrow = (n: number) => n * NARROW_ADVANCE * SIZE;

test("words break at spaces within the width", () => {
  expect(wrap("Lunch with Amy on Friday at noon", narrow(16), SIZE)).toEqual([
    "Lunch with Amy",
    "on Friday at",
    "noon",
  ]);
  for (const line of wrap(
    "Lunch with Amy on Friday at noon",
    narrow(16),
    SIZE,
  )) {
    expect(widthOf(line, SIZE)).toBeLessThanOrEqual(narrow(16));
  }
});

test("Chinese and Japanese break between characters", () => {
  expect(isWide("\u4e2d")).toBe(true);
  expect(isWide("a")).toBe(false);
  // Four ideographs to a line of 4 ems.
  expect(
    wrap("\u661f\u671f\u4e94\u4e2d\u5348\u548cAmy\u5403\u98ef", 4 * SIZE, SIZE),
  ).toEqual(["\u661f\u671f\u4e94\u4e2d", "\u5348\u548cAmy", "\u5403\u98ef"]);
});

test("a word longer than a line breaks between its characters", () => {
  expect(wrap("abcdefghij", narrow(4), SIZE)).toEqual(["abcd", "efgh", "ij"]);
});

test("its own line breaks are kept, and at most a few lines end in an ellipsis", () => {
  expect(wrap("one\ntwo", narrow(20), SIZE)).toEqual(["one", "two"]);
  const lines = wrap("one two three four five six", narrow(9), SIZE, 2);
  expect(lines).toEqual(["one two", "three\u2026"]);
});
