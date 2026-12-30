import { expect, test } from "bun:test";
import {
  MAX_REASONING,
  ReasoningPieces,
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
