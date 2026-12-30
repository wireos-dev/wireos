// The model's reasoning, as OpenRouter carries it
// (https://openrouter.ai/docs/use-cases/reasoning-tokens): asked for
// with the request's `reasoning`, streamed as pieces of
// `reasoning_details`, and given back to the model, unchanged, with the
// answer it came with in every request after, so that the model goes on
// from what it thought and does not think it all again.
//
// Each provider has its own form, and the agent keeps every one as it
// came: OpenAI's models give a summary and the reasoning itself
// encrypted (`reasoning.summary`, `reasoning.encrypted`), Anthropic's
// give the text of the thinking with a signature that must come back
// with it (`reasoning.text`), others the text alone. A model whose
// reasoning has no details gives it as `reasoning`, text, which goes
// back the same way: a model that sees none of its earlier reasoning in
// the conversation tends to stop reasoning after the first round.
//
// The reasoning is the model's own, and may hold the user's data: it is
// never shown, not to the user and not to an app, and is in the trace
// only when tracing is on.

import type { ChatMessage } from "./openrouter.ts";

/** One detail of the reasoning, as OpenRouter gives it; kept whole,
 * since a provider refuses one that was changed. */
export type ReasoningDetail = Readonly<Record<string, unknown>>;

/** What a model says of its reasoning in OpenRouter's list of models. */
export interface ReasoningInfo {
  /** The efforts it takes, such as "low" and "high". */
  readonly efforts: readonly string[];
  /** The effort it reasons with when none is asked for. */
  readonly defaultEffort?: string;
}

/** The most of a completion's reasoning that is kept, in characters of
 * its JSON: past it, none is kept, since a part would be refused. */
export const MAX_REASONING = 256 * 1024;

/** The fields of a detail that come in pieces, each to add to the last. */
const PIECES = ["text", "summary", "data"] as const;

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** What a model's entry in OpenRouter's list says of its reasoning, or
 * undefined for a model that does not reason. */
export function reasoningInfo(
  model: Record<string, unknown>,
): ReasoningInfo | undefined {
  const parameters = model["supported_parameters"];
  if (!Array.isArray(parameters) || !parameters.includes("reasoning")) {
    return undefined;
  }
  const said = isObject(model["reasoning"]) ? model["reasoning"] : {};
  const efforts = Array.isArray(said["supported_efforts"])
    ? said["supported_efforts"].filter(
        (effort): effort is string => typeof effort === "string",
      )
    : [];
  const defaultEffort = said["default_effort"];
  return {
    efforts,
    ...(typeof defaultEffort === "string" ? { defaultEffort } : {}),
  };
}

/** The request's `reasoning` for a model that reasons: with the effort
 * the model reasons with by default, so that asking for its reasoning
 * back changes nothing of how much it reasons, and turns it on for a
 * model whose reasoning is off by default, as Anthropic's are. */
export function reasoningRequest(info: ReasoningInfo): object {
  const effort = info.defaultEffort;
  return effort !== undefined && info.efforts.includes(effort)
    ? { effort }
    : { enabled: true };
}

/** The details of a completion's reasoning, put together from the
 * pieces that stream: a piece with the `index` of an earlier one goes
 * on with it, its text added to that one's and its other fields, such
 * as a signature that comes last, set; a piece without an `index` is a
 * detail of its own. */
export class ReasoningPieces {
  private readonly details: Record<string, unknown>[] = [];
  private readonly byIndex = new Map<number, Record<string, unknown>>();
  private text = "";
  private size = 0;

  /** Adds the pieces of a streamed `delta`. */
  add(delta: Record<string, unknown>): void {
    const pieces = delta["reasoning_details"];
    if (Array.isArray(pieces)) {
      for (const piece of pieces) {
        this.addPiece(piece);
      }
    } else if (typeof delta["reasoning"] === "string") {
      this.text += delta["reasoning"];
      this.size += delta["reasoning"].length;
    }
  }

  private addPiece(piece: unknown): void {
    if (!isObject(piece) || typeof piece["type"] !== "string") {
      return;
    }
    this.size += JSON.stringify(piece).length;
    if (this.size > MAX_REASONING) {
      return;
    }
    const index = piece["index"];
    const earlier =
      typeof index === "number" ? this.byIndex.get(index) : undefined;
    if (earlier === undefined) {
      const detail = { ...piece };
      this.details.push(detail);
      if (typeof index === "number") {
        this.byIndex.set(index, detail);
      }
      return;
    }
    for (const [key, value] of Object.entries(piece)) {
      const before = earlier[key];
      if (
        (PIECES as readonly string[]).includes(key) &&
        typeof value === "string" &&
        typeof before === "string"
      ) {
        earlier[key] = before + value;
      } else if (value !== null && value !== undefined) {
        earlier[key] = value;
      }
    }
  }

  /** The details, or the text of a reasoning that had none, to give
   * back; nothing if there was none, or too much. */
  done(): { details?: ReasoningDetail[]; text?: string } {
    if (this.size > MAX_REASONING) {
      return {};
    }
    if (this.details.length > 0) {
      return { details: this.details };
    }
    return this.text === "" ? {} : { text: this.text };
  }
}

/** The readable text of `details`, for the trace: the summaries and
 * the text, never what is encrypted. */
export function readable(details: readonly ReasoningDetail[]): string {
  return details
    .map((detail) =>
      typeof detail["text"] === "string"
        ? detail["text"]
        : typeof detail["summary"] === "string"
          ? detail["summary"]
          : "",
    )
    .filter((text) => text !== "")
    .join("\n\n");
}

/** `message` without its reasoning. */
export function withoutReasoning(message: ChatMessage): ChatMessage {
  if (
    message.role !== "assistant" ||
    (message.reasoning_details === undefined && message.reasoning === undefined)
  ) {
    return message;
  }
  const { reasoning_details: _details, reasoning: _text, ...rest } = message;
  return rest;
}

/** How much reasoning `message` carries, in characters of its JSON. */
function reasoningSize(message: ChatMessage): number {
  if (message.role !== "assistant") {
    return 0;
  }
  return (
    JSON.stringify(message.reasoning_details ?? []).length +
    (message.reasoning?.length ?? 0)
  );
}

/** The most reasoning a conversation keeps, in characters of its JSON:
 * about 50,000 tokens. Past it, the reasoning of the oldest answers is
 * dropped until half of it is left: in one step, as the conversation is
 * trimmed, so that what is sent stays the same in the prompts between
 * and is read from the provider's cache. */
export const MAX_KEPT_REASONING = 200_000;

/** `messages`, with the reasoning of the oldest answers dropped if they
 * carry more than `MAX_KEPT_REASONING` in all. */
export function boundedReasoning(
  messages: readonly ChatMessage[],
  most = MAX_KEPT_REASONING,
): ChatMessage[] {
  let size = messages.reduce((sum, message) => sum + reasoningSize(message), 0);
  if (size <= most) {
    return [...messages];
  }
  return messages.map((message) => {
    if (size <= most / 2) {
      return message;
    }
    size -= reasoningSize(message);
    return withoutReasoning(message);
  });
}
