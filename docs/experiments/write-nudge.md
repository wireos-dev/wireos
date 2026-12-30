# Experiment: a nudge to write at two thirds of a round

**Done:** 2026-12-31\
**For:** the TODO item under "Our own coding harness": whether a round
of writing an app that has reasoned long, with nothing written, should
be ended and the model told to write the code now. Compared with
[carrying cut-off rounds over](cut-off-rounds.md), which it builds on.

## What it does

With `WIREOS_AGENT_WRITE_NUDGE=1` (now the default; `0` turns it off), which the launcher service passes
to the agent in `agent.start`, a round of writing an app that has
streamed reasoning for two thirds of its cap, 21,333 of 32,000 tokens
(`WRITE_AT`), with no text and no tool call yet, is ended by the agent:
it cancels the stream, which stops the provider. Its reasoning so far
is carried into the next round, as a cut-off round's is, and the model
is told:

> You have reasoned long enough for this round. Do not start over and
> do not reason it all through again: from where your reasoning
> stopped, write the code now with the tools, then build and try it,
> and fix what fails.

The round after has its whole cap, so that a model that reasons on is
not ended again and again. A round that has begun a tool call or text
is never ended. The share is counted from the characters of reasoning
streamed, at 3.5 to a token, as DeepSeek V4.1 Flash's came
(`REASONING_CHARS_PER_TOKEN`), since the tokens are reported only at
the end; GPT-6 Luna's reasoning is encrypted, and only its summaries
are counted, so it is rarely ended. A cancelled stream has no report of
its usage, and the agent asks OpenRouter's statistics of the generation
for it (`/generation?id=`), which OpenRouter had 3 to 7 seconds after
the cancel, and which count only the tokens generated.

## What arc-agi-kaggle found, both ways

Its journal (`docs/experiments-arc2/journal.zh.md`) ended the thinking
of a model that answered once, without tools, at a budget of 4,096
tokens:

- **For:** 15 of 17 rounds reached the budget, and 6 of the 8 rounds
  that solved their puzzle were rounds whose thinking had been ended:
  the model usually had the right rule by 4,096 tokens, and the
  thinking after it was not needed. One puzzle, 00dbd492, was solved
  by the forced answer and not by the tool loop, which had no such
  end.
- **Against:** at a lower effort, 3 rounds ran to the cap of 16,384
  after the thinking was ended: the model wrote a program, then went on
  reasoning in its answer ("Wait, let me re-check…"), wrote another,
  and so on. Ending the thinking moved the reasoning into the answer.
  Its conclusion was that tools, which let the model test an idea,
  were the cure, not budgets.

Here the model has tools: `build_and_try` tests what it wrote.

## Conclusion

- **The nudge ended exactly the rounds that ran long**: with DeepSeek
  V4.1 Flash, the first round of 6 of its 9 apps, the five whose first
  round had been cut off at 32,000 without it, and one more. Each was
  ended after about 19,000 tokens, and in every one the next round
  wrote the whole file at once, in 3,700 to 9,700 tokens, against 5,200
  to 25,800 after a cut-off round. None went on reasoning in its answer,
  as arc-agi-kaggle saw.
- **It made every app, and none worse**: DeepSeek 9 of 9 and GPT-6
  Luna 6 of 6, as without it; the day length right in all 3, the
  moon's phase right with both models.
- **DeepSeek's six ideas took a third less**: 73 rounds against 114,
  16 minutes against 23, $0.16 against $0.23, mostly from the bouncing
  ball, 3.9 minutes against 9.2. The day length took as long and cost
  the same: 90 rounds against 78, $0.21 against $0.21.
- **GPT-6 Luna was never ended**: its reasoning is encrypted and only
  its summaries are counted, and it never neared its cap. Its
  differences, $0.051 against $0.069, are a model's from one run to the
  next.
- One run of each: a direction, not a proof. The owner made it the
  default on 2026-12-31, as the risk is low: `WIREOS_AGENT_WRITE_NUDGE=0`
  turns it off, to compare without it.

## Results

