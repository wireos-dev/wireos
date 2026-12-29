import { expect, test } from "bun:test";
import { events } from "../src/sse.ts";

async function* chunks(...texts: string[]): AsyncGenerator<Uint8Array> {
  for (const text of texts) {
    yield new TextEncoder().encode(text);
  }
}

async function all(body: AsyncIterable<Uint8Array>): Promise<unknown[]> {
  const out: unknown[] = [];
  for await (const event of events(body)) {
    out.push(event);
  }
  return out;
}

test("events are parsed across chunks, comments skipped, until [DONE]", async () => {
  const body = chunks(
    ": OPENROUTER PROCESSING\n\n",
    'data: {"a":',
    "1}\r\n\r\ndata: ",
    '{"b":"\u4e2d"}\n\n',
    "data: [DONE]\n\n",
    'data: {"after":true}\n\n',
  );
  expect(await all(body)).toEqual([{ a: 1 }, { b: "\u4e2d" }]);
});

test("a last event without its empty line is still taken", async () => {
  expect(await all(chunks('data: {"a":1}\n'))).toEqual([{ a: 1 }]);
});

test("data that is not JSON throws", async () => {
  await expect(all(chunks("data: {nope\n\n"))).rejects.toThrow();
});
