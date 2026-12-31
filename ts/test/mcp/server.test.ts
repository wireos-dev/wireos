import { expect, test } from "bun:test";
import {
  ASKS_USER_KEY,
  ErrorCode,
  MAX_INSTRUCTIONS,
  McpServer,
  PROTOCOL_VERSION,
  ToolError,
} from "../../src/mcp/server.ts";

const META = {
  "io.modelcontextprotocol/protocolVersion": PROTOCOL_VERSION,
  "io.modelcontextprotocol/clientCapabilities": {},
  "io.modelcontextprotocol/clientInfo": { name: "test", version: "1" },
};

/** A server with a tool that adds and one that fails. */
function server(): McpServer {
  return new McpServer({
    name: "calc",
    version: "0.7.0",
    instructions: "Adds.",
  })
    .tool(
      {
        name: "add",
        title: "Add",
        description: "Adds two numbers.",
        inputSchema: {
          type: "object",
          properties: { a: { type: "number" }, b: { type: "number" } },
          required: ["a", "b"],
        },
        annotations: { readOnlyHint: true },
      },
      ({ a, b }) => ({ sum: (a as number) + (b as number) }),
    )
    .tool(
      {
        name: "fail",
        description: "Fails.",
        inputSchema: {
          type: "object",
          properties: { why: { type: "string" } },
        },
      },
      ({ why }) => {
        if (why === "told") {
          throw new ToolError("no such event");
        }
        throw new Error("/secret/path is broken");
      },
    );
}

function request(method: string, params: object = {}, id: unknown = 1) {
  return { jsonrpc: "2.0", id, method, params: { _meta: META, ...params } };
}

type Result = Record<string, unknown>;

async function result(method: string, params: object = {}): Promise<Result> {
  const response = await server().handle(request(method, params));
  expect(response && "result" in response).toBe(true);
  return (response && "result" in response ? response.result : {}) as Result;
}

test("discover says the version, the capabilities, and the server", async () => {
  const discovered = await result("server/discover");
  expect(discovered).toMatchObject({
    resultType: "complete",
    supportedVersions: [PROTOCOL_VERSION],
    capabilities: { tools: {} },
    instructions: "Adds.",
    cacheScope: "public",
    _meta: {
      "io.modelcontextprotocol/serverInfo": { name: "calc", version: "0.7.0" },
    },
  });
  expect(discovered.ttlMs).toBeGreaterThan(0);
});

test("instructions longer than an agent reads are refused", () => {
  const info = (length: number) => ({
    name: "calc",
    version: "1",
    instructions: "x".repeat(length),
  });
  expect(() => new McpServer(info(MAX_INSTRUCTIONS))).not.toThrow();
  expect(() => new McpServer(info(MAX_INSTRUCTIONS + 1))).toThrow(
    `at most ${MAX_INSTRUCTIONS} characters`,
  );
});

test("tools are listed in order, with schemas that refuse the unknown", async () => {
  const listed = await result("tools/list");
  const tools = listed.tools as Result[];
  expect(tools.map((tool) => tool.name)).toEqual(["add", "fail"]);
  expect(tools[0]).toMatchObject({
    title: "Add",
    annotations: { readOnlyHint: true },
    inputSchema: { type: "object", additionalProperties: false },
  });
  expect(listed.nextCursor).toBeUndefined();
  const paged = await server().handle(request("tools/list", { cursor: "x" }));
  expect(paged).toMatchObject({ error: { code: ErrorCode.INVALID_PARAMS } });
});

test("a tool that asks the user says so in its _meta, and only one", async () => {
  const asking = new McpServer({ name: "notes", version: "1" })
    .tool(
      {
        name: "delete",
        description: "Deletes, once the user agrees.",
        inputSchema: { type: "object" },
        asksUser: true,
      },
      () => ({}),
    )
    .tool(
      { name: "read", description: "Reads.", inputSchema: { type: "object" } },
      () => ({}),
    );
  const response = await asking.handle(request("tools/list"));
  const listed = (response && "result" in response ? response.result : {}) as {
    tools: Result[];
  };
  expect(listed.tools[0]?._meta).toEqual({ [ASKS_USER_KEY]: true });
  expect(listed.tools[0]?.asksUser).toBeUndefined();
  expect(listed.tools[1]?._meta).toBeUndefined();
});

test("a call returns structured content and its text", async () => {
  const called = await result("tools/call", {
    name: "add",
    arguments: { a: 2, b: 3 },
  });
  expect(called).toMatchObject({
    resultType: "complete",
    structuredContent: { sum: 5 },
    content: [{ type: "text", text: '{"sum":5}' }],
    isError: false,
  });
});

test("wrong arguments and a tool's failures are tool errors", async () => {
  const wrong = await result("tools/call", {
    name: "add",
    arguments: { a: 2 },
  });
  expect(wrong).toMatchObject({
    isError: true,
    content: [{ text: "invalid arguments: /b is required" }],
  });
  const told = await result("tools/call", {
    name: "fail",
    arguments: { why: "told" },
  });
  expect(told).toMatchObject({ content: [{ text: "no such event" }] });
  // What a tool did not mean the agent to see is not shown.
  const broken = await result("tools/call", { name: "fail" });
  expect(broken).toMatchObject({
    isError: true,
    content: [{ text: "internal error" }],
  });
});

test("an unknown tool or method is a protocol error", async () => {
  const unknown = await server().handle(
    request("tools/call", { name: "nope" }),
  );
  expect(unknown).toMatchObject({
    id: 1,
    error: { code: ErrorCode.INVALID_PARAMS },
  });
  const method = await server().handle(request("resources/list", {}, "a"));
  expect(method).toMatchObject({
    id: "a",
    error: { code: ErrorCode.METHOD_NOT_FOUND },
  });
});

test("every request must carry a version this server speaks", async () => {
  const bare = await server().handle({
    jsonrpc: "2.0",
    id: 1,
    method: "tools/list",
  });
  expect(bare).toMatchObject({ error: { code: ErrorCode.INVALID_PARAMS } });
  const old = await server().handle({
    jsonrpc: "2.0",
    id: 2,
    method: "tools/list",
    params: {
      _meta: {
        ...META,
        "io.modelcontextprotocol/protocolVersion": "2025-11-25",
      },
    },
  });
  expect(old).toEqual({
    jsonrpc: "2.0",
    id: 2,
    error: {
      code: ErrorCode.UNSUPPORTED_PROTOCOL_VERSION,
      message: "Unsupported protocol version",
      data: { supported: [PROTOCOL_VERSION], requested: "2025-11-25" },
    },
  });
});

test("what is not a request is refused, and a notification is not answered", async () => {
  for (const message of [
    null,
    [],
    { id: 1, method: "x" },
    { jsonrpc: "2.0", id: 1.5, method: "x" },
  ]) {
    expect(await server().handle(message)).toMatchObject({
      id: null,
      error: { code: ErrorCode.INVALID_REQUEST },
    });
  }
  const cancelled = {
    jsonrpc: "2.0",
    method: "notifications/cancelled",
    params: {},
  };
  expect(await server().handle(cancelled)).toBeUndefined();
});

test("tool names are checked and unique", () => {
  const tool = (name: string) => ({
    name,
    description: "",
    inputSchema: { type: "object" } as const,
  });
  expect(() => server().tool(tool("add"), () => 0)).toThrow("already");
  expect(() => server().tool(tool("has space"), () => 0)).toThrow("must match");
  expect(() => server().tool(tool(""), () => 0)).toThrow("must match");
});
