import { expect, test } from "bun:test";
import { parsePrompt, parseStart } from "../src/messages.ts";

test("agent.start needs a key, and takes a base URL and tracing", () => {
  expect(parseStart({ apiKey: "k" })).toEqual({
    apiKey: "k",
    trace: false,
    writeNudge: false,
  });
  expect(parseStart({ apiKey: "k", writeNudge: true })?.writeNudge).toBe(true);
  expect(parseStart({ apiKey: "k", writeNudge: "yes" })).toBeUndefined();
  expect(parseStart({ apiKey: "k", trace: true })?.trace).toBe(true);
  expect(parseStart({ apiKey: "k", trace: 1 })).toBeUndefined();
  expect(parseStart({ apiKey: "k", baseUrl: "http://x" })?.baseUrl).toBe(
    "http://x",
  );
  expect(parseStart({ apiKey: "" })).toBeUndefined();
  expect(parseStart({ trace: true })).toBeUndefined();
});

test("agent.prompt needs its number, its app, its text, and its model", () => {
  const app = { id: "calendar", name: "Calendar" };
  const model = "openai/gpt-6-luna";
  expect(
    parsePrompt({ prompt: 3, app, text: "hi", model, timeZone: "UTC" }),
  ).toEqual({ prompt: 3, app, text: "hi", model, timeZone: "UTC" });
  expect(parsePrompt({ prompt: 1.5, app, text: "hi", model })).toBeUndefined();
  expect(parsePrompt({ prompt: 1, app, text: "", model })).toBeUndefined();
  expect(parsePrompt({ prompt: 1, text: "hi", model })).toBeUndefined();
  expect(parsePrompt({ prompt: 1, app, text: "hi" })).toBeUndefined();
  expect(
    parsePrompt({ prompt: 1, app, text: "hi", model: "x".repeat(129) }),
  ).toBeUndefined();
});

test("agent.prompt of the kind change carries the app it changes, and only it", () => {
  const app = { id: "generator", name: "Tips" };
  const model = "openai/gpt-6-luna";
  const change = {
    program: "generated-1",
    icon: "%",
    color: "#2f6fde",
    hosts: ["api.example.com"],
  };
  const base = { prompt: 3, app, text: "yellow", model };
  expect(parsePrompt({ ...base, kind: "change", change })).toEqual({
    ...base,
    kind: "change",
    change,
  });
  expect(parsePrompt({ ...base, kind: "change" })).toBeUndefined();
  expect(parsePrompt({ ...base, kind: "generate", change })).toBeUndefined();
  for (const bad of [
    { ...change, color: "blue" },
    { ...change, hosts: "a.com" },
    { ...change, program: "" },
  ]) {
    expect(
      parsePrompt({ ...base, kind: "change", change: bad }),
    ).toBeUndefined();
  }
});
