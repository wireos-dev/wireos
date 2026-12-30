import { afterEach, expect, test } from "bun:test";
import {
  EARLY,
  cutOff,
  explained,
  NO_USAGE,
  OpenRouter,
  OpenRouterError,
  retryWait,
  streamedChars,
  usageOf,
  withBreakpoints,
} from "../src/openrouter.ts";
import type { ChatMessage } from "../src/openrouter.ts";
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
    reasoning: {
      efforts: ["max", "xhigh", "high", "medium", "low"],
      defaultEffort: "medium",
    },
  });
  expect((await openrouter.model("old/no-tools")).tools).toBe(false);
  expect((await openrouter.model("plain/tools")).reasoning).toBeUndefined();
  expect((await openrouter.model("small/output")).maxCompletionTokens).toBe(
    8192,
  );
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
      prompt: 1000,
      cached: 720,
    },
  ]);
  const seen: string[] = [];
  const streamed: number[] = [];
  const tool = {
    type: "function" as const,
    function: { name: "list_events", description: "d", parameters: {} },
  };
  const completion = await openrouter.complete(
    "m/x",
    [{ role: "user", content: "hi" }],
    [tool],
    (text) => seen.push(text),
    { onStreamed: (chars) => streamed.push(chars) },
  );
  expect(seen).toEqual(["Let me ", "Let me look."]);
  // The text, then the call's name and arguments, in two pieces.
  expect(streamed).toEqual([7, 12, 12 + 11 + 10, 12 + 11 + 21]);
  expect(completion).toEqual({
    text: "Let me look.",
    finishReason: "tool_calls",
    toolCalls: [
      { id: "call_0", name: "list_events", arguments: '{"from":"2026-12-30"}' },
    ],
    usage: {
      tokens: 1240,
      cost: 0.004,
      promptTokens: 1000,
      cachedTokens: 720,
      cacheWriteTokens: 0,
    },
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
  expect(explained(401, "No auth credentials found")).toStartWith(
    "OpenRouter refused the API key",
  );
  expect(explained(401, undefined)).toContain("Settings \u203a System");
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

/** A server that answers with each status in turn, then with a model
 * list, and counts what it was asked. */
function refusingThen(
  statuses: readonly number[],
  headers: Record<string, string> = {},
) {
  let asked = 0;
  const server = Bun.serve({
    port: 0,
    fetch: () => {
      const status = statuses[asked];
      asked += 1;
      return status === undefined
        ? Response.json({
            data: [
              { id: "m/x", name: "M: X", supported_parameters: ["tools"] },
            ],
          })
        : Response.json(
            { error: { code: status, message: "busy" } },
            { status, headers },
          );
    },
  });
  return { server, asked: () => asked };
}

test("too many requests are tried again, and then answered", async () => {
  const { server, asked } = refusingThen([429, 503]);
  try {
    const openrouter = new OpenRouter({
      apiKey: KEY,
      baseUrl: `http://127.0.0.1:${server.port}`,
      retryDelaysMs: [0, 0, 0],
    });
    expect((await openrouter.model("m/x")).name).toBe("X");
    expect(asked()).toBe(3);
  } finally {
    server.stop(true);
  }
});

test("retries end, and the last refusal is said", async () => {
  const { server, asked } = refusingThen([429, 429, 429, 429, 429]);
  try {
    const openrouter = new OpenRouter({
      apiKey: KEY,
      baseUrl: `http://127.0.0.1:${server.port}`,
      retryDelaysMs: [0, 0],
    });
    await expect(openrouter.model("m/x")).rejects.toThrow("Too many requests");
    expect(asked()).toBe(3);
  } finally {
    server.stop(true);
  }
});

test("a refusal that does not pass is not tried again", async () => {
  const { server, asked } = refusingThen([402]);
  try {
    const openrouter = new OpenRouter({
      apiKey: KEY,
      baseUrl: `http://127.0.0.1:${server.port}`,
      retryDelaysMs: [0, 0, 0],
    });
    await expect(openrouter.model("m/x")).rejects.toThrow("out of credits");
    expect(asked()).toBe(1);
  } finally {
    server.stop(true);
  }
});

test("a Retry-After too long is not waited for", async () => {
  const { server, asked } = refusingThen([429], { "Retry-After": "3600" });
  try {
    const openrouter = new OpenRouter({
      apiKey: KEY,
      baseUrl: `http://127.0.0.1:${server.port}`,
      retryDelaysMs: [0, 0, 0],
    });
    await expect(openrouter.model("m/x")).rejects.toThrow("Too many requests");
    expect(asked()).toBe(1);
  } finally {
    server.stop(true);
  }
});

test("the wait before a retry has jitter, and heeds Retry-After", () => {
  expect(retryWait(1000, null, 0)).toBe(500);
  expect(retryWait(1000, null, 1)).toBe(1000);
  expect(retryWait(1000, "5", 0.5)).toBe(5000);
  expect(retryWait(1000, "0", 1)).toBe(1000);
  expect(retryWait(1000, "a date", 0)).toBe(500);
  expect(retryWait(1000, "31", 0)).toBeUndefined();
});

test("a completion cut off says so, with the provider's reason and name", async () => {
  const openrouter = client([
    { text: ["Let"], finish: "length", provider: "Cohere" },
  ]);
  const completion = await openrouter.complete("m/x", [], []);
  expect(completion).toMatchObject({
    finishReason: "length",
    nativeFinishReason: "native_length",
    provider: "Cohere",
  });
  expect(cutOff(completion)).toBe(true);
});

test("a completion that reasons too long is ended, and its usage asked for", async () => {
  fake = fakeOpenRouter([
    {
      reasoning: [
        { type: "reasoning.text", text: "a".repeat(10), index: 0 },
        { type: "reasoning.text", text: "b".repeat(10), index: 0 },
        { type: "reasoning.text", text: "c".repeat(10), index: 0 },
      ],
      text: ["never seen"],
    },
  ]);
  const openrouter = new OpenRouter({
    apiKey: KEY,
    baseUrl: fake.url,
    generationWaitsMs: [0],
  });
  const completion = await openrouter.complete("m/x", [], [], () => {}, {
    stopEarly: (chars) => chars >= 20,
  });
  expect(completion.finishReason).toBe(EARLY);
  expect(completion.text).toBe("");
  expect(completion.reasoningDetails).toEqual([
    { type: "reasoning.text", text: "a".repeat(10) + "b".repeat(10), index: 0 },
  ]);
  expect(fake.generations).toEqual(["gen-0"]);
  expect(completion.usage).toEqual({
    tokens: 1500,
    cost: 0.0005,
    promptTokens: 900,
    cachedTokens: 800,
    cacheWriteTokens: 0,
  });
});

/** A server that streams `chunks` of a completion, each after `gapMs`. */
function slowServer(chunks: readonly string[], gapMs: number) {
  return Bun.serve({
    hostname: "127.0.0.1",
    port: 0,
    fetch() {
      const stream = new ReadableStream<Uint8Array>({
        async start(out) {
          for (const chunk of chunks) {
            await Bun.sleep(gapMs);
            out.enqueue(new TextEncoder().encode(chunk));
          }
          out.close();
        },
      });
      return new Response(stream, {
        headers: { "Content-Type": "text/event-stream" },
      });
    },
  });
}

test("a completion may stream longer than the timeout, but not fall silent for it", async () => {
  const piece = (text: string) =>
    `data: ${JSON.stringify({ choices: [{ delta: { content: text } }] })}\n\n`;
  const chunks = ["a", "b", "c", "d", "e"].map(piece);
  // Five gaps of 40 ms, under a timeout of 100 ms each, 200 ms in all.
  const steady = slowServer([...chunks, "data: [DONE]\n\n"], 40);
  const silent = slowServer([piece("a")], 300);
  try {
    const fine = new OpenRouter({
      apiKey: KEY,
      baseUrl: `http://127.0.0.1:${steady.port}`,
      timeoutMs: 100,
    });
    expect((await fine.complete("m/x", [], [])).text).toBe("abcde");
    const stuck = new OpenRouter({
      apiKey: KEY,
      baseUrl: `http://127.0.0.1:${silent.port}`,
      timeoutMs: 100,
    });
    await expect(stuck.complete("m/x", [], [])).rejects.toThrow("fell silent");
  } finally {
    steady.stop(true);
    silent.stop(true);
  }
});

test("a server that cannot be reached is said", async () => {
  const openrouter = new OpenRouter({
    apiKey: KEY,
    baseUrl: "http://127.0.0.1:9/api/v1",
  });
  await expect(openrouter.model("m/x")).rejects.toThrow("cannot be reached");
});

test("usage counts the cache's tokens, and nothing that is not a count", () => {
  expect(
    usageOf({
      total_tokens: 120,
      cost: 0.01,
      prompt_tokens: 100,
      prompt_tokens_details: { cached_tokens: 60, cache_write_tokens: 30 },
    }),
  ).toEqual({
    tokens: 120,
    cost: 0.01,
    promptTokens: 100,
    cachedTokens: 60,
    cacheWriteTokens: 30,
  });
  expect(
    usageOf({ total_tokens: "9", prompt_tokens: -1, prompt_tokens_details: 3 }),
  ).toEqual(NO_USAGE);
});

test("Anthropic's models are sent breakpoints at the system prompt and the last two ends", () => {
  const messages: ChatMessage[] = [
    { role: "system", content: "S" },
    { role: "user", content: "first" },
    { role: "assistant", content: "Which day?" },
    { role: "user", content: "Friday" },
    {
      role: "assistant",
      content: null,
      tool_calls: [
        { id: "c", type: "function", function: { name: "f", arguments: "{}" } },
      ],
    },
    { role: "tool", tool_call_id: "c", content: "result" },
  ];
  const marked = (sent: readonly unknown[]) =>
    sent.flatMap((message, at) =>
      JSON.stringify(message).includes("cache_control") ? [at] : [],
    );
  const sent = withBreakpoints("anthropic/claude-haiku-5.5", messages);
  expect(marked(sent)).toEqual([0, 3, 5]);
  expect(sent[5]).toEqual({
    role: "tool",
    tool_call_id: "c",
    content: [
      { type: "text", text: "result", cache_control: { type: "ephemeral" } },
    ],
  });
  // A conversation of one prompt marks its system prompt and its end.
  expect(
    marked(withBreakpoints("anthropic/claude-haiku-5.5", messages.slice(0, 2))),
  ).toEqual([0, 1]);
  // Other providers cache by themselves, and are sent the messages as
  // they are.
  expect(withBreakpoints("openai/gpt-6-luna", messages)).toBe(messages);
});

test("the reasoning's streamed pieces are put together, and asked for", async () => {
  const openrouter = client([
    {
      reasoning: [
        { type: "reasoning.summary", summary: "**Plan**\nI", index: 0 },
        { type: "reasoning.summary", summary: " look.", index: 0 },
        {
          type: "reasoning.encrypted",
          data: "gAAA",
          id: "rs_1",
          format: "openai-responses-v1",
          index: 1,
        },
        { type: "reasoning.text", text: "Think", index: 2 },
        { type: "reasoning.text", text: "ing.", index: 2 },
        { type: "reasoning.text", signature: "sig", index: 2 },
      ],
      text: ["Done."],
    },
  ]);
  const seen: string[] = [];
  const completion = await openrouter.complete(
    "m/x",
    [{ role: "user", content: "hi" }],
    [],
    (text) => seen.push(text),
    { reasoning: { effort: "medium" } },
  );
  expect(completion.reasoningDetails).toEqual([
    { type: "reasoning.summary", summary: "**Plan**\nI look.", index: 0 },
    {
      type: "reasoning.encrypted",
      data: "gAAA",
      id: "rs_1",
      format: "openai-responses-v1",
      index: 1,
    },
    { type: "reasoning.text", text: "Thinking.", signature: "sig", index: 2 },
  ]);
  // The reasoning is never part of the text that is shown.
  expect(seen).toEqual(["Done."]);
  expect(completion.text).toBe("Done.");
  expect(fake?.asked[0]?.body["reasoning"]).toEqual({ effort: "medium" });
});

test("what streams is counted from the text, the readable reasoning, and the calls", () => {
  expect(streamedChars({ content: "abcd" })).toBe(4);
  expect(streamedChars({ reasoning: "think" })).toBe(5);
  // The details, when there are, and not the same reasoning again as
  // text; an encrypted piece is not counted.
  expect(
    streamedChars({
      reasoning: "think",
      reasoning_details: [
        { type: "reasoning.text", text: "think" },
        { type: "reasoning.summary", summary: "ab" },
        { type: "reasoning.encrypted", data: "x".repeat(500) },
      ],
    }),
  ).toBe(7);
  expect(
    streamedChars({
      tool_calls: [{ index: 0, function: { name: "f", arguments: '{"a"' } }],
    }),
  ).toBe(5);
  expect(streamedChars({ content: 5, tool_calls: "no" })).toBe(0);
});
