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

/** The efforts OpenRouter names, from the least reasoning to the most.
 * Each model takes some of them and calls one its default; where that
 * default sits differs from one model to the next, GPT-6 Luna's and
 * Claude's at `medium`, Claude Fable's and DeepSeek's at `high`, so an
 * effort is chosen by steps from the model's own default, along the
 * efforts it takes, and never by name.
 *
 * The idea of one ladder that every model's own names are placed on
 * comes from arc-agi-kaggle (`arc_kaggle/llm/apis.py` and its README's
 * table of `--effort`), where the same three levels are sent to every
 * API as that API names them: `high` is Claude's `high` but the open
 * models' `xhigh`. Here the models' own lists from OpenRouter's
 * `/models` say what each takes. */
export const EFFORTS = [
  "none",
  "minimal",
  "low",
  "medium",
  "high",
  "xhigh",
  "max",
] as const;

/** What the model is asked for: `prompt`, a prompt under an app, which
 * should answer soon; `generate`, an app to write, where more thought
 * gives fewer broken apps. */
export type ReasoningKind = "prompt" | "generate";

/** How many steps from the model's default effort each kind asks for. */
export const EFFORT_STEPS: Readonly<Record<ReasoningKind, number>> = {
  prompt: -1,
  generate: 1,
};

/** The level each kind asks for of a model that takes efforts and names
 * no default, on arc-agi-kaggle's three levels. */
const WITHOUT_DEFAULT: Readonly<Record<ReasoningKind, string>> = {
  prompt: "low",
  generate: "high",
};

/** The effort to ask `info`'s model for, for `kind`: one step above or
 * below its default among the efforts it takes, in the order of
 * `EFFORTS`, and no further than its least or its most. Never `none`,
 * which turns reasoning off, and a model that must reason refuses.
 * Undefined if the model names no effort it takes as its default, or
 * no default and not the level of `WITHOUT_DEFAULT`. */
export function effortFor(
  info: ReasoningInfo,
  kind: ReasoningKind,
): string | undefined {
  const taken = EFFORTS.filter(
    (effort) => effort !== "none" && info.efforts.includes(effort),
  ) as string[];
  const fallback = WITHOUT_DEFAULT[kind];
  if (info.defaultEffort === undefined) {
    return taken.includes(fallback) ? fallback : undefined;
  }
  const at = taken.indexOf(info.defaultEffort);
  if (at < 0) {
    return undefined;
  }
  const to = Math.min(Math.max(at + EFFORT_STEPS[kind], 0), taken.length - 1);
  return taken[to];
}

/** The request's `reasoning` for a model that reasons, with the effort
 * of `effortFor`; for a model whose efforts are not known, reasoning
 * turned on, as Anthropic's are not by default, at the model's own
 * effort. */
export function reasoningRequest(
  info: ReasoningInfo,
  kind: ReasoningKind,
): object {
  const effort = effortFor(info, kind);
  return effort !== undefined ? { effort } : { enabled: true };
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
    const index = piece["index"];
    const earlier =
      typeof index === "number" ? this.byIndex.get(index) : undefined;
    // The size of the details as they are put together, not of the
    // pieces as they stream: a provider may stream a detail a word at a
    // time, each piece with its type, format, and index again, which
    // counted whole came to seven times the reasoning itself, and threw
    // away the reasoning of every long completion
    // (docs/experiments/agent-models-and-cache.md, "Cut off rounds").
    this.size +=
      earlier === undefined
        ? JSON.stringify(piece).length
        : PIECES.reduce((sum, key) => {
            const value = piece[key];
            return sum + (typeof value === "string" ? value.length : 0);
          }, 0);
    if (this.size > MAX_REASONING) {
      return;
    }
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
