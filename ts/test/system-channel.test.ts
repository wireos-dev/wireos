import { expect, spyOn, test } from "bun:test";
import { frame } from "viewwire";
import {
  ChannelClosed,
  MAX_MESSAGE_LENGTH,
  RequestError,
  SystemChannel,
} from "../src/index.ts";
import { McpServer, PROTOCOL_VERSION } from "../src/mcp/index.ts";
import { Service } from "./service.ts";

function open(): [Service, SystemChannel] {
  const service = new Service();
  return [service, new SystemChannel(service.connect)];
}

/** What a promise was rejected with. */
async function rejection(promise: Promise<unknown>): Promise<unknown> {
  return promise.then(
    (value) => {
      throw new Error(`fulfilled with ${JSON.stringify(value)}`);
    },
    (error: unknown) => error,
  );
}

test("a request is answered by the response with its id", async () => {
  const [service, channel] = open();
  const first = channel.request("apps.list");
  const icon = { x: 62, y: 62, width: 88, height: 88 };
  const second = channel.request("apps.open", { id: "calculator", icon });
  expect(service.received()).toEqual([
    { jsonrpc: "2.0", id: 1, method: "apps.list", params: {} },
    {
      jsonrpc: "2.0",
      id: 2,
      method: "apps.open",
      params: { id: "calculator", icon },
    },
  ]);
  // Answered out of order.
  service.send({ id: 2, result: {} });
  service.send({ id: 1, result: { apps: [] } });
  expect(await first).toEqual({ apps: [] });
  expect(await second).toEqual({});
  expect(channel.closed).toBe(false);
});

test("an error response rejects its request with the code and the message", async () => {
  const [service, channel] = open();
  const request = channel.request("apps.open", {});
  const error = { code: -32602, message: "id is not a string" };
  service.send({ id: 1, error });
  const thrown = await rejection(request);
  expect(thrown).toBeInstanceOf(RequestError);
  expect(thrown).toMatchObject(error);
  expect(channel.closed).toBe(false);
});

test("events reach every handler, whatever their area", () => {
  const [service, channel] = open();
  const heard: unknown[] = [];
  channel.onEvent((method, params) => heard.push([method, params]));
  channel.onEvent((method) => heard.push(method));
  service.send({ method: "apps.closing", params: { id: "calculator" } });
  service.send({ method: "later.something" });
  expect(heard).toEqual([
    ["apps.closing", { id: "calculator" }],
    "apps.closing",
    ["later.something", {}],
    "later.something",
  ]);
});

test("events that come before the first handler are kept for it", () => {
  const [service, channel] = open();
  // As the service tells the system UI of the home screen's field as
  // soon as it starts, before the app is served and listens.
  service.send({ method: "systemUi.promptChanged", params: { prompt: null } });
  const heard: unknown[] = [];
  channel.onEvent((method) => heard.push(method));
  channel.onEvent((method) => heard.push(`second ${method}`));
  expect(heard).toEqual(["systemUi.promptChanged"]);
  service.send({ method: "apps.closed", params: { id: "x" } });
  expect(heard.slice(1)).toEqual(["apps.closed", "second apps.closed"]);
});

test("a handler that throws is reported, and the channel stays", async () => {
  const [service, channel] = open();
  const reported = spyOn(console, "error").mockImplementation(() => {});
  const heard: string[] = [];
  channel.onEvent((method) => {
    throw new Error(`cannot handle ${method}`);
  });
  channel.onEvent((method) => heard.push(method));
  const request = channel.request("apps.list");
  service.send({ method: "apps.closing", params: { id: "calculator" } });
  service.send({ method: "apps.closed", params: { id: "calculator" } });
  expect(heard).toEqual(["apps.closing", "apps.closed"]);
  expect(reported).toHaveBeenCalledTimes(2);
  expect(String(reported.mock.calls[0])).toContain("apps.closing");
  reported.mockRestore();
  // Requests are answered as before.
  expect(channel.closed).toBe(false);
  service.send({ id: 1, result: 5 });
  expect(await request).toBe(5);
});

test("a response is told by what it has itself, not by what every object has", async () => {
  const [service, channel] = open();
  const request = channel.request("apps.list");
  // JSON's own `__proto__` is an ordinary member, and changes nothing.
  service.sendText(
    '{"jsonrpc": "2.0", "id": 1, "result": {"__proto__": {"apps": 1}}, "__proto__": {"error": {}}}',
  );
  const result = (await request) as Record<string, unknown>;
  expect(Object.keys(result)).toEqual(["__proto__"]);
  expect(result["apps"]).toBeUndefined();
  expect(channel.closed).toBe(false);
});

