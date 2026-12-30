// OpenRouter's API, as far as the agent uses it: the list of models, to
// see that the model calls tools, and chat completions with tools,
// streamed, in OpenAI's format, with the tokens and the cost of each
// (https://openrouter.ai/docs).
//
// What comes back is untrusted text from the network: every field is
// checked for its type before it is used, and nothing here says the key.

import {
  type ReasoningDetail,
  type ReasoningInfo,
  ReasoningPieces,
  reasoningInfo,
} from "./reasoning.ts";
import { events } from "./sse.ts";

/** Where OpenRouter's API is. */
export const OPENROUTER_URL = "https://openrouter.ai/api/v1";

/** How long a request may go without a byte from OpenRouter: before
 * its answer begins, and between two pieces of it. Not how long the
 * whole may take: a round that writes an app streams up to
 * `GENERATE_MAX_TOKENS`, 32,000 tokens, and DeepSeek V4.1 Flash
 * streamed 16,000 in 62 seconds through Cohere, slower providers at a
 * quarter of that speed (docs/experiments/cut-off-rounds.md). While a model thinks without showing it,
 * OpenRouter sends comments, which count as bytes. */
export const REQUEST_TIMEOUT_MS = 120_000;

/** How long to wait before each retry of a request that OpenRouter
 * refused for a reason that passes (too many requests, a provider down
 * or busy), doubling, each with jitter. Three retries wait about 7
 * seconds in all, which a user waiting on the field can bear. */
export const RETRY_DELAYS_MS: readonly number[] = [1000, 2000, 4000];

/** The codes of refusals that pass and are worth a retry. A timeout
 * (408) is not: it has made the user wait long enough already. */
const PASSING = new Set([429, 502, 503]);

/** The longest wait a `Retry-After` may ask for; one longer is not
 * waited for, and the refusal is said. */
const MAX_RETRY_AFTER_MS = 30_000;

/** How long to wait before a retry: the delay with jitter, from half of
 * it to all of it, so that agents refused together do not come back
 * together; or what `Retry-After` asks for, if longer. Undefined if it
 * asks for more than {@link MAX_RETRY_AFTER_MS}. */
export function retryWait(
  delayMs: number,
  retryAfter: string | null,
  random: number = Math.random(),
): number | undefined {
  const jittered = delayMs / 2 + (random * delayMs) / 2;
  const seconds = retryAfter === null ? Number.NaN : Number(retryAfter);
  if (!Number.isFinite(seconds) || seconds < 0) {
    return jittered;
  }
  const asked = seconds * 1000;
  return asked > MAX_RETRY_AFTER_MS ? undefined : Math.max(jittered, asked);
}

/** The finish reason of a completion that the agent ended itself
 * (`CompleteOptions.stopEarly`); not one of OpenRouter's. */
export const EARLY = "early";

/** The waits before each request for the statistics of a generation
 * that the agent ended: OpenRouter had them between 3 and 7 seconds
 * after such a stream was cancelled, on 2026-12-30, and answered 404
 * before. About 20 seconds in all. */
export const GENERATION_WAITS_MS: readonly number[] = [3000, 3000, 5000, 8000];

/** The characters of a streamed completion that make a token, about,
 * for the tokens of one the agent ended if OpenRouter has no statistics
 * of it. */
const CHARS_PER_TOKEN_ESTIMATE = 4;

/** The most text of a completion that is kept: a reply is a few
 * sentences. */
const MAX_TEXT = 64 * 1024;

export interface ToolCall {
  readonly id: string;
  readonly name: string;
  /** The arguments, as the JSON text the model wrote. */
  readonly arguments: string;
}

/** A message of a conversation, as the API takes it. */
export type ChatMessage =
  | { readonly role: "system" | "user"; readonly content: string }
  | {
      readonly role: "assistant";
      readonly content: string | null;
      readonly tool_calls?: readonly {
        readonly id: string;
        readonly type: "function";
        readonly function: {
          readonly name: string;
          readonly arguments: string;
        };
      }[];
      /** The model's reasoning for this answer, given back unchanged
       * (reasoning.ts). */
      readonly reasoning_details?: readonly ReasoningDetail[];
      readonly reasoning?: string;
    }
  | {
      readonly role: "tool";
      readonly tool_call_id: string;
      readonly content: string;
    };

