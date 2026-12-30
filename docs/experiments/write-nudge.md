# Experiment: a nudge to write at two thirds of a round

**Done:** in progress, 2026-12-31\
**For:** the TODO item under "Our own coding harness": whether a round
of writing an app that has reasoned long, with nothing written, should
be ended and the model told to write the code now. Compared with
[carrying cut-off rounds over](cut-off-rounds.md), which it builds on.

## What it does

With `WIREOS_AGENT_WRITE_NUDGE=1`, which the launcher service passes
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

## Results

To be measured.
