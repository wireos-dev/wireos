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

With the three faults fixed and the cap at 32,000, on 2026-12-30 late in
the evening in America/Los_Angeles, through the home screen's field
with `scripts/test-generated-apps.py --no-build`: the six ideas of the
script once with each model, and the day length 3 times with DeepSeek
V4.1 Flash (`--idea … --repeat 3`), with the trace on. The models
through OpenRouter, named with `WIREOS_OPENROUTER_MODEL`, each at the
generation's effort: `max` for DeepSeek, `high` for GPT-6 Luna. "Cut"
is the rounds cut off at the cap; "cached", the share of the prompt
tokens read from the provider's cache. Traces and screenshots are in
`out/cutoff-*`, which is not committed. One run each: a direction, not
a proof.

| Idea | Model | Made | Time | Rounds | Cut | Cached | Cost | Judged from the screenshots |
|---|---|---|---|---|---|---|---|---|
| a tip calculator | DeepSeek V4.1 Flash | yes | 1.9 min | 9 | 0 | 95% | $0.0077 | Presets, a slider, split; the bill the script typed is not shown, in every tip calculator of these runs |
| a pomodoro timer | DeepSeek V4.1 Flash | yes | 1.3 min | 17 | 0 | 88% | $0.022 | Focus, short, long, Start, Reset, Skip; still 25:00 after the script's tap and 3 seconds |
| a habit tracker | DeepSeek V4.1 Flash | yes | 1.7 min | 11 | 0 | 85% | $0.020 | Good: check off, add, remove |
| a bouncing ball, 3D cards | DeepSeek V4.1 Flash | yes | 9.2 min | 29 | 1 | 91% | $0.056 | Lit cards that flip, but a flipped card shows its text mirrored |
| satellite clouds | DeepSeek V4.1 Flash | yes | 3.2 min | 24 | 0 | 91% | $0.054 | Good: NASA imagery around SFO, the day and the width to choose |
| the moon's phase | DeepSeek V4.1 Flash | yes | 5.9 min | 24 | 1 | 99% | $0.067 | The script judged it right: names 7 of 7, percents 6 of 7 |
| the day length | DeepSeek V4.1 Flash | yes | 5.1 min | 18 | 1 | 95% | $0.042 | Right: today 9 h 36 min, sunrise 7:24, sunset 5:00, shortest 9 h 34 min on December 21, longest 14 h 46 min on June 21; bars with today in gold |
| the day length | DeepSeek V4.1 Flash | yes | 4.7 min | 30 | 1 | 95% | $0.107 | Right, the same numbers, "28 s longer than yesterday"; a curve with a small mark for today; two cards cut off their text at the right edge |
| the day length | DeepSeek V4.1 Flash | yes | 4.5 min | 30 | 1 | 95% | $0.065 | Right: 9 h 35 min, sunrise 7:25; a filled area, today a thin white line, hard to see |
| a tip calculator | GPT-6 Luna | yes | 2.0 min | 27 | 0 | 96% | $0.012 | Presets, split |
| a pomodoro timer | GPT-6 Luna | yes | 1.2 min | 9 | 0 | 94% | $0.0037 | Good |
| a habit tracker | GPT-6 Luna | yes | 2.0 min | 17 | 0 | 93% | $0.012 | Good |
| a bouncing ball, 3D cards | GPT-6 Luna | yes | 3.1 min | 35 | 0 | 96% | $0.023 | A ball to tap, three cards to flip |
| satellite clouds | GPT-6 Luna | yes | 0.9 min | 8 | 0 | 93% | $0.0045 | Good: imagery around SFO |
| the moon's phase | GPT-6 Luna | yes | 1.9 min | 26 | 0 | 96% | $0.014 | The script judged it wrong: percents 7 of 7 right, but it named a phase for 2 days alone; every moon drawn as a white disk |

In all, DeepSeek V4.1 Flash made 9 of 9, for $0.44, against 0 of 3 for
the day length and 3 of 5 for the moon before; GPT-6 Luna made 6 of 6,
as before, for $0.069. Of DeepSeek's 192 rounds, 5 were cut off, each
the first round of its app, after 32,000 tokens of reasoning, about
100,000 to 114,000 characters of it. In every one the next round went
on from it ("Let me carry on: I was designing the app. Let me write the
file now", "I was deep in reasoning about moon rendering. Let me settle
on a pragmatic approach") and wrote the whole file, in 5,000 to 26,000
tokens. No tool call was cut in its arguments, and no run reached the
40 rounds or the $2. DeepSeek read 93% to 95% of its prompts from the
cache, GPT-6 Luna 95%: the reasoning carried over goes at the end of
what is sent, and the prefix stays the same. GPT-6 Luna was never cut
off.

The build of these runs had changes of others in the checkout, to
ViewWire's revision, which touch neither the agent nor its prompts.