/** A tool, as the API takes it. */
export interface FunctionTool {
  readonly type: "function";
  readonly function: {
    readonly name: string;
    readonly description: string;
    readonly parameters: object;
  };
}

export interface Usage {
  readonly tokens: number;
  /** In US dollars, as OpenRouter reports it. */
  readonly cost: number;
  /** The tokens of the prompt, those read from the provider's cache
   * included, and of those, how many were read from it and how many
   * were written to it. */
  readonly promptTokens: number;
  readonly cachedTokens: number;
  readonly cacheWriteTokens: number;
}

/** No usage: what a completion without a report of it counts. */
export const NO_USAGE: Usage = {
  tokens: 0,
  cost: 0,
  promptTokens: 0,
  cachedTokens: 0,
  cacheWriteTokens: 0,
};

/** The usage of a completion, from OpenRouter's report of it: the
 * tokens read from and written to the cache are under
 * `prompt_tokens_details`, and are counted in `prompt_tokens`. */
export function usageOf(reported: Record<string, unknown>): Usage {
  const count = (from: unknown, key: string): number => {
    const value = isObject(from) ? from[key] : undefined;
    return typeof value === "number" && Number.isFinite(value) && value > 0
      ? value
      : 0;
  };
  const details = reported["prompt_tokens_details"];
  return {
    tokens: count(reported, "total_tokens"),
    cost: count(reported, "cost"),
    promptTokens: count(reported, "prompt_tokens"),
    cachedTokens: count(details, "cached_tokens"),
    cacheWriteTokens: count(details, "cache_write_tokens"),
  };
}

export interface Completion {
  readonly text: string;
  readonly toolCalls: readonly ToolCall[];
  readonly usage: Usage;
  /** Why it ended, as OpenRouter normalizes it: `stop`, `tool_calls`,
   * or `length` for a completion cut off at `max_tokens`; and as the
   * provider said it, and which provider OpenRouter sent it to. */
  readonly finishReason?: string;
  readonly nativeFinishReason?: string;
  readonly provider?: string;
  /** The model's reasoning, to give back to it, never to show: its
   * details as they came, or its text if it had none. */
  readonly reasoningDetails?: readonly ReasoningDetail[];
  readonly reasoning?: string;
}

export interface ModelInfo {
  readonly id: string;
  /** Its name to show, such as "Claude Sonnet 5.6", without the
   * provider that OpenRouter puts before a colon. */
  readonly name: string;
  /** Whether it takes tools. */
  readonly tools: boolean;
  /** What it says of its reasoning, if it reasons. */
  readonly reasoning?: ReasoningInfo;
  /** The most tokens of one completion that its main provider takes,
   * if OpenRouter says. */
  readonly maxCompletionTokens?: number;
}

/** Whether `completion` was cut off at the request's `max_tokens`. */
export function cutOff(completion: Completion): boolean {
  return completion.finishReason === "length";
}

