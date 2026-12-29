// The service's messages to the agent, checked as they come: the agent
// trusts the service, but a message that is not as it sends them is a
// mistake that is better found here.

import type { Prompt } from "./agent.ts";

export interface Start {
  readonly apiKey: string;
  readonly model: string;
  readonly baseUrl?: string;
  /** Whether the agent writes its trace to standard error. */
  readonly trace: boolean;
  /** The model that generates apps, if not `model`. */
  readonly generatorModel?: string;
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isText(value: unknown, longest: number): value is string {
  return typeof value === "string" && value !== "" && value.length <= longest;
}

/** The parameters of `agent.start`, or undefined. */
export function parseStart(params: unknown): Start | undefined {
  if (!isObject(params)) {
    return undefined;
  }
  const { apiKey, model, baseUrl, trace, generatorModel } = params;
  if (!isText(apiKey, 512) || !isText(model, 128)) {
    return undefined;
  }
  if (generatorModel !== undefined && !isText(generatorModel, 128)) {
    return undefined;
  }
  if (baseUrl !== undefined && !isText(baseUrl, 256)) {
    return undefined;
  }
  if (trace !== undefined && typeof trace !== "boolean") {
    return undefined;
  }
  return {
    apiKey,
    model,
    ...(baseUrl === undefined ? {} : { baseUrl }),
    trace: trace === true,
    ...(generatorModel === undefined ? {} : { generatorModel }),
  };
}

/** The parameters of `agent.prompt`, or undefined. */
export function parsePrompt(params: unknown): Prompt | undefined {
  if (!isObject(params) || !isObject(params["app"])) {
    return undefined;
  }
  const { prompt, text, timeZone, kind } = params;
  const { id, name } = params["app"];
  if (
    !Number.isSafeInteger(prompt) ||
    !isText(id, 64) ||
    !isText(name, 200) ||
    !isText(text, 4096) ||
    (timeZone !== undefined && !isText(timeZone, 64)) ||
    (kind !== undefined && kind !== "generate")
  ) {
    return undefined;
  }
  return {
    prompt: prompt as number,
    app: { id, name },
    text,
    ...(timeZone === undefined ? {} : { timeZone }),
    ...(kind === undefined ? {} : { kind }),
  };
}
