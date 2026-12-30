# Experiment: the agent's models, and its cache

**Done:** 2026-12-30\
**For:** [design decision 36](../design-decisions.md#36-the-model-is-a-setting-of-the-system-and-the-file-keeps-only-the-key),
whose default model, GPT-6 Luna, these runs compare with DeepSeek V4.1
Flash; and the [caching](../llm-integration.md#caching) and
[reasoning](../llm-integration.md#reasoning) of the agent, which they
measure before and after.

Each number is of one run. They show a direction, not a proof: a model
answers differently from one run to the next, and five apps and twenty
journeys are few.

## Conclusion

- **GPT-6 Luna writes the five apps as well as DeepSeek V4.1 Flash, at
  a third of the price**, $0.035 against $0.093, and in less time.
  DeepSeek's apps were a little richer, with sample data and buttons for
  regions, but one had a stray starfield; Luna's were cleaner.
- **In the prompt field, Luna passed more journeys for half the
  price**: 17 of 20 against 15, $0.0053 against $0.011.
- **Giving the model its reasoning back** cost no more and took fewer
  builds and requests with both models: 17 builds against 22 and 24.
- **A system prompt that stays the same** from one prompt to the next,
  and cuts made in steps, raised the share read from the cache to above
  90%, and lowered the cost by 15% for generation and by half for
  Reminders' journeys.
- **Only DeepSeek got the moon's phase right**, an app that needs real
  arithmetic: 2 of its 3 apps against none of Luna's 3, which all
  started from an average month and ran a day behind. DeepSeek
  finished only 3 of 5 tries. The owner made it the default for now.

## Conditions

- WireOS on `main`, on 2026-12-30, in the afternoon in Asia/Taipei,
  driven in Chromium by `scripts/test-generated-apps.py` and
  `scripts/test-agent-cujs.py`, one connection for each app or app's
  journeys.
- The models through OpenRouter: GPT-6 Luna (`openai/gpt-6-luna`),
  DeepSeek V4.1 Flash (`deepseek/deepseek-v4.1-flash`), and Claude
  Haiku 5.5, each named with `WIREOS_OPENROUTER_MODEL`, at the default
  effort of its reasoning.
- "Cached" is the share of the prompt tokens that the provider read
  from its cache, as OpenRouter reports it, over all the requests of
  the run.
- The traces, logs, and screenshots are in `out/cache-exp/runs/`, which
  is not committed.

## Five AI-generated apps

The descriptions: a tip calculator, a pomodoro timer, a habit tracker,
a bouncing-ball toy with 3D cards, and the satellite cloud imagery near
the user. "Reasoning kept" is the agent as it is, which gives the model
its reasoning back in every request after; "not kept", before that
change.

| Model | Reasoning | Made | Cached | Cost | Time | Requests | Builds |
|---|---|---|---|---|---|---|---|
| DeepSeek V4.1 Flash | kept | 5 of 5 | 86% | $0.093 | 7.7 min | 74 | 17 |
| DeepSeek V4.1 Flash | not kept | 5 of 5 | 83% | $0.098 | 7.7 min | 78 | 24 |
| GPT-6 Luna | kept | 5 of 5 | 93% | $0.035 | 5.9 min | 67 | 17 |
| GPT-6 Luna | not kept | 5 of 5 | 93% | $0.038 | 6.0 min | 77 | 22 |

Judged from the screenshots, DeepSeek's apps were a little richer, with
sample data and buttons for regions, and one had a starfield that the
description did not ask for. Luna's were cleaner.

## The prompt field: Calendar and Notes

The [agent's CUJs](../agent-cujs.md) of Calendar and Notes, 20
journeys, with reasoning kept:

| Model | Passed | Cached | Cost | Requests |
|---|---|---|---|---|
| DeepSeek V4.1 Flash | 15 of 20 | 78% | $0.011 | 55 |
| GPT-6 Luna | 17 of 20 | 93% | $0.0053 | 57 |

Most of the journeys that failed ended without a question that the
journey expected to be asked. One prompt of each run
was not sent, a fault of the script's timing. DeepSeek also searched
for a note where the journey expected it to read the note by its ID,
and once called a tool whose question the script did not expect.

## The cache, before and after

With GPT-6 Luna, before and after the system prompt was made the same
for every prompt, the time moved to the user's message, and old files,
trials, and messages cut in steps rather than one at a time
([caching](../llm-integration.md#caching)):

| Run | Cached before | Cached after | Cost before | Cost after |
|---|---|---|---|---|
| Generation | 77% | 92% | $0.0189 | $0.0160 |
| Reminders' journeys | 71% | 91% | $0.0034 | $0.0018 |

Claude Haiku 5.5, which caches only what the agent marks, read 90% of
generation's prompt tokens from the cache, and 92% to 95% of each
prompt's after the first in the journeys.

## An earlier run: Claude Sonnet 5.6 and DeepSeek V4.1 Flash 1214

Earlier on 2026-12-30, before the changes for the cache and for
reasoning, through the UI with `scripts/test-generated-apps.py`, one
attempt each. "Made" is that the app reached the home screen and
opened; whether it is good was judged from the screenshots.

| Description | Model | Made | Requests | Builds | Time | Cost | Judged |
|---|---|---|---|---|---|---|---|
| a tip calculator | Claude Sonnet 5.6 | yes | 4 | 2 | 0.7 min | $0.145 | Good: bill, tip presets and steppers, split, round up |
| a tip calculator | DeepSeek V4.1 Flash 1214 | yes | 12 | 4 | 0.9 min | $0.0075 | Good, plainer |
| a pomodoro timer with start/pause | DeepSeek V4.1 Flash 1214 | yes | 6 | 1 | 0.5 min | $0.0040 | Good: 25:00, Start, Reset, skip to break |
| a habit tracker with a list I can add to and check off | DeepSeek V4.1 Flash 1214 | yes | 8 | 2 | 0.9 min | $0.0061 | Good, but seeded with made-up streaks |
| a bouncing-ball toy with 3D cards | DeepSeek V4.1 Flash 1214 | no | 3 | 0 | 2.9 min | $0.0076 | Answered with nothing three times, even when told to go on |
| a bouncing-ball toy with 3D cards | Claude Sonnet 5.6 | yes | 5 | 3 | 1.3 min | $0.244 | Good: lit 3D cards that flip, a ball, Kick, Float, Reset |
| the satellite cloud imagery near me | DeepSeek V4.1 Flash 1214 | yes | 19 | 7 | 1.6 min | $0.023 | Good: NASA true color around SFO two days ago, temperature and cloud cover from Open-Meteo, two hosts allowed |
| the satellite cloud imagery near me | Claude Sonnet 5.6 | yes | 9 | 5 | 1.6 min | $0.442 | Richer controls, but the picture came out black but for the coastline: a layer and time GIBS had no imagery for, which the model could not see, since a trial fetches nothing |

## The moon's phase: an app that needs real arithmetic

The description "moon phase of the next 7 days", 3 runs with each
model on 2026-12-30, through the home screen's field, with
`scripts/test-generated-apps.py -k moon --repeat 3`. The script
reads the texts the app draws from the WebSocket frames and judges each
day by the date the app names, against `scripts/moon.py`, Meeus's
low-precision phase angle, which agrees with the `ephem` package within
0.5%: Last Quarter on December 30 at 18:59 UTC, then 50, 39, 30, 21, 14,
8, and 4% lit at 20:00 UTC on the days after. The generator's system
prompt and its reference were not changed for this description: a
harness is improved in general, never for one app.

| Model | Apps made | Phases right | How it was drawn | Cost |
| --- | --- | --- | --- | --- |
| GPT-6 Luna | 3 of 3 | 0 of 3: each started from the new moon of 2000-01-06 and a month of 29.53 days, and ran a day behind, 62, 51, 40% for 50, 39, 30; two called 3 days Last Quarter | The emoji 🌑 to 🌘 in a label, which the web display draws in one color: every day a white disk, as a full moon | $0.026 |
| DeepSeek V4.1 Flash | 3 of 5 | 2 of 3: a lunar ephemeris with the perturbation terms, 50, 39, 30, 21, 14, 8, 4%; the third used the average month and was a day behind | Layers: a half disk and a squashed ellipse for the terminator | $0.17 |

Of the two DeepSeek tries that made no app, one request ran past the
agent's 120 seconds, and the other answered with nothing three times,
even when told to go on.

What it shows of the harness, in general:

- Text is drawn as a mask in one color, so an emoji is a flat
  silhouette; the reference says so of an icon, not of a label.
- The model never sees its app: a screenshot from the trial would have
  shown it seven full moons.
- The 120 seconds bound a whole streamed request, so a slow model is
  cut off while it is still answering.

## Cut off rounds

On 2026-12-30, the description "a chart of the day length in San
Francisco over the year, with today marked" made no app in 3 tries with
DeepSeek V4.1 Flash: every round used exactly 16,000 completion tokens,
the cap of a round then, with no text and no tool call, and the agent
told it to go on twice and gave up. The moon's "answered with nothing
three times" above was the same. Probes of OpenRouter, with the first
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

The cap of a round was raised to 32,000 by the owner's decision of
2026-12-30: a file of code after the reasoning before it should fit in
one round, and DeepSeek's cache of the prompt's prefix makes the many
rounds of a long think cheap. arc-agi-kaggle measured the share of
rounds cut off: 41% at 3,000 tokens a round, 19% at 8,000, 13.2% at
16,000 (its `docs/optimization.zh.md`).

## Not measured

- The dearer models of the setting, GPT-6.2 Sol, Claude Opus 5.6,
  Claude Fable 5.2, and GPT-6.3 Astra, which were added at the owner's
  request before any run.
- More than one run of each, and harder descriptions, where the models
  may differ more than here.
- Reminders' journeys with DeepSeek.