/** OpenRouter refused a request, or the request failed. */
export class OpenRouterError extends Error {
  override name = "OpenRouterError";
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function text(value: unknown, longest = 256): string | undefined {
  return typeof value === "string" ? value.slice(0, longest) : undefined;
}

/** What OpenRouter's error codes mean, in words a user can act on:
 * https://openrouter.ai/docs/api-reference/errors. The code is the HTTP
 * status of a refused request, or the `code` of an error in the stream. */
const MEANINGS: ReadonlyMap<number, string> = new Map([
  [
    401,
    "OpenRouter refused the API key: it is not valid, or was revoked. Give another in Settings \u203a System, or put a valid one in the server's key file",
  ],
  [
    402,
    "The OpenRouter account is out of credits: add credits at https://openrouter.ai/settings/credits",
  ],
  [403, "OpenRouter's moderation refused the prompt"],
  [408, "The model took too long to answer"],
  [429, "Too many requests to the model: try again in a moment"],
  [502, "The model is down, or answered something that was not an answer"],
  [503, "No provider of the model can take the request now: try again later"],
]);

/** An error of OpenRouter's, as it is said: what it means, if its code
 * is one OpenRouter documents, then the code and OpenRouter's words. */
export function explained(
  code: number | undefined,
  said: string | undefined,
): string {
  const meaning = code === undefined ? undefined : MEANINGS.get(code);
  const raw = `OpenRouter answered ${code ?? "an error"}${said ? `: ${said}` : ""}`;
  return meaning === undefined ? raw : `${meaning} (${raw})`;
}

/** The message of an error that OpenRouter answered with, as far as it
 * is text. */
async function refusal(response: Response): Promise<string> {
  let said: string | undefined;
  try {
    const body: unknown = await response.json();
    if (isObject(body) && isObject(body["error"])) {
      said = text(body["error"]["message"]);
    }
  } catch {
    // Not JSON: the status says enough.
  }
  return explained(response.status, said);
}

export interface OpenRouterOptions {
  readonly apiKey: string;
  readonly baseUrl?: string;
  /** What makes the requests: `fetch`, or a test's. */
  readonly fetch?: typeof fetch;
  /** The waits before retries: {@link RETRY_DELAYS_MS}, or a test's. */
  readonly retryDelaysMs?: readonly number[];
  /** {@link REQUEST_TIMEOUT_MS}, or a test's. */
  readonly timeoutMs?: number;
  /** {@link GENERATION_WAITS_MS}, or a test's. */
  readonly generationWaitsMs?: readonly number[];
}

/** A client of OpenRouter, with one key. */
export class OpenRouter {
  private readonly apiKey: string;
  private readonly baseUrl: string;
  private readonly fetch: typeof fetch;
  private readonly retryDelaysMs: readonly number[];
  private readonly timeoutMs: number;
  private readonly generationWaitsMs: readonly number[];

  constructor(options: OpenRouterOptions) {
    this.apiKey = options.apiKey;
    this.baseUrl = (options.baseUrl ?? OPENROUTER_URL).replace(/\/$/, "");
    this.fetch = options.fetch ?? fetch;
    this.retryDelaysMs = options.retryDelaysMs ?? RETRY_DELAYS_MS;
    this.timeoutMs = options.timeoutMs ?? REQUEST_TIMEOUT_MS;
    this.generationWaitsMs = options.generationWaitsMs ?? GENERATION_WAITS_MS;
  }

  /** Sends a request, and again after a wait while OpenRouter refuses
   * it for a reason that passes. Only a refused request is sent again:
   * one that failed mid-answer may have done part of its work. */
  private async send(path: string, body?: object): Promise<Response> {
    for (let attempt = 0; ; attempt++) {
      const response = await this.sendOnce(path, body);
      const delay = this.retryDelaysMs[attempt];
      if (response.ok || !PASSING.has(response.status) || delay === undefined) {
        if (!response.ok) {
          throw new OpenRouterError(await refusal(response));
        }
        return response;
      }
      const wait = retryWait(delay, response.headers.get("retry-after"));
      if (wait === undefined) {
        throw new OpenRouterError(await refusal(response));
      }
      await response.body?.cancel();
      console.error(
        `agent: OpenRouter answered ${response.status}; trying again in ${Math.round(wait)} ms`,
      );
      await Bun.sleep(wait);
    }
  }

