# Experiment: carrying cut-off rounds over

**Done:** 2026-12-31\
**For:** the agent's loop of writing an app
([Reasoning](../llm-integration.md#reasoning)): what a round cut off at
its cap does, and the cap itself. Follows
[the agent's models, and its cache](agent-models-and-cache.md), whose
DeepSeek runs answered with nothing; compared with
[a nudge to write at two thirds of a round](write-nudge.md).

## What was wrong

On 2026-12-30, the description "a chart of the day length in San
Francisco over the year, with today marked" made no app in 3 tries with
DeepSeek V4.1 Flash: every round used exactly 16,000 completion tokens,
the cap of a round then, with no text and no tool call, and the agent
told it to go on twice and gave up. The moon's "answered with nothing
three times" in [the experiment before](agent-models-and-cache.md#the-moons-phase-an-app-that-needs-real-arithmetic)
was the same, and its "ran past the agent's 120 seconds" the third
fault below. Probes of OpenRouter, with the first
request of one of those tries sent again by hand, found three faults:

- **The reasoning was thrown away.** DeepSeek's reasoning streamed
  through Cohere as 4,887 pieces of a few characters, each with its
  type, format, and index again: 55,384 characters of reasoning, but
  404,621 of JSON counted piece by piece, past the 256 KiB a completion
  may keep, so none was kept, and each round started from nothing. The
  agent now counts the reasoning as its pieces are put together.
- **A cut-off round counted as an empty answer**, with two nudges at
  most. The response said why it ended, `finish_reason` `length`, and
  the agent did not read it. It now carries such a round on, as many
  times as the 40 rounds and the $2 allow, and the trace has
  `finishReason`, `nativeFinishReason`, and `provider`.
- **A long round timed out**: 16,000 tokens took 62 seconds through
  Cohere, and the agent's 120 seconds were for the whole request. The
  limit is now on silence.

## Whether a provider goes on from a cut-off round

Whether a provider takes an assistant message that has reasoning and no
answer, and goes on from it: the request above, cut off at 16,000
tokens, then the same with that message and the nudge "Your reply was
cut off at the length limit. Do not start over: carry on from where
your reasoning stopped, and call the tool now", capped at a few hundred
tokens to read how the next round begins.

| Model, provider | Reasoning sent as | Taken | Prompt tokens | Went on |
|---|---|---|---|---|
| DeepSeek V4.1 Flash, Cohere | `reasoning_details`, text null | yes | 24,847, from 8,806 | "Let me continue: I was planning the app. I'll write the file now." |
| DeepSeek V4.1 Flash, Cohere | the reasoning as the text | yes | 24,847 | "Let me write the file now" |
| DeepSeek V4.1 Flash, DeepInfra | `reasoning_details`, text null | yes | 24,845 | "I need to write the code now. Let me write src/main.ts with the plan I had." |
| DeepSeek V4.1 Flash, Wafer | `reasoning_details`, text null | yes | 24,877 | "Let me just write the file now." |
| DeepSeek V4.1 Flash, Alibaba | `reasoning_details` or `reasoning`, text null | no: 400, "The content field is a required field" | | |
| DeepSeek V4.1 Flash, Alibaba | `reasoning_details`, text empty | yes | 24,845 | "Let me write the source file now. I was designing the app" |
| GPT-6 Luna, OpenAI, cut at 1,500 | `reasoning_details` (summaries and encrypted), text null or empty | yes | 9,546, from 8,005 | went on planning the chart |

Every provider took the reasoning as details with an empty text, and
the model went on from it, so the agent sends it so, and does not copy
the reasoning into the text, as arc-agi-kaggle's harness does. The
probes cost about $0.05.

## The cap of a round

The cap of a round was raised to 32,000 by the owner's decision of
2026-12-30: a file of code after the reasoning before it should fit in
one round, and DeepSeek's cache of the prompt's prefix makes the many
rounds of a long think cheap. arc-agi-kaggle measured the share of
rounds cut off: 41% at 3,000 tokens a round, 19% at 8,000, 13.2% at
16,000 (its `docs/optimization.zh.md`).

## Results

To be measured.
