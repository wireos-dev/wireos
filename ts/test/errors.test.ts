import { expect, test } from "bun:test";
import { ChannelClosed, RequestError } from "../src/index.ts";

test("a request's error carries the code and the message", () => {
  const error = new RequestError(-32000, "apps.open: an app is open already");
  expect(error).toBeInstanceOf(Error);
  expect(error.code).toBe(-32000);
  expect(error.message).toBe("apps.open: an app is open already");
  expect(error.name).toBe("RequestError");
});

test("a closed channel's error says why", () => {
  const error = new ChannelClosed("the service closed it");
  expect(error.message).toBe(
    "the system channel is closed: the service closed it",
  );
  expect(error.name).toBe("ChannelClosed");
});