  private async sendOnce(path: string, body?: object): Promise<Response> {
    const controller = new AbortController();
    let timer = setTimeout(() => controller.abort(), this.timeoutMs);
    const touch = () => {
      clearTimeout(timer);
      timer = setTimeout(() => controller.abort(), this.timeoutMs);
    };
    const init: RequestInit = {
      method: body === undefined ? "GET" : "POST",
      headers: {
        Authorization: `Bearer ${this.apiKey}`,
        "Content-Type": "application/json",
        // OpenRouter's attribution of the requests to an app.
        "HTTP-Referer": "https://github.com/wireos-dev/wireos",
        "X-Title": "WireOS",
      },
      signal: controller.signal,
      ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    };
    let response: Response;
    try {
      response = await this.fetch(`${this.baseUrl}${path}`, init);
    } catch (error) {
      clearTimeout(timer);
      const why = error instanceof Error ? error.message : String(error);
      throw new OpenRouterError(`OpenRouter cannot be reached: ${why}`);
    }
    if (!response.body) {
      clearTimeout(timer);
      return response;
    }
    // The timer starts again with every chunk of the body, and stops
    // at its end.
    const watched = response.body.pipeThrough(
      new TransformStream<Uint8Array, Uint8Array>({
        transform(chunk, out) {
          touch();
          out.enqueue(chunk);
        },
        flush() {
          clearTimeout(timer);
        },
      }),
    );
    return new Response(watched, {
      status: response.status,
      statusText: response.statusText,
      headers: response.headers,
    });
  }

  /** What OpenRouter says of the model `id`. Throws if it has none. */
  async model(id: string): Promise<ModelInfo> {
    const body: unknown = await (await this.send("/models")).json();
    const models = isObject(body) ? body["data"] : undefined;
    const found = Array.isArray(models)
      ? models.find((model: unknown) => isObject(model) && model["id"] === id)
      : undefined;
    if (!isObject(found)) {
      throw new OpenRouterError(`OpenRouter has no model ${id}`);
    }
    const name = text(found["name"]) ?? id;
    const parameters = found["supported_parameters"];
    const reasoning = reasoningInfo(found);
    const top = isObject(found["top_provider"]) ? found["top_provider"] : {};
    const most = top["max_completion_tokens"];
    return {
      id,
      name: name.includes(": ") ? name.slice(name.indexOf(": ") + 2) : name,
      tools: Array.isArray(parameters) && parameters.includes("tools"),
      ...(reasoning === undefined ? {} : { reasoning }),
      ...(typeof most === "number" && Number.isInteger(most) && most > 0
        ? { maxCompletionTokens: most }
        : {}),
    };
  }

  /** The usage of the generation `id`, from OpenRouter's statistics of
   * it, which it has a few seconds after the generation ends: for a
   * completion the agent ended itself, whose stream never reached the
   * report of its usage. Undefined if it has none by the last wait. */
  async generationUsage(id: string | undefined): Promise<Usage | undefined> {
    if (id === undefined) {
      return undefined;
    }
    for (const wait of this.generationWaitsMs) {
      await Bun.sleep(wait);
      const response = await this.sendOnce(
        `/generation?id=${encodeURIComponent(id)}`,
      );
      if (!response.ok) {
        await response.body?.cancel();
        continue;
      }
      const body: unknown = await response.json();
      const data = isObject(body) ? body["data"] : undefined;
      if (!isObject(data)) {
        return undefined;
      }
      const count = (key: string) => {
        const value = data[key];
        return typeof value === "number" && Number.isFinite(value) && value > 0
          ? value
          : 0;
      };
      const prompt = count("native_tokens_prompt");
      return {
        tokens: prompt + count("native_tokens_completion"),
        cost: count("total_cost"),
        promptTokens: prompt,
        cachedTokens: count("native_tokens_cached"),
        cacheWriteTokens: 0,
      };
    }
    console.error(
      `agent: OpenRouter has no statistics of the generation ${id}: its cost is not counted`,
    );
    return undefined;
  }

