// The service's messages to the agent, checked as they come: the agent
// trusts the service, but a message that is not as it sends them is a
// mistake that is better found here.

import type { AppToChange, Prompt } from "./agent.ts";

export interface Start {
  readonly apiKey: string;
  readonly baseUrl?: string;
  /** Whether the agent writes its trace to standard error. */
  readonly trace: boolean;
  /** Whether a long round of writing an app is ended and the model told
   * to write (an experiment: `Agent`'s `writeNudge`). */
  readonly writeNudge: boolean;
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
  const { apiKey, baseUrl, trace, writeNudge } = params;
  if (!isText(apiKey, 512)) {
    return undefined;
  }
  if (baseUrl !== undefined && !isText(baseUrl, 256)) {
    return undefined;
  }
  if (trace !== undefined && typeof trace !== "boolean") {
    return undefined;
  }
  if (writeNudge !== undefined && typeof writeNudge !== "boolean") {
    return undefined;
  }
  return {
    apiKey,
    ...(baseUrl === undefined ? {} : { baseUrl }),
    trace: trace === true,
    writeNudge: writeNudge === true,
  };
}

/** The parameters of `agent.prompt`, or undefined. */
export function parsePrompt(params: unknown): Prompt | undefined {
  if (!isObject(params) || !isObject(params["app"])) {
    return undefined;
  }
  const { prompt, text, timeZone, kind, model } = params;
  const change = changeOf(params["change"]);
  const { id, name } = params["app"];
  if (
    !Number.isSafeInteger(prompt) ||
    !isText(id, 64) ||
    !isText(name, 200) ||
    !isText(text, 4096) ||
    !isText(model, 128) ||
    (timeZone !== undefined && !isText(timeZone, 64)) ||
    (kind !== undefined && kind !== "generate" && kind !== "change") ||
    (kind === "change") !== (change !== undefined)
  ) {
    return undefined;
  }
  return {
    prompt: prompt as number,
    app: { id, name },
    text,
    model,
    ...(timeZone === undefined ? {} : { timeZone }),
    ...(kind === undefined ? {} : { kind }),
    ...(change === undefined ? {} : { change }),
  };
}

/** The app a prompt of the kind `change` changes, or undefined. */
function changeOf(value: unknown): AppToChange | undefined {
  if (!isObject(value)) {
    return undefined;
  }
  const { program, icon, color, hosts } = value;
  if (
    !isText(program, 64) ||
    !isText(icon, 8) ||
    typeof color !== "string" ||
    !/^#[0-9a-f]{6}$/.test(color) ||
    !Array.isArray(hosts) ||
    hosts.length > 8 ||
    !hosts.every((host) => isText(host, 253))
  ) {
    return undefined;
  }
  return { program, icon, color, hosts: hosts as string[] };
}