On 2026-12-31, just after [the runs without it](cut-off-rounds.md#results),
the same ideas and models with `WIREOS_AGENT_WRITE_NUDGE=1`, the same
script, effort, and trace; the build had the same changes of others,
to ViewWire's revision. "Ended" is the rounds the agent ended at two
thirds; "after" is the tokens of the round after it. The cost of an
ended round is OpenRouter's statistics of its generation, which five
of the six had; the clouds' had none by the last wait, about 20
seconds, so its round, $0.005 to $0.026 as the others cost, is not in
its cost. Traces and screenshots are in `out/nudge-*`, which is
not committed.

| Idea | Model | Made | Time | Rounds | Ended | After | Cached | Cost | Without it: time, rounds, cost | Judged from the screenshots |
|---|---|---|---|---|---|---|---|---|---|---|
| a tip calculator | DeepSeek V4.1 Flash | yes | 1.6 min | 8 | 0 | | 67% | $0.025 | 1.9 min, 9, $0.0077 | Presets, split; the bill the script typed is not shown, as before |
| a pomodoro timer | DeepSeek V4.1 Flash | yes | 2.2 min | 6 | 0 | | 91% | $0.0093 | 1.3 min, 17, $0.022 | Focus, short, long, Start, Reset; 25:00 after the script's tap |
| a habit tracker | DeepSeek V4.1 Flash | yes | 2.0 min | 10 | 0 | | 90% | $0.014 | 1.7 min, 11, $0.020 | Good, seeded with made-up streaks |
| a bouncing ball, 3D cards | DeepSeek V4.1 Flash | yes | 3.9 min | 17 | 1 at 19,187 | 3,660, write and build | 91% | $0.043 | 9.2 min, 29, $0.056 | A ball, cards that flip, a count of flips |
| satellite clouds | DeepSeek V4.1 Flash | yes | 3.4 min | 14 | 1 at 18,687 | 3,965, write | 94% | $0.035 | 3.2 min, 24, $0.054 | NASA imagery around SFO, kinds and regions to choose |
| the moon's phase | DeepSeek V4.1 Flash | yes | 3.1 min | 18 | 1 at 19,359 | 5,339, write | 93% | $0.036 | 5.9 min, 24, $0.067 | The script judged it right: names and percents 6 of the 6 it said |
| the day length | DeepSeek V4.1 Flash | yes | 7.2 min | 35 | 1 at 19,071 | 9,685, write | 92% | $0.101 | 5.1 min, 18, $0.042 | Right, 9 h 36 min, sunrise 7:23, sunset 4:59; the solstices a day late, December 22 and June 22; bars, today in gold, ◀ ▶ to move |
| the day length | DeepSeek V4.1 Flash | yes | 5.4 min | 29 | 1 at 19,199 | 4,619, write | 93% | $0.057 | 4.7 min, 30, $0.107 | Right, 9 h 36 min, sunrise 7:24, sunset 5:00; bars, today in gold |
| the day length | DeepSeek V4.1 Flash | yes | 4.9 min | 26 | 1 at 19,229 | 3,909, write | 89% | $0.048 | 4.5 min, 30, $0.065 | Right, 9 h 36 min, "+30 s vs yesterday"; a bar a week, today marked, buttons for the longest and shortest day |
| a tip calculator | GPT-6 Luna | yes | 1.6 min | 16 | 0 | | 93% | $0.010 | 2.0 min, 27, $0.012 | Presets, split |
| a pomodoro timer | GPT-6 Luna | yes | 0.8 min | 10 | 0 | | 94% | $0.0038 | 1.2 min, 9, $0.0037 | Good: 24:40 and Pause after the script's tap |
| a habit tracker | GPT-6 Luna | yes | 1.6 min | 14 | 0 | | 90% | $0.0078 | 2.0 min, 17, $0.012 | Good, empty to start |
| a bouncing ball, 3D cards | GPT-6 Luna | yes | 1.6 min | 9 | 0 | | 90% | $0.0094 | 3.1 min, 35, $0.023 | A ball; the cards draw both faces at once, one mirrored |
| satellite clouds | GPT-6 Luna | yes | 2.1 min | 17 | 0 | | 93% | $0.012 | 0.9 min, 8, $0.0045 | Good: imagery around SFO |
| the moon's phase | GPT-6 Luna | yes | 1.3 min | 11 | 0 | | 92% | $0.0076 | 1.9 min, 26, $0.014 | The script judged it right, 7 of 7; every moon a white disk |

In all:

| Set | Nudge | Made | Time | Rounds | Ended or cut | Cached | Cost |
|---|---|---|---|---|---|---|---|
| DeepSeek V4.1 Flash, six ideas | off | 6 of 6 | 23.2 min | 114 | 2 cut | 93% | $0.226 |
| DeepSeek V4.1 Flash, six ideas | on | 6 of 6 | 16.2 min | 73 | 3 ended | 91% | $0.163 |
| DeepSeek V4.1 Flash, day length ×3 | off | 3 of 3, all right | 14.3 min | 78 | 3 cut | 95% | $0.213 |
| DeepSeek V4.1 Flash, day length ×3 | on | 3 of 3, all right | 17.5 min | 90 | 3 ended | 92% | $0.206 |
| GPT-6 Luna, six ideas | off | 6 of 6 | 11.1 min | 122 | 0 | 95% | $0.069 |
| GPT-6 Luna, six ideas | on | 6 of 6 | 9.0 min | 77 | 0 | 92% | $0.051 |

An ended round costs what it generated, about 19,000 tokens, against
32,000 for a cut-off one, and the round after it was shorter too. The
share read from the cache fell a little, 91% and 92% against 93% and
95%: OpenRouter's statistics of an ended generation said nothing was
read from the cache, though the provider may have read it, and its
cost is the statistics' own. The runs with the nudge cost $0.42 in
all, those without it $0.51, and both experiments with their probes
about $0.98.