  /** Asks `model` to complete `messages`, with `tools`, streamed:
   * `onText` is called with the text so far as it grows, and
   * `options.onStreamed` with how many characters have streamed so far,
   * of text, reasoning, and tool calls' arguments. */
  async complete(
    model: string,
    messages: readonly ChatMessage[],
    tools: readonly FunctionTool[],
    onText: (text: string) => void = () => {},
    options: CompleteOptions = {},
  ): Promise<Completion> {
    const response = await this.send("/chat/completions", {
      model,
      messages: withBreakpoints(model, messages),
      ...(tools.length === 0 ? {} : { tools }),
      ...(options.maxTokens === undefined
        ? {}
        : { max_tokens: options.maxTokens }),
      ...(options.reasoning === undefined
        ? {}
        : { reasoning: options.reasoning }),
      stream: true,
      usage: { include: true },
    });
    if (!response.body) {
      throw new OpenRouterError("OpenRouter answered with nothing");
    }
    let said = "";
    const calls: { id: string; name: string; arguments: string }[] = [];
    let usage: Usage = NO_USAGE;
    const reasoning = new ReasoningPieces();
    let streamed = 0;
    let finishReason: string | undefined;
    let nativeFinishReason: string | undefined;
    let provider: string | undefined;
    let generation: string | undefined;
    let early = false;
    try {
      for await (const event of events(response.body)) {
        if (!isObject(event)) {
          continue;
        }
        provider = text(event["provider"], 64) ?? provider;
        generation = text(event["id"], 128) ?? generation;
        if (isObject(event["error"])) {
          // An error after the request was taken, such as credits running
          // out mid-answer, which comes with a code as a refusal does.
          const code = event["error"]["code"];
          const why = text(event["error"]["message"]);
          throw new OpenRouterError(
            `the model failed: ${explained(typeof code === "number" ? code : undefined, why)}`,
          );
        }
        const reported = event["usage"];
        if (isObject(reported)) {
          usage = usageOf(reported);
        }
        const choices = event["choices"];
        const choice =
          Array.isArray(choices) && isObject(choices[0]) ? choices[0] : {};
        finishReason = text(choice["finish_reason"], 64) ?? finishReason;
        nativeFinishReason =
          text(choice["native_finish_reason"], 64) ?? nativeFinishReason;
        const delta = choice["delta"];
        if (!isObject(delta)) {
          continue;
        }
        reasoning.add(delta);
        const more = streamedChars(delta);
        if (more > 0) {
          streamed += more;
          options.onStreamed?.(streamed);
        }
        const content = delta["content"];
        if (typeof content === "string" && content !== "") {
          said = (said + content).slice(0, MAX_TEXT);
          onText(said);
        }
        const deltas = delta["tool_calls"];
        if (Array.isArray(deltas)) {
          for (const part of deltas) {
            addCall(calls, part);
          }
        }
        if (
          calls.length === 0 &&
          said === "" &&
          options.stopEarly?.(streamed) === true
        ) {
          // Leaving the loop cancels the stream, and the provider stops.
          early = true;
          break;
        }
      }
    } catch (error) {
      if (error instanceof OpenRouterError) {
        throw error;
      }
      const why = error instanceof Error ? error.message : String(error);
      throw new OpenRouterError(
        `the model's answer broke off, or fell silent for ${Math.round(this.timeoutMs / 1000)} seconds: ${why}`,
      );
    }
    if (early) {
      finishReason = EARLY;
      usage = (await this.generationUsage(generation)) ?? {
        ...NO_USAGE,
        tokens: Math.round(streamed / CHARS_PER_TOKEN_ESTIMATE),
      };
    }
    const thought = reasoning.done();
    return {
      text: said,
      toolCalls: calls.filter((call) => call.name !== ""),
      usage,
      ...(finishReason === undefined ? {} : { finishReason }),
      ...(nativeFinishReason === undefined ? {} : { nativeFinishReason }),
      ...(provider === undefined ? {} : { provider }),
      ...(thought.details === undefined
        ? {}
        : { reasoningDetails: thought.details }),
      ...(thought.text === undefined ? {} : { reasoning: thought.text }),
    };
  }
}

export interface CompleteOptions {
  /** The most tokens the completion may have. */
  readonly maxTokens?: number;
  /** The request's `reasoning`, for a model that reasons
   * (reasoning.ts). */
  readonly reasoning?: object;
  /** Called as the completion streams, with how many characters have
   * come so far: OpenRouter reports the tokens only at the end, and
   * these say that the model is at work before then. */
  readonly onStreamed?: (chars: number) => void;
  /** Asked with the characters streamed so far while the completion
   * has neither text nor a tool call, only reasoning: true ends it
   * there, with the finish reason {@link EARLY}. */
  readonly stopEarly?: (chars: number) => boolean;
}

/** The characters of a streamed delta that the model wrote: its text,
 * its reasoning, as text or as the readable pieces of its details (an
 * encrypted piece is not counted: its length says little of its
 * tokens), and its tool calls' names and arguments. */
export function streamedChars(delta: Record<string, unknown>): number {
  const length = (value: unknown) =>
    typeof value === "string" ? value.length : 0;
  let chars = length(delta["content"]);
  const details = delta["reasoning_details"];
  if (Array.isArray(details) && details.length > 0) {
    for (const piece of details) {
      if (isObject(piece)) {
        chars += length(piece["text"]) + length(piece["summary"]);
      }
    }
  } else {
    chars += length(delta["reasoning"]);
  }
  const calls = delta["tool_calls"];
  if (Array.isArray(calls)) {
    for (const call of calls) {
      const fn = isObject(call) ? call["function"] : undefined;
      if (isObject(fn)) {
        chars += length(fn["name"]) + length(fn["arguments"]);
      }
    }
  }
  return chars;
}

/** How many messages of the end of a conversation are marked, at most:
 * with the system's prompt, three of Anthropic's four breakpoints. */
const MARKED_ENDS = 2;

/** `messages` with breakpoints of the cache marked, for a model of
 * Anthropic's, which caches only up to what is marked; others cache by
 * themselves, or not at all, and are sent the messages as they are.
 *
 * The system's prompt is marked, which caches the tools too, since
 * they come before it. So is the end of the conversation, its last
 * message, a user's or a tool's result, for the next request to read,
 * since it sends the same messages and more; and the end of the request
 * before, the last such message before the model's latest answer,
 * which that request wrote to the cache and this one reads. */
export function withBreakpoints(
  model: string,
  messages: readonly ChatMessage[],
): readonly unknown[] {
  if (!model.startsWith("anthropic/")) {
    return messages;
  }
  const marked = new Set<number>();
  let answered = false;
  for (let at = messages.length - 1; at >= 0; at--) {
    const message = messages[at];
    if (marked.size === MARKED_ENDS || message === undefined) {
      break;
    }
    if (message.role === "assistant") {
      answered = true;
      continue;
    }
    if (message.role !== "system" && message.content !== "") {
      if (marked.size === 0 || answered) {
        marked.add(at);
        answered = false;
      }
    }
  }
  return messages.map((message, at) =>
    (message.role === "system" || marked.has(at)) &&
    typeof message.content === "string" &&
    message.content !== ""
      ? {
          ...message,
          content: [
            {
              type: "text",
              text: message.content,
              cache_control: { type: "ephemeral" },
            },
          ],
        }
      : message,
  );
}

/** The most tool calls of one completion that are taken. */
const MAX_CALLS = 16;

/** Adds a streamed piece of a tool call to `calls`: the first piece of
 * each has its `id` and name, and every piece some of its arguments. */
function addCall(
  calls: { id: string; name: string; arguments: string }[],
  part: unknown,
): void {
  if (!isObject(part)) {
    return;
  }
  const index = typeof part["index"] === "number" ? part["index"] : 0;
  if (!Number.isInteger(index) || index < 0 || index >= MAX_CALLS) {
    return;
  }
  const call = (calls[index] ??= { id: "", name: "", arguments: "" });
  const id = text(part["id"]);
  if (id) {
    call.id = id;
  }
  const fn = part["function"];
  if (isObject(fn)) {
    call.name += text(fn["name"], 128) ?? "";
    call.arguments = (
      call.arguments + (text(fn["arguments"], MAX_TEXT) ?? "")
    ).slice(0, MAX_TEXT);
  }
  if (call.id === "") {
    call.id = `call_${index}`;
  }
}
