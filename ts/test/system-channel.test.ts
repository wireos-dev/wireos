import { expect, test } from "bun:test";
import {
  ChannelClosed,
  MAX_MESSAGE_LENGTH,
  RequestError,
  SystemChannel,
} from "../src/index.ts";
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