test("messages arrive in pieces of any size", async () => {
  const [service, channel] = open();
  const request = channel.request("apps.list");
  const heard: string[] = [];
  channel.onEvent((method) => heard.push(method));
  const response = JSON.stringify({ jsonrpc: "2.0", id: 1, result: 5 });
  const event = JSON.stringify({ jsonrpc: "2.0", method: "apps.closed" });
  const encode = (text: string) => frame(new TextEncoder().encode(text));
  const bytes = new Uint8Array([...encode(response), ...encode(event)]);
  for (const byte of bytes) {
    service.sendBytes(Uint8Array.of(byte));
  }
  expect(await request).toBe(5);
  expect(heard).toEqual(["apps.closed"]);
});

test("a malformed message closes the channel and rejects what waits", async () => {
  const malformed: ((service: Service) => void)[] = [
    (service) => service.sendText("not JSON"),
    (service) =>
      service.sendBytes(frame(Uint8Array.of(0x22, 0xc3, 0x28, 0x22))),
    (service) => service.sendText("null"),
    (service) => service.sendText("[]"),
    (service) => service.sendText('"apps.closed"'),
    (service) => service.sendText('{"id": 1, "result": {}}'),
    (service) => service.send({ jsonrpc: "1.0", id: 1, result: {} }),
    // Neither a response nor an event.
    (service) => service.send({}),
    (service) => service.send({ method: 5 }),
    (service) => service.send({ method: "apps.closed", params: [] }),
    (service) => service.send({ method: "apps.closed", params: null }),
    // A response to nothing, or with an id no request has.
    (service) => service.send({ id: 2, result: {} }),
    (service) => service.send({ id: null, error: { code: 1, message: "" } }),
    (service) => service.send({ id: "1", result: {} }),
    (service) => service.send({ id: 1.5, result: {} }),
    // A request whose id is not a whole number, or whose params are
    // not an object.
    (service) => service.send({ id: "a", method: "tools/list" }),
    (service) => service.send({ id: 1.5, method: "tools/list" }),
    (service) => service.send({ id: 1, method: 5 }),
    (service) => service.send({ id: 1, method: "tools/list", params: [] }),
    // A response with both, with neither, or with an error that is none.
    (service) => service.send({ id: 1 }),
    (service) =>
      service.send({ id: 1, result: {}, error: { code: 1, message: "" } }),
    (service) => service.send({ id: 1, error: "refused" }),
    (service) => service.send({ id: 1, error: { code: "1", message: "" } }),
    (service) => service.send({ id: 1, error: { code: 1.5, message: "" } }),
    (service) => service.send({ id: 1, error: { code: 1 } }),
    // A message one byte too long, and the start of a longer one, which
    // is not waited for.
    (service) =>
      service.sendBytes(frame(new Uint8Array(MAX_MESSAGE_LENGTH + 1))),
    (service) =>
      service.sendBytes(
        Uint8Array.of(0, 0, 16, 0, ...new Uint8Array(MAX_MESSAGE_LENGTH + 1)),
      ),
    (service) => service.sendBytes(Uint8Array.of(0xff, 0xff, 0xff, 0xff)),
  ];
  for (const [index, send] of malformed.entries()) {
    const [service, channel] = open();
    const request = channel.request("apps.list");
    send(service);
    expect(channel.closed, `case ${index}`).toBe(true);
    expect(service.closed).toBe(true);
    expect(await rejection(request)).toBeInstanceOf(ChannelClosed);
    // Nothing after it is heard or sent.
    channel.onEvent(() => {
      throw new Error("heard");
    });
    service.send({ method: "apps.closed" });
    service.received();
    expect(await rejection(channel.request("apps.list"))).toBeInstanceOf(
      ChannelClosed,
    );
    expect(service.received()).toEqual([]);
  }
});

test("the longest message is taken", async () => {
  const [service, channel] = open();
  const request = channel.request("apps.list");
  const empty = JSON.stringify({ jsonrpc: "2.0", id: 1, result: "" });
  const filler = "x".repeat(MAX_MESSAGE_LENGTH - empty.length);
  service.send({ id: 1, result: filler });
  expect(await request).toBe(filler);
});

test("a request that is too long is not sent", async () => {
  const [service, channel] = open();
  const long = channel.request("apps.open", { id: "x".repeat(70_000) });
  expect(await rejection(long)).toBeInstanceOf(RangeError);
  expect(service.received()).toEqual([]);
  // The channel stays open, and the next request has the next id.
  const next = channel.request("apps.list");
  expect(service.received()).toMatchObject([{ id: 1 }]);
  service.send({ id: 1, result: 1 });
  expect(await next).toBe(1);
});

