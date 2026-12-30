import { expect, test } from "bun:test";
import { compacted, cutCount } from "../src/generate/prompt.ts";
import type { ChatMessage } from "../src/openrouter.ts";

/** A round of generation: a file written, then a build tried. */
function round(n: number): ChatMessage[] {
  const write = `w${n}`;
  const tried = `t${n}`;
  return [
    {
      role: "assistant",
      content: null,
      tool_calls: [
        {
          id: write,
          type: "function",
          function: {
            name: "write_file",
            arguments: JSON.stringify({
              path: "src/main.ts",
              content: `// version ${n}\n${"x".repeat(2000)}`,
            }),
          },
        },
      ],
    },
    { role: "tool", tool_call_id: write, content: "written" },
    {
      role: "assistant",
      content: null,
      tool_calls: [
        {
          id: tried,
          type: "function",
          function: { name: "build_and_try", arguments: "{}" },
        },
      ],
    },
    {
      role: "tool",
      tool_call_id: tried,
      content: `screen ${n}\n${"y".repeat(2000)}`,
    },
  ];
}

function history(rounds: number): ChatMessage[] {
  return [
    { role: "user", content: "a timer" },
    ...Array.from({ length: rounds }, (_, n) => round(n)).flat(),
  ];
}

const cut = (messages: readonly ChatMessage[]) =>
  messages.filter((message) => JSON.stringify(message).includes("cut")).length;

test("what is cut is cut in steps, keeping the newest whole", () => {
  expect([0, 2, 5, 6, 9, 10].map((n) => cutCount(n, 2, 4))).toEqual([
    0, 0, 0, 4, 4, 8,
  ]);
  // Five rounds: five results and five writes, all whole.
  expect(cut(compacted(history(5)))).toBe(0);
  // Six: four results cut, the writes whole.
  expect(cut(compacted(history(6)))).toBe(4);
  // Twelve: eight results and six writes cut.
  expect(cut(compacted(history(12)))).toBe(14);
  const last = compacted(history(12)).at(-1);
  expect(last?.role === "tool" && last.content).toStartWith("screen 11");
});

test("the history up to the newest cut is sent the same from round to round", () => {
  let changed = 0;
  for (let rounds = 1; rounds < 20; rounds++) {
    const before = compacted(history(rounds));
    const after = compacted(history(rounds + 1));
    if (
      JSON.stringify(after.slice(0, before.length)) !== JSON.stringify(before)
    ) {
      changed += 1;
    }
  }
  // Only the rounds where a step is cut change what was sent before:
  // results at 6, 10, 14, 18 and writes at 12, 18.
  expect(changed).toBe(5);
});
