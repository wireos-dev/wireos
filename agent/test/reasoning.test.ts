import { expect, test } from "bun:test";
import { compacted } from "../src/generate/prompt.ts";
import type { ChatMessage } from "../src/openrouter.ts";
import {
  MAX_REASONING,
  ReasoningPieces,
  boundedReasoning,
  readable,
  reasoningRequest,
} from "../src/reasoning.ts";

test("the effort asked for is the model's own, or reasoning is just turned on", () => {
  expect(
    reasoningRequest({ efforts: ["low", "medium"], defaultEffort: "medium" }),
  ).toEqual({ effort: "medium" });
  expect(reasoningRequest({ efforts: [] })).toEqual({ enabled: true });
  expect(
    reasoningRequest({ efforts: ["high"], defaultEffort: "medium" }),
  ).toEqual({ enabled: true });
});

test("reasoning without details is kept as its text, and too much as none", () => {
  const plain = new ReasoningPieces();
  plain.add({ reasoning: "Let me " });
  plain.add({ reasoning: "see." });
  expect(plain.done()).toEqual({ text: "Let me see." });
  const long = new ReasoningPieces();
  for (let n = 0; n < 3; n++) {
    long.add({
      reasoning_details: [
        {
          type: "reasoning.text",
          text: "x".repeat(MAX_REASONING / 2),
          index: 0,
        },
      ],
    });
  }
  expect(long.done()).toEqual({});
  // What is not a detail is not kept.
  const junk = new ReasoningPieces();
  junk.add({ reasoning_details: [3, null, { text: "no type" }] });
  expect(junk.done()).toEqual({});
});

test("the trace is given what can be read, never what is encrypted", () => {
  expect(
    readable([
      { type: "reasoning.summary", summary: "Plan." },
      { type: "reasoning.encrypted", data: "gAAA" },
      { type: "reasoning.text", text: "Think.", signature: "sig" },
    ]),
  ).toBe("Plan.\n\nThink.");
});

const answer = (n: number, size: number): ChatMessage => ({
  role: "assistant",
  content: `answer ${n}`,
  reasoning_details: [{ type: "reasoning.text", text: "r".repeat(size) }],
});

test("past the most kept, the oldest answers' reasoning goes, in one step", () => {
  const messages: ChatMessage[] = Array.from({ length: 10 }, (_, n) => [
    { role: "user" as const, content: `prompt ${n}` },
    answer(n, 1000),
  ]).flat();
  expect(boundedReasoning(messages, 20_000)).toEqual(messages);
  const bounded = boundedReasoning(messages, 8_400);
  const kept = bounded.filter(
    (message) => message.role === "assistant" && message.reasoning_details,
  );
  // Down to half the most, each about 1,040 characters of JSON: the
  // newest four answers keep theirs.
  expect(kept.map((message) => message.content)).toEqual([
    "answer 6",
    "answer 7",
    "answer 8",
    "answer 9",
  ]);
  expect(bounded[1]).toEqual({ role: "assistant", content: "answer 0" });
});

test("generation drops the reasoning before the newest cut, with it", () => {
  const tried = (n: number): ChatMessage[] => [
    {
      role: "assistant",
      content: null,
      reasoning_details: [{ type: "reasoning.text", text: `r${n}` }],
      tool_calls: [
        {
          id: `t${n}`,
          type: "function",
          function: { name: "build_and_try", arguments: "{}" },
        },
      ],
    },
    { role: "tool", tool_call_id: `t${n}`, content: `screen ${n}` },
  ];
  const history: ChatMessage[] = [
    { role: "user", content: "a timer" },
    ...Array.from({ length: 6 }, (_, n) => tried(n)).flat(),
  ];
  const sent = compacted(history);
  const reasoned = sent.flatMap((message, at) =>
    message.role === "assistant" && message.reasoning_details ? [at] : [],
  );
  // Four trials are cut, the newest at 8: the answers after it keep
  // their reasoning.
  expect(reasoned).toEqual([9, 11]);
});
