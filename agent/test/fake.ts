// A fake OpenRouter, an HTTP server on loopback that answers as
// OpenRouter does with what a test scripts, and a fake service that
// answers the agent's MCP requests.

import type { Mcp } from "../src/agent.ts";

/** One completion the fake streams: its text, in pieces, and its tool
 * calls, each with its arguments as JSON text. */
export interface Scripted {
  readonly text?: readonly string[];
  readonly calls?: readonly { name: string; arguments: string }[];
  readonly tokens?: number;
  readonly cost?: number;
  /** Pieces of `reasoning_details`, each streamed in a delta of its
   * own before the text. */
  readonly reasoning?: readonly Record<string, unknown>[];
  /** The tokens of the prompt, and of those read from the cache. */
  readonly prompt?: number;
  readonly cached?: number;
  /** The `finish_reason`, `length` for a completion cut off at the
   * request's `max_tokens`; by default `tool_calls` or `stop`. */
  readonly finish?: string;
  /** The provider OpenRouter names in each event. */
  readonly provider?: string;
}

export interface FakeOpenRouter {
  readonly url: string;
  /** The bodies of the completions asked for, and their headers. */
  readonly asked: { body: Record<string, unknown>; auth: string | null }[];
  /** The IDs whose statistics were asked for. */
  readonly generations: string[];
  stop(): void;
}

export const MODELS = {
  data: [
    {
      id: "anthropic/claude-sonnet-5.6",
      name: "Anthropic: Claude Sonnet 5.6",
      supported_parameters: ["tools", "tool_choice", "reasoning"],
      reasoning: {
        mandatory: true,
        supported_efforts: ["max", "xhigh", "high", "medium", "low"],
        default_effort: "medium",
      },
    },
    {
      id: "openai/gpt-6-luna",
      name: "OpenAI: GPT-6 Luna",
      supported_parameters: ["tools", "tool_choice", "reasoning"],
      reasoning: {
        mandatory: false,
        default_enabled: true,
        supported_efforts: ["max", "xhigh", "high", "medium", "low", "none"],
        default_effort: "medium",
      },
    },
    {
      id: "plain/tools",
      name: "Plain: Tools",
      supported_parameters: ["tools", "temperature"],
    },
    {
      id: "small/output",
      name: "Small: Output",
      supported_parameters: ["tools"],
      top_provider: { max_completion_tokens: 8192 },
    },
    {
      id: "old/no-tools",
      name: "Old: No Tools",
      supported_parameters: ["temperature"],
    },
  ],
};

/** What the fake's statistics of a generation say: of any. */
export const GENERATION_STATS = {
  native_tokens_prompt: 900,
  native_tokens_completion: 600,
  native_tokens_cached: 800,
  total_cost: 0.0005,
};

function sse(script: Scripted, id: string): string {
  const events: unknown[] = [];
  for (const piece of script.reasoning ?? []) {
    events.push({ choices: [{ delta: { reasoning_details: [piece] } }] });
  }
  for (const piece of script.text ?? []) {
    events.push({ choices: [{ delta: { content: piece } }] });
  }
  (script.calls ?? []).forEach((call, index) => {
    const half = Math.floor(call.arguments.length / 2);
    events.push({
      choices: [
        {
          delta: {
            tool_calls: [
              {
                index,
                id: `call_${index}`,
                type: "function",
                function: {
                  name: call.name,
                  arguments: call.arguments.slice(0, half),
                },
              },
            ],
          },
        },
      ],
    });
    events.push({
      choices: [
        {
          delta: {
            tool_calls: [
              { index, function: { arguments: call.arguments.slice(half) } },
            ],
          },
        },
      ],
    });
  });
  events.push({
    choices: [
      {
        delta: {},
        finish_reason: script.finish ?? (script.calls ? "tool_calls" : "stop"),
        ...(script.finish === undefined
          ? {}
          : { native_finish_reason: `native_${script.finish}` }),
      },
    ],
    usage: {
      prompt_tokens: script.prompt ?? 1,
      completion_tokens: 1,
      total_tokens: script.tokens ?? 100,
      cost: script.cost ?? 0.001,
      prompt_tokens_details: { cached_tokens: script.cached ?? 0 },
    },
  });
  const provider = {
    id,
    ...(script.provider === undefined ? {} : { provider: script.provider }),
  };
  return `: OPENROUTER PROCESSING\n\n${events
    .map(
      (event) =>
        `data: ${JSON.stringify({ ...provider, ...(event as object) })}\n\n`,
    )
    .join("")}data: [DONE]\n\n`;
}

/** Starts a fake that streams `scripts`, one for each completion asked
 * for, in order; past the last it answers 500. */
export function fakeOpenRouter(scripts: readonly Scripted[]): FakeOpenRouter {
  const asked: FakeOpenRouter["asked"] = [];
  const generations: string[] = [];
  let next = 0;
  const server = Bun.serve({
    hostname: "127.0.0.1",
    port: 0,
    async fetch(request) {
      const path = new URL(request.url).pathname;
      if (path === "/api/v1/models") {
        return Response.json(MODELS);
      }
      if (path === "/api/v1/generation") {
        const id = new URL(request.url).searchParams.get("id") ?? "";
        generations.push(id);
        return Response.json({ data: { id, ...GENERATION_STATS } });
      }
      if (path !== "/api/v1/chat/completions") {
        return new Response("no", { status: 404 });
      }
      asked.push({
        body: (await request.json()) as Record<string, unknown>,
        auth: request.headers.get("authorization"),
      });
      const script = scripts[next];
      next += 1;
      if (!script) {
        return Response.json(
          { error: { message: "no more scripted", code: 500 } },
          { status: 500 },
        );
      }
      return new Response(sse(script, `gen-${next - 1}`), {
        headers: { "Content-Type": "text/event-stream" },
      });
    },
  });
  return {
    url: `http://127.0.0.1:${server.port}/api/v1`,
    asked,
    generations,
    stop: () => server.stop(true),
  };
}

/** The tools the fake service lists, as the service lists Calendar's. */
export const CALENDAR_TOOLS = {
  tools: [
    {
      name: "calendar.list_events",
      title: "List events",
      description: "The events on the days.",
      inputSchema: { type: "object", properties: {} },
      annotations: { readOnlyHint: true },
    },
    {
      name: "calendar.create_event",
      title: "Create an event",
      description: "Makes an event.",
      inputSchema: {
        type: "object",
        properties: { title: { type: "string" } },
        required: ["title"],
      },
      annotations: { readOnlyHint: false },
      _meta: { "dev.wireos/asksUser": true },
    },
  ],
};

/** A fake service: lists `tools`, answers `server/discover` with
 * `discovered`, and each call with `answer`. */
export function fakeService(
  answer: (name: string, args: unknown) => unknown = () => ({
    content: [{ type: "text", text: '{"ok":true}' }],
    isError: false,
  }),
  tools: unknown = CALENDAR_TOOLS,
  discovered: unknown = { capabilities: { tools: {} } },
): Mcp & { requests: { method: string; params: Record<string, unknown> }[] } {
  const requests: { method: string; params: Record<string, unknown> }[] = [];
  return {
    requests,
    async request(method, params = {}) {
      requests.push({ method, params });
      if (method === "tools/list") {
        return tools;
      }
      if (method === "server/discover") {
        return discovered;
      }
      return answer(params["name"] as string, params["arguments"]);
    },
  };
}
