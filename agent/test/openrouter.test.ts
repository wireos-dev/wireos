import { afterEach, expect, test } from "bun:test";
import { explained, OpenRouter, OpenRouterError } from "../src/openrouter.ts";
import { type FakeOpenRouter, fakeOpenRouter } from "./fake.ts";

const KEY = "sk-or-v1-fake";
let fake: FakeOpenRouter | undefined;

afterEach(() => fake?.stop());

function client(scripts: Parameters<typeof fakeOpenRouter>[0]): OpenRouter {
  fake = fakeOpenRouter(scripts);
  return new OpenRouter({ apiKey: KEY, baseUrl: fake.url });
}

test("a model is found with its name and whether it calls tools", async () => {
  const openrouter = client([]);
  expect(await openrouter.model("anthropic/claude-sonnet-5.6")).toEqual({
    id: "anthropic/claude-sonnet-5.6",
    name: "Claude Sonnet 5.6",
    tools: true,
  });
  expect((await openrouter.model("old/no-tools")).tools).toBe(false);
  await expect(openrouter.model("no/such")).rejects.toThrow(
    "has no model no/such",
  );
});

test("a completion streams its text, its tool calls, and its usage", async () => {
  const openrouter = client([
    {
      text: ["Let me ", "look."],
      calls: [{ name: "list_events", arguments: '{"from":"2026-12-30"}' }],
      tokens: 1240,
      cost: 0.004,
    },
  ]);
  const seen: string[] = [];
  const tool = {
    type: "function" as const,
    function: { name: "list_events", description: "d", parameters: {} },
  };
  const completion = await openrouter.complete(
    "m/x",
    [{ role: "user", content: "hi" }],
    [tool],
    (text) => seen.push(text),
  );
  expect(seen).toEqual(["Let me ", "Let me look."]);
  expect(completion).toEqual({
    text: "Let me look.",
    toolCalls: [
      { id: "call_0", name: "list_events", arguments: '{"from":"2026-12-30"}' },
    ],
    usage: { tokens: 1240, cost: 0.004 },
  });
  const asked = fake?.asked[0];
  expect(asked?.auth).toBe(`Bearer ${KEY}`);
  expect(asked?.body).toMatchObject({
    model: "m/x",
    stream: true,
    usage: { include: true },
    tools: [tool],
  });
});

test("a refusal says OpenRouter's reason and never the key", async () => {
  const openrouter = client([]);
  const error = await openrouter.complete("m/x", [], []).catch((e) => e);
  expect(error).toBeInstanceOf(OpenRouterError);
  expect(String(error)).toContain("OpenRouter answered 500: no more scripted");
  expect(String(error)).not.toContain(KEY);
});

test("a documented error code is said in words a user can act on", () => {
  expect(explained(402, "Insufficient credits")).toBe(
    "The OpenRouter account is out of credits: add credits at " +
      "https://openrouter.ai/settings/credits (OpenRouter answered 402: Insufficient credits)",
  );
  expect(explained(429, undefined)).toStartWith("Too many requests");
  // An undocumented one is said as OpenRouter said it.
  expect(explained(500, "boom")).toBe("OpenRouter answered 500: boom");
  expect(explained(undefined, "boom")).toBe(
    "OpenRouter answered an error: boom",
  );
});

test("a refusal for want of credits says so", async () => {
  const refusing = Bun.serve({
    port: 0,
    fetch: () =>
      Response.json(
        { error: { code: 402, message: "Insufficient credits" } },
        { status: 402 },
      ),
  });
  try {
    const openrouter = new OpenRouter({
      apiKey: KEY,
      baseUrl: `http://127.0.0.1:${refusing.port}`,
    });
    const error = await openrouter.complete("m/x", [], []).catch((e) => e);
    expect(error).toBeInstanceOf(OpenRouterError);
    expect(String(error)).toContain("out of credits");
    expect(String(error)).not.toContain(KEY);
  } finally {
    refusing.stop(true);
  }
});

test("a server that cannot be reached is said", async () => {
  const openrouter = new OpenRouter({
    apiKey: KEY,
    baseUrl: "http://127.0.0.1:9/api/v1",
  });
  await expect(openrouter.model("m/x")).rejects.toThrow("cannot be reached");
});
