import { expect, test } from "bun:test";
import { parsePrompt, parseStart } from "../src/messages.ts";

test("agent.start needs a key and a model, and takes a base URL", () => {
  expect(parseStart({ apiKey: "k", model: "a/b" })).toEqual({
    apiKey: "k",
    model: "a/b",
  });
  expect(
    parseStart({ apiKey: "k", model: "a/b", baseUrl: "http://x" })?.baseUrl,
  ).toBe("http://x");
  expect(parseStart({ apiKey: "", model: "a/b" })).toBeUndefined();
  expect(parseStart({ model: "a/b" })).toBeUndefined();
});

test("agent.prompt needs its number, its app, and its text", () => {
  const app = { id: "calendar", name: "Calendar" };
  expect(parsePrompt({ prompt: 3, app, text: "hi", timeZone: "UTC" })).toEqual({
    prompt: 3,
    app,
    text: "hi",
    timeZone: "UTC",
  });
  expect(parsePrompt({ prompt: 1.5, app, text: "hi" })).toBeUndefined();
  expect(parsePrompt({ prompt: 1, app, text: "" })).toBeUndefined();
  expect(parsePrompt({ prompt: 1, text: "hi" })).toBeUndefined();
});
