import { expect, test } from "bun:test";
import { Net, NetError, type Requester } from "../src/index.ts";
import { RequestError } from "../src/system-channel.ts";

/** A channel that answers each request with `answer`, and keeps them. */
function channel(answer: (method: string, params: unknown) => unknown): {
  requester: Requester;
  asked: [string, unknown][];
} {
  const asked: [string, unknown][] = [];
  return {
    asked,
    requester: {
      request: async (method, params) => {
        asked.push([method, params]);
        return answer(method, params);
      },
      onEvent: () => {},
    },
  };
}

test("text, JSON, and pictures are asked of the system, by URL", async () => {
  const { requester, asked } = channel((_, params) =>
    (params as { as: string }).as === "image"
      ? { path: "/session/abc/1.png", width: 512, height: 256 }
      : { status: 200, text: '{"temperature":12}' },
  );
  const net = new Net(requester);
  expect(await net.json("https://api.open-meteo.com/v1/forecast")).toEqual({
    temperature: 12,
  });
  expect(await net.image("https://gibs.earthdata.nasa.gov/x.png")).toEqual({
    path: "/session/abc/1.png",
    width: 512,
    height: 256,
  });
  expect(asked).toEqual([
    [
      "net.fetch",
      { url: "https://api.open-meteo.com/v1/forecast", as: "text" },
    ],
    [
      "net.fetch",
      { url: "https://gibs.earthdata.nasa.gov/x.png", as: "image" },
    ],
  ]);
});

test("a refusal, a URL that is not https, and an answer that is not JSON are NetErrors", async () => {
  const { requester, asked } = channel(() => {
    throw new RequestError(-32000, "the user did not allow api.example.com");
  });
  const net = new Net(requester);
  await expect(net.text("https://api.example.com/")).rejects.toThrow(
    new NetError("the user did not allow api.example.com"),
  );
  await expect(net.text("http://api.example.com/")).rejects.toBeInstanceOf(
    NetError,
  );
  expect(asked.length).toBe(1);
  const plain = new Net(channel(() => ({ text: "<html>" })).requester);
  await expect(plain.json("https://a.example/")).rejects.toThrow(
    "did not answer with JSON",
  );
  const odd = new Net(
    channel(() => ({ path: "https://evil/x.png", width: 1, height: 1 }))
      .requester,
  );
  await expect(odd.image("https://a.example/x.png")).rejects.toThrow(
    "no picture",
  );
});
