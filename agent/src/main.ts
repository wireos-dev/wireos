// Runs the agent for the launcher service, which is at the other end of
// standard input: a socket that carries JSON-RPC, framed as the system
// channel is (docs/llm-integration.md, "The agent's channel").
//
// The service's first message, `agent.start`, carries the key, which is
// never in the environment, the arguments, or a file. Then the service
// sends `agent.prompt` requests, each with the model to ask, answered
// when the model is done, with `agent.progress` notifications on the
// way; and the agent sends the service MCP requests for the app of each
// prompt.

import { connectDescriptor } from "viewwire";
import { RequestError, SystemChannel } from "wireos";
import { Agent, type Prompt, type Progress, type TraceEntry } from "./agent.ts";
import { OpenRouter } from "./openrouter.ts";
import { parsePrompt, parseStart } from "./messages.ts";

/** Writes a line of the trace to standard error, which the service
 * passes to its log, after a prefix that tells it from the rest. */
function trace(entry: TraceEntry): void {
  console.error(`agent trace: ${JSON.stringify(entry)}`);
}

/** How often the answer so far is sent, at most. */
const PROGRESS_MS = 100;

const channel = new SystemChannel(await connectDescriptor(0));
let agent: Agent | undefined;
let resolveStarted: (agent: Agent) => void = () => {};
const started = new Promise<Agent>((resolve) => {
  resolveStarted = resolve;
});

channel.onEvent((method, params) => {
  if (method !== "agent.start" || agent !== undefined) {
    return;
  }
  const start = parseStart(params);
  if (start === undefined) {
    console.error("agent: agent.start is not as the service sends it");
    process.exit(1);
  }
  const openrouter = new OpenRouter({
    apiKey: start.apiKey,
    ...(start.baseUrl === undefined ? {} : { baseUrl: start.baseUrl }),
  });
  agent = new Agent(openrouter, channel, {
    ...(start.trace ? { trace } : {}),
    writeNudge: start.writeNudge,
  });
  if (start.trace) {
    console.error(
      "agent: tracing is on: the log gets the user's prompts and the apps' data",
    );
  }
  resolveStarted(agent);
});

/** Sends what the agent has done so far for `prompt`, no more often than
 * every `PROGRESS_MS`, but for a new step, and for the agent's tick of
 * the tokens and time, once a second (agent.ts). */
function progressOf(prompt: Prompt): (progress: Progress) => void {
  let last = 0;
  return (progress) => {
    const now = Date.now();
    if (progress.doing === undefined && now - last < PROGRESS_MS) {
      return;
    }
    last = now;
    channel.notify("agent.progress", {
      prompt: prompt.prompt,
      text: progress.text.slice(-4096),
      tokens: progress.tokens,
      approximate: progress.approximate,
      seconds: progress.seconds,
      ...(progress.doing === undefined ? {} : { doing: progress.doing }),
    });
  };
}

channel.serve(async (request) => {
  const id = request["id"];
  const failed = (code: number, message: string) => ({
    jsonrpc: "2.0",
    id,
    error: { code, message: message.slice(0, 1024) },
  });
  if (request["method"] !== "agent.prompt") {
    return failed(-32601, "no such method");
  }
  const prompt = parsePrompt(request["params"]);
  if (prompt === undefined) {
    return failed(-32602, "agent.prompt is not as the service sends it");
  }
  const running = await started;
  try {
    const answer = await running.prompt(prompt, progressOf(prompt));
    return { jsonrpc: "2.0", id, result: answer };
  } catch (error) {
    const why =
      error instanceof RequestError || error instanceof Error
        ? error.message
        : String(error);
    console.error(`agent: a prompt in ${prompt.app.id} failed: ${why}`);
    return failed(-32000, why);
  }
});

// The service is gone: so is the agent.
setInterval(() => {
  if (channel.closed) {
    process.exit(0);
  }
}, 500);
