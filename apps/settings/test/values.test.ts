import { expect, test } from "bun:test";
import type { SettingInfo } from "wireos";
import {
  atFraction,
  fit,
  fraction,
  shown,
  stepOf,
  stepped,
} from "../src/values.ts";

const SIZE: SettingInfo = {
  key: "fontSize",
  title: "Text Size",
  type: "integer",
  minimum: 12,
  maximum: 28,
  default: 16,
  value: 16,
  isSet: false,
};

test("a number steps by its step, and not past its bounds", () => {
  expect(stepOf(SIZE)).toBe(1);
  expect(stepped(SIZE, true)).toBe(17);
  expect(stepped({ ...SIZE, value: 28 }, true)).toBeUndefined();
  expect(stepped({ ...SIZE, value: 12 }, false)).toBeUndefined();
  const length = { ...SIZE, minimum: 15, maximum: 240, step: 15, value: 60 };
  expect(stepped(length, true)).toBe(75);
  const ratio = {
    ...SIZE,
    type: "number" as const,
    minimum: 0,
    maximum: 1,
    value: 0.3,
  };
  expect(stepOf(ratio)).toBe(0.01);
  expect(stepped(ratio, true)).toBe(0.31);
  expect(fit({ ...ratio, step: 0.1 }, 0.30000000000000004)).toBe(0.3);
});

test("a slider is the fraction of the way between the bounds", () => {
  expect(fraction(SIZE)).toBe(0.25);
  expect(atFraction(SIZE, 0.5)).toBe(20);
  expect(atFraction(SIZE, 2)).toBe(28);
  expect(atFraction(SIZE, -1)).toBe(12);
  expect(fraction({ ...SIZE, maximum: undefined })).toBeUndefined();
});

test("a value is shown by its title", () => {
  const start: SettingInfo = {
    key: "start",
    title: "Start",
    type: "string",
    enum: ["title", "body"],
    enumTitles: ["Title", "Body"],
    default: "title",
    value: "title",
    isSet: false,
  };
  expect(shown(start, "body")).toBe("Body");
  expect(shown(start, "other")).toBe("other");
  const theme = {
    ...start,
    enum: undefined,
    enumTitles: undefined,
    choiceCount: 3,
    enumDefaultTitle: "Own Colors",
  };
  expect(shown(theme, "")).toBe("Own Colors");
  expect(shown(theme, "Nord")).toBe("Nord");
  expect(shown(SIZE, 18)).toBe("18");
  expect(shown(SIZE, true)).toBe("On");
});