test("a channel that ends, fails, or is closed rejects what waits", async () => {
  const ways: ((service: Service, channel: SystemChannel) => void)[] = [
    (service) => service.end(),
    (service) => service.fail(new Error("broken")),
    (_service, channel) => channel.close(),
  ];
  for (const end of ways) {
    const [service, channel] = open();
    const request = channel.request("apps.list");
    end(service, channel);
    expect(await rejection(request)).toBeInstanceOf(ChannelClosed);
    expect(channel.closed && service.closed).toBe(true);
  }
});

test("a service that does not read closes the channel", async () => {
  const [service, channel] = open();
  service.queued = 4 * MAX_MESSAGE_LENGTH + 1;
  const request = channel.request("apps.list");
  expect(await rejection(request)).toBeInstanceOf(ChannelClosed);
});

/** Lets what the channel does after a promise settles happen. */
const settled = () => new Promise((resolve) => setTimeout(resolve, 0));

test("a request from the service is answered by the app's handler", async () => {
  const [service, channel] = open();
  const asked: unknown[] = [];
  channel.serve(async (request) => {
    asked.push(request);
    return { jsonrpc: "2.0", id: request.id, result: { tools: [] } };
  });
  // The app's own request and the service's share no ids.
  const own = channel.request("apps.list");
  service.send({ id: 1, method: "tools/list", params: { _meta: {} } });
  await settled();
  expect(asked).toEqual([
    { jsonrpc: "2.0", id: 1, method: "tools/list", params: { _meta: {} } },
  ]);
  expect(service.received()).toEqual([
    { jsonrpc: "2.0", id: 1, method: "apps.list", params: {} },
    { jsonrpc: "2.0", id: 1, result: { tools: [] } },
  ]);
  service.send({ id: 1, result: { apps: [] } });
  expect(await own).toEqual({ apps: [] });
  expect(channel.closed).toBe(false);
});

test("a request is refused without a handler, or when the handler fails", async () => {
  const [service, channel] = open();
  service.send({ id: 7, method: "tools/list" });
  await settled();
  expect(service.received()).toEqual([
    {
      jsonrpc: "2.0",
      id: 7,
      error: { code: -32601, message: "no such method" },
    },
  ]);
  const reported = spyOn(console, "error").mockImplementation(() => {});
  channel.serve(async () => {
    throw new Error("broken");
  });
  service.send({ id: 8, method: "tools/call", params: {} });
  await settled();
  expect(service.received()).toEqual([
    {
      jsonrpc: "2.0",
      id: 8,
      error: { code: -32603, message: "internal error" },
    },
  ]);
  expect(reported).toHaveBeenCalledTimes(1);
  reported.mockRestore();
  // A response too long to send is an error, and a notification's
  // answer of nothing sends nothing.
  channel.serve(async (request) =>
    request.id === 9
      ? { jsonrpc: "2.0", id: 9, result: "x".repeat(MAX_MESSAGE_LENGTH) }
      : undefined,
  );
  service.send({ id: 9, method: "tools/call" });
  service.send({ id: 10, method: "tools/call" });
  await settled();
  const [tooLong, ...rest] = service.received() as {
    error: { code: number };
  }[];
  expect(tooLong?.error.code).toBe(-32603);
  expect(rest).toEqual([]);
  expect(channel.closed).toBe(false);
});

test("an MCP server answers the service's tool calls over the channel", async () => {
  const [service, channel] = open();
  const server = new McpServer({ name: "test", version: "1" }).tool(
    {
      name: "echo",
      description: "Says the text back.",
      inputSchema: {
        type: "object",
        properties: { text: { type: "string" } },
        required: ["text"],
      },
    },
    ({ text }) => ({ said: text }),
  );
  channel.serve((request) => server.handle(request));
  const _meta = {
    "io.modelcontextprotocol/protocolVersion": PROTOCOL_VERSION,
    "io.modelcontextprotocol/clientCapabilities": {},
  };
  const params = { name: "echo", arguments: { text: "hi" }, _meta };
  service.send({ id: 3, method: "tools/call", params });
  await settled();
  expect(service.received()).toMatchObject([
    {
      jsonrpc: "2.0",
      id: 3,
      result: { structuredContent: { said: "hi" }, isError: false },
    },
  ]);
});

test("a notification is sent with no id, and one too long throws", () => {
  const [service, channel] = open();
  channel.notify("agent.progress", { prompt: 1, text: "Lunch" });
  expect(service.received()).toEqual([
    {
      jsonrpc: "2.0",
      method: "agent.progress",
      params: { prompt: 1, text: "Lunch" },
    },
  ]);
  expect(() =>
    channel.notify("agent.progress", { text: "x".repeat(MAX_MESSAGE_LENGTH) }),
  ).toThrow(RangeError);
});
