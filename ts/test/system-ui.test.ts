import { expect, test } from "bun:test";
import { systemUiEvent } from "../src/index.ts";

const PROMPT = {
  app: { name: "Calendar", color: "#ff3b30" },
  model: "anthropic/claude-sonnet-5.6",
  height: 64,
  state: "asking",
  exchanges: [
    { prompt: "Lunch with Amy", reply: "Which day?", done: [], failed: false },
    {
      prompt: "Friday",
      reply: "Adding",
      doing: "Create an event",
      working: { tokens: 12345, approximate: true, seconds: 42 },
      done: ["Create an event"],
      failed: false,
    },
  ],
  usage: {
    model: "Claude Sonnet 5.6",
    tokens: 1240,
    cost: 0.004,
    promptTokens: 1000,
    cachedTokens: 720,
    requests: 2,
  },
  total: { cost: 0.012, requests: 5 },
};

test("the prompt field is told with its conversation and what it cost", () => {
  const event = systemUiEvent("systemUi.promptChanged", { prompt: PROMPT });
  expect(event).toEqual({
    kind: "prompt",
    prompt: {
      ...PROMPT,
      state: "asking",
      app: { name: "Calendar", color: 0xff3b30 },
    },
  } as never);
  expect(systemUiEvent("systemUi.promptChanged", { prompt: null })).toEqual({
    kind: "prompt",
    prompt: undefined,
  });
});

test("the field says when the app asks its user, and nothing else does", () => {
  const event = systemUiEvent("systemUi.promptChanged", {
    prompt: { ...PROMPT, appAsks: true },
  });
  expect(event).toMatchObject({ prompt: { appAsks: true } });
  const other = systemUiEvent("systemUi.promptChanged", {
    prompt: { ...PROMPT, appAsks: "yes" },
  });
  expect(other).toEqual(
    systemUiEvent("systemUi.promptChanged", { prompt: PROMPT }),
  );
});

test("a usage without the cache's counts counts none", () => {
  const usage = { model: "M", tokens: 10, cost: 0, requests: 1 };
  const event = systemUiEvent("systemUi.promptChanged", {
    prompt: { ...PROMPT, usage },
  });
  expect(event).toMatchObject({
    prompt: { usage: { ...usage, promptTokens: 0, cachedTokens: 0 } },
  });
});

test("a prompt field that is not as the service sends it is dropped", () => {
  for (const broken of [
    { ...PROMPT, state: "thinking" },
    { ...PROMPT, height: -1 },
    { ...PROMPT, exchanges: [{ prompt: 1 }] },
    { ...PROMPT, usage: { tokens: "many" } },
    { ...PROMPT, total: undefined },
    { ...PROMPT, place: "dock" },
  ]) {
    expect(
      systemUiEvent("systemUi.promptChanged", { prompt: broken }),
    ).toBeUndefined();
  }
});

test("the home screen's field says that it is the home screen's", () => {
  const event = systemUiEvent("systemUi.promptChanged", {
    prompt: { ...PROMPT, place: "home" },
  });
  expect(event).toMatchObject({ kind: "prompt", prompt: { place: "home" } });
});

test("the field under an AI-generated app says so, and whether a change can be undone", () => {
  const event = systemUiEvent("systemUi.promptChanged", {
    prompt: { ...PROMPT, place: "change", canUndo: true },
  });
  expect(event).toMatchObject({
    kind: "prompt",
    prompt: { place: "change", canUndo: true },
  });
  // Only that field can undo.
  const home = systemUiEvent("systemUi.promptChanged", {
    prompt: { ...PROMPT, place: "home", canUndo: true },
  });
  expect(home).toMatchObject({ prompt: { place: "home" } });
  expect(JSON.stringify(home)).not.toContain("canUndo");
});

test("how far the agent is must be counts", () => {
  const exchange = { prompt: "p", reply: "", done: [], failed: false };
  const told = (working: unknown) =>
    systemUiEvent("systemUi.promptChanged", {
      prompt: { ...PROMPT, exchanges: [{ ...exchange, working }] },
    });
  expect(told({ tokens: 10, seconds: 2 })).toMatchObject({
    prompt: {
      exchanges: [{ working: { tokens: 10, approximate: false, seconds: 2 } }],
    },
  });
  expect(told({ tokens: "10", seconds: 2 })).toBeUndefined();
});
