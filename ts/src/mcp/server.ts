// An MCP server: what makes an app's operations tools that an AI agent
// can call, through the system service that stands between agents and
// apps. It speaks the Model Context Protocol of revision 2026-07-28,
// tools only, and knows nothing of how messages travel: `handle` takes
// one parsed message and returns the response, so a transport, or a
// test, frames them.
//
// What a client sends is untrusted: every message is checked, and a
// tool's arguments against its input schema, before the tool runs.

import { type ObjectSchema, invalid, published } from "./schema.ts";

/** The revision of MCP this server speaks. */
export const PROTOCOL_VERSION = "2026-07-28";

/** JSON-RPC's and MCP's error codes. */
export const ErrorCode = {
  INVALID_REQUEST: -32600,
  METHOD_NOT_FOUND: -32601,
  INVALID_PARAMS: -32602,
  INTERNAL_ERROR: -32603,
  UNSUPPORTED_PROTOCOL_VERSION: -32022,
} as const;

/** How long a client may keep the list of tools, in milliseconds: the
 * tools of an app do not change while it runs. */
export const TOOLS_TTL_MS = 60 * 60 * 1000;

const VERSION_KEY = "io.modelcontextprotocol/protocolVersion";
const CAPABILITIES_KEY = "io.modelcontextprotocol/clientCapabilities";
const SERVER_INFO_KEY = "io.modelcontextprotocol/serverInfo";

const TOOL_NAME = /^[A-Za-z0-9_.-]{1,128}$/;

/** The key of a tool's `_meta` that says it asks the user before it
 * changes anything, so that a call may wait for the user: the launcher
 * service then waits 5 minutes for the answer, not 30 seconds. */
export const ASKS_USER_KEY = "dev.wireos/asksUser";

/** The most characters of a server's instructions: what WireOS's agent
 * gives the model of them, `MAX_APP_INSTRUCTIONS` in its
 * `agent/src/agent.ts`, so that an app finds out when it is built that
 * its text is too long, and not from a model that never saw its end
 * (design decision 41). */
export const MAX_INSTRUCTIONS = 2048;

/** What the server says it is. */
export interface ServerInfo {
  readonly name: string;
  readonly version: string;
  /** How to use the tools, for the agent: what a user of the app's
   * tools needs to know beyond each tool's description, such as which
   * to call before another. MCP's `instructions`, which `server/discover`
   * returns, and which WireOS's agent puts in the model's system prompt
   * as the app's, under the system's rules. At most
   * `MAX_INSTRUCTIONS` characters. */
  readonly instructions?: string;
}

/** Hints about what a tool does. A client trusts them only as far as
 * it trusts the server. */
export interface ToolAnnotations {
  readonly readOnlyHint?: boolean;
  readonly destructiveHint?: boolean;
  readonly idempotentHint?: boolean;
  readonly openWorldHint?: boolean;
}

/** A tool, as `tools/list` shows it. */
export interface Tool {
  readonly name: string;
  readonly title?: string;
  readonly description: string;
  readonly inputSchema: ObjectSchema;
  readonly outputSchema?: ObjectSchema;
  readonly annotations?: ToolAnnotations;
  /** Whether the tool asks the user before it changes anything, in the
   * app's own UI, and answers once the user has chosen. Published as
   * `_meta[ASKS_USER_KEY]`. */
  readonly asksUser?: boolean;
}

/** What a tool does with its arguments, which are checked against its
 * input schema first: a JSON value, which is the result's structured
 * content. A `ToolError` it throws is reported to the agent; anything
 * else it throws is reported as an internal error, without its
 * message, which may hold what the agent must not see. */
export type ToolHandler = (
  args: Readonly<Record<string, unknown>>,
) => unknown | Promise<unknown>;

/** An error a tool reports to the agent, such as an event that does
 * not exist: the message is shown to the model. */
export class ToolError extends Error {
  override name = "ToolError";
}

/** A JSON-RPC response. */
export type Response =
  | { readonly jsonrpc: "2.0"; readonly id: Id; readonly result: unknown }
  | {
      readonly jsonrpc: "2.0";
      readonly id: Id | null;
      readonly error: {
        readonly code: number;
        readonly message: string;
        readonly data?: unknown;
      };
    };

type Id = string | number;

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isId(value: unknown): value is Id {
  return (
    (typeof value === "string" && value.length <= 256) ||
    Number.isSafeInteger(value)
  );
}

class Failure extends Error {
  constructor(
    readonly code: number,
    message: string,
    readonly data?: unknown,
  ) {
    super(message);
  }
}

export class McpServer {
  private readonly tools = new Map<string, [Tool, ToolHandler]>();

  constructor(readonly info: ServerInfo) {
    if ((info.instructions?.length ?? 0) > MAX_INSTRUCTIONS) {
      throw new Error(
        `a server's instructions must be at most ${MAX_INSTRUCTIONS} characters`,
      );
    }
  }

  /** Adds a tool. Its name must be unique, of 1 to 128 ASCII letters,
   * digits, `_`, `-`, and `.`. */
  tool(tool: Tool, handler: ToolHandler): this {
    if (!TOOL_NAME.test(tool.name)) {
      throw new Error(`a tool's name must match ${TOOL_NAME}`);
    }
    if (this.tools.has(tool.name)) {
      throw new Error(`there is a tool ${tool.name} already`);
    }
    this.tools.set(tool.name, [tool, handler]);
    return this;
  }

  /**
   * The response to `message`, a parsed JSON value, or `undefined` for
   * a notification, which is answered with nothing.
   */
  async handle(message: unknown): Promise<Response | undefined> {
    if (!isObject(message) || message.jsonrpc !== "2.0") {
      return this.error(null, ErrorCode.INVALID_REQUEST, "not JSON-RPC 2.0");
    }
    const { id, method, params } = message;
    if (id === undefined) {
      // A notification, such as notifications/cancelled: every tool
      // here answers at once, so there is nothing to cancel.
      return undefined;
    }
    if (!isId(id)) {
      return this.error(null, ErrorCode.INVALID_REQUEST, "invalid id");
    }
    if (typeof method !== "string") {
      return this.error(id, ErrorCode.INVALID_REQUEST, "no method");
    }
    if (params !== undefined && !isObject(params)) {
      return this.error(
        id,
        ErrorCode.INVALID_PARAMS,
        "params must be an object",
      );
    }
    try {
      const result = await this.answer(method, params ?? {});
      return { jsonrpc: "2.0", id, result };
    } catch (error) {
      if (error instanceof Failure) {
        return this.error(id, error.code, error.message, error.data);
      }
      return this.error(id, ErrorCode.INTERNAL_ERROR, "internal error");
    }
  }

  private async answer(
    method: string,
    params: Record<string, unknown>,
  ): Promise<unknown> {
    this.checkMeta(params._meta);
    switch (method) {
      case "server/discover":
        return this.complete({
          supportedVersions: [PROTOCOL_VERSION],
          capabilities: { tools: {} },
          ...(this.info.instructions === undefined
            ? {}
            : { instructions: this.info.instructions }),
          ttlMs: TOOLS_TTL_MS,
          cacheScope: "public",
        });
      case "tools/list":
        if (params.cursor !== undefined) {
          // Every tool is on the one page, so no cursor was given out.
          throw new Failure(ErrorCode.INVALID_PARAMS, "unknown cursor");
        }
        return this.complete({
          tools: [...this.tools.values()].map(([tool]) => listed(tool)),
          ttlMs: TOOLS_TTL_MS,
          cacheScope: "public",
        });
      case "tools/call":
        return this.complete(await this.call(params));
      default:
        throw new Failure(ErrorCode.METHOD_NOT_FOUND, "unknown method");
    }
  }

  /** Checks the version and the capabilities every request carries. */
  private checkMeta(meta: unknown): void {
    if (!isObject(meta) || !isObject(meta[CAPABILITIES_KEY])) {
      throw new Failure(
        ErrorCode.INVALID_PARAMS,
        "_meta must have the protocol version and the client capabilities",
      );
    }
    const requested = meta[VERSION_KEY];
    if (typeof requested !== "string") {
      throw new Failure(ErrorCode.INVALID_PARAMS, "no protocol version");
    }
    if (requested !== PROTOCOL_VERSION) {
      throw new Failure(
        ErrorCode.UNSUPPORTED_PROTOCOL_VERSION,
        "Unsupported protocol version",
        { supported: [PROTOCOL_VERSION], requested: requested.slice(0, 64) },
      );
    }
  }

  private async call(params: Record<string, unknown>): Promise<object> {
    const { name } = params;
    const args = params.arguments ?? {};
    const entry = typeof name === "string" ? this.tools.get(name) : undefined;
    if (entry === undefined) {
      throw new Failure(ErrorCode.INVALID_PARAMS, "unknown tool");
    }
    const [tool, handler] = entry;
    const wrong = invalid(tool.inputSchema, args);
    if (wrong !== undefined) {
      // Arguments a model chose are its to correct: a tool error.
      return failed(`invalid arguments: ${wrong}`);
    }
    let value: unknown;
    try {
      value = await handler(args as Record<string, unknown>);
    } catch (error) {
      return failed(
        error instanceof ToolError ? error.message : "internal error",
      );
    }
    const text = JSON.stringify(value ?? null);
    return {
      content: [{ type: "text", text }],
      ...(value === undefined ? {} : { structuredContent: value }),
      isError: false,
    };
  }

  /** `result` as a complete result, with what the server is. */
  private complete(result: object): object {
    const { name, version } = this.info;
    return {
      resultType: "complete",
      ...result,
      _meta: { [SERVER_INFO_KEY]: { name, version } },
    };
  }

  private error(
    id: Id | null,
    code: number,
    message: string,
    data?: unknown,
  ): Response {
    return {
      jsonrpc: "2.0",
      id,
      error: { code, message, ...(data === undefined ? {} : { data }) },
    };
  }
}

/** `tool` as `tools/list` shows it. */
function listed(tool: Tool): object {
  const { asksUser, ...declared } = tool;
  return {
    ...declared,
    inputSchema: published(tool.inputSchema),
    ...(tool.outputSchema === undefined
      ? {}
      : { outputSchema: published(tool.outputSchema) }),
    ...(asksUser === true ? { _meta: { [ASKS_USER_KEY]: true } } : {}),
  };
}

/** The result of a tool that failed, with what the model is told. */
function failed(text: string): object {
  return { content: [{ type: "text", text }], isError: true };
}
