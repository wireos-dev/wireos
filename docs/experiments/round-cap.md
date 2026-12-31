# Experiment: where the 40 rounds of an app go

**Done:** 2026-12-31\
**For:** the cap of 40 rounds on writing an app
(`MAX_GENERATE_ROUNDS`, [How an app is made](../generative-apps.md#how-an-app-is-made)),
and the owner's question whether it should be 100. Follows
[a nudge to write at two thirds of a round](write-nudge.md), whose build
it starts from.

## What was wrong

On 2026-12-31 the owner typed "黃社長的美食地圖" ("President Huang's
food map", the whole description) in the home screen's field, on an
iPad in Asia/Taipei, and DeepSeek V4.1 Flash made no app: it stopped
after the 40 rounds, with about 2.85 million tokens, most of them read
from the cache, for $0.06, and only 2 trials of the app. There was no
trace.

## Reproducing it

The description through the home screen's field with
`scripts/test-generated-apps.py --no-build --idea "黃社長的美食地圖"`,
with DeepSeek V4.1 Flash at the effort `max` and the trace on, 6 times
in America/Los_Angeles and 3 times in Asia/Taipei with the locale
zh-TW (`--time-zone`, `--locale`, added for this; the model is told the
time zone). The build was the owner's of the same morning, with the
nudge to write on. Traces and screenshots are in `out/foodmap-*` of the
copy it ran in, not committed.

| Run | Time zone | Made | Rounds | Builds | `edit_file` | Cost |
|---|---|---|---|---|---|---|
| 1 | Los Angeles | yes | 24 | 6 | 12 | $0.061 |
| 2 | Los Angeles | yes | 20 | 8 | 6 | $0.052 |
| 3 | Los Angeles | yes | 35 | 10 | 17 | $0.141 |
| 4 | Los Angeles | yes | 25 | 9 | 10 | $0.099 |
| 5 | Los Angeles | yes | 18 | 7 | 5 | $0.055 |
| 6 | Los Angeles | yes | 14 | 4 | 5 | $0.048 |
| 7 | Taipei | yes | 30 | 8 | 17 | $0.082 |
| 8 | Taipei | yes | 31 | 14 | 11 | $0.073 |
| 9 | Taipei | **no** | 36 | 8 | 20 | $0.098 |

Run 9 failed in a second way (below), and two of the three later
runs in Taipei with the first changes below ran to the 40 rounds and
made no app, as the owner's did. Written for a user in Taipei, the app is larger: more
places, a search, a form to add a place, in Chinese. The 40 rounds are
not lost to one fault. They go to:

- **One tool call a round.** In the 233 rounds of these 9 runs
  DeepSeek never called more than one tool in a reply, and 103 rounds,
  44%, were a single `edit_file`. A change of layout after the first
  trial, which every food map needed (the trial's screen is 700 by
  413, wider than the phone layout the model first writes), took 4 to
  8 rounds of edits before one build: run 3's rounds 9 to 14, run 9's
  rounds 8 to 14 and 30 to 33. In run 6 of the results below, rounds
  19 to 26 were 8 edits that each made the same change, `hex(INNER)` to
  `INNER`, in another place. The earlier experiments show the same: in
  the 18 runs of DeepSeek in [carrying cut-off rounds over](cut-off-rounds.md)
  and [the nudge to write](write-nudge.md), 3 had rounds with several
  calls; GPT-6 Luna's 6 had none.
- **Trials to look, without a change.** The model calls
  `build_and_try` again on the same files to try other taps: run 8's
  rounds 16 to 21 were six trials in a row, while it worked out where
  its taps by point landed. In four runs, trials went to finding why
  a tap missed: a layer that filled the screen, above the buttons,
  took the presses (the reference has `pointerTransparent` for it).
- **A finish refused for its icon.** In the traces of all three
  experiments, 15 calls of `finish` were refused with "no emoji" for
  the icons ☀, ✓, ☾, ☁, and ★ (run 1's round 22 here): the service
  refuses every character from U+2600 to U+27BF, the whole of
  Miscellaneous Symbols and Dingbats, though most of them, ✓, ★, and ☾
  among them, are not emoji, and the tool's own description offers
  "⏱" as an example.
- **A file over 24 KiB**, written whole and refused, then written again
  in two: runs 2, 3, and 9 lost the 8,000 to 13,000 tokens of their
  second round this way, and run 6 below was refused twice, once for
  24,660 bytes, 84 over.
- **The reference was wrong** about `radialGradient`, whose radius is
  `[rx, ry]` and not a number: 9 compiler errors in the traces, and a
  run that wrote a file of probes to find the signature. And models
  wrote `rgba(0x2f6fde, 0.14)` for a hex color with an alpha 20 times,
  the most common compiler error in the traces.

What was not seen: no error repeated. Of the 85 failed tool calls in
the traces of all three experiments, none was the same as the failure
just before it; the model fixed each compiler error, each crash in a
trial, each refused edit, and went on. A detector of a repeated error
would not have fired once.

### A second fault: the model said it was done without finishing

Run 9 did not run out of rounds. In its round 36 the model answered in
words, "All flows verified … The app is finished and on the home
screen", and had never called `finish`. The agent took an answer with
no tool call as the end, as it does under an app, and the user would
have read that the app was on the home screen when nothing was put
there: a failure hidden, against the rule of CLAUDE.md that failures
are said.

### The owner's run

With no trace, the owner's run cannot be told apart for certain. Its
40 requests and 2 trials fit the runs in Taipei that ran out: a model
that changes the layout one edit a round, and polishes long after the
app works. The iPad's screen is larger than the script's, which
changes what the trial shows, not how the model works.

## What was changed, on the branch `0.9/foodmap`

All are general, for any app and any model; none names the food map.

1. **Several calls a reply.** The system prompt's order of work says:
   "Each reply may call several tools, which run in the order given:
   make every edit that a fix needs in one reply, and call
   build_and_try in the same reply after them, rather than one edit a
   reply." The agent already ran a reply's calls in order.
2. **Told when the rounds run out.** Five rounds before the last
   (`FINAL_ROUNDS`), at the end of what is sent, so that the rest is
   still read from the cache: "Only 5 rounds are left for this app.
   Stop improving it: if the files changed since the last build, call
   build_and_try now; then call finish as soon as the app builds and
   runs, even if it is not perfect."
3. **An answer in words without a finish** that succeeded, in a prompt
   that writes an app, is answered once (`NOT_FINISHED`): "The app is
   not on the home screen: finish has not succeeded in this
   conversation since the user's request. If the app builds and works,
   call finish now. If you cannot make it work, or must ask the user,
   answer in words again." A second answer in words stands.
4. **The last round offers `finish` alone**, for an app not yet on the
   home screen, with "This is the last round: call finish now. The app
   goes on the home screen as it was last built and tried." If it goes
   there so, the answer says that the model used its rounds before it
   said it was done. This keeps the last version that was built and
   tried, with the name, icon, color, and hosts the model chooses, and
   not the agent.
5. **The reference** gives `radialGradient([cx, cy], [rx, ry], ...)`
   and a color with an alpha as `{ ...hex(0x2f6fed), alpha: 0.2 }`.

## Results

The same description and the six ideas of the script, in three steps
as the changes were made. One run each: a direction, not a proof.

| Changes | Run | Time zone | Made | Rounds | Rounds with several calls | `edit_file` | Cost |
|---|---|---|---|---|---|---|---|
| 1, 2 | 1 | Los Angeles | yes | 20 | 8 | 18 | $0.104 |
| 1, 2 | 2 | Los Angeles | yes | 29 | 0 | 17 | $0.052 |
| 1, 2 | 3 | Los Angeles | yes | 39 | 0 | 26 | $0.086 |
| 1, 2, 3 | 4 | Taipei | yes | 27 | 0 | 10 | $0.065 |
| 1, 2, 3 | 5 | Taipei | **no**, 40 rounds | 40 | 11 | 33 | $0.143 |
| 1, 2, 3 | 6 | Taipei | **no**, 40 rounds | 40 | 0 | 23 | $0.084 |
| 1 to 5 | 7 | Taipei | yes | 15 | 0 | 8 | $0.042 |
| 1 to 5 | 8 | Taipei | yes | 38 | 14 | 46 | $0.098 |
| 1 to 5 | 9 | Taipei | yes | 40 | 0 | 23 | $0.083 |

- **The notice of the last rounds is followed some of the time.** In
  run 3, from round 31 the model polished one edit a round; told at
  round 36, it edited once, built at 37, called `finish` at 38, and
  said so at 39. Run 8 was told at 36 and finished at 37; run 9, told
  at 36, finished at 39 and said so in its 40th and last round. But in runs 5
  and 6 it was told at 36 and went on editing and building to the 40th
  round, though its app had built and run since round 20 in run 5 and
  round 27 in run 6. A request near the end of a long conversation
  is not enough by itself.
- **The last round with `finish` alone** is what keeps such an app.
  Run 5's 40th request, sent again by hand with `finish` alone and the
  message of change 4, made the model call `finish`, with a name, an
  icon, a color, and the hosts, in 2 of 2 tries, for $0.015.
- **Several calls a reply helps when it is followed, and it is
  followed in half the runs**: 11 of the 21 runs with it had rounds
  with several calls, against 0 of the 9 before it and 3 of 18 in the
  experiments before, but runs 2, 3, 6, 7, and 9 made one edit a round
  all along, and run 5 ran out with 11 rounds of several calls. An
  `edit_file` that takes several replacements is the stronger fix
  (below).
- **The answer without a finish** did not happen again; its tests in
  `agent/test/agent.test.ts` cover it, and the last round's.

| Changes | Idea | Made | Rounds | Several calls | Cost | Before ([the nudge to write](write-nudge.md#results)): rounds, cost |
|---|---|---|---|---|---|---|
| 1, 2 | a tip calculator | yes | 11 | 0 | $0.016 | 8, $0.025 |
| 1, 2 | a pomodoro timer | yes | 7 | 2 | $0.016 | 6, $0.0093 |
| 1, 2 | a habit tracker | yes | 23 | 0 | $0.067 | 10, $0.014 |
| 1, 2 | a bouncing ball, 3D cards | yes | 12 | 2 | $0.043 | 17, $0.043 |
| 1, 2 | satellite clouds | yes | 7 | 4 | $0.021 | 14, $0.035 |
| 1, 2, 3 | the moon's phase | yes; judged wrong, names 5 of 7: a day of 3% called New Moon, and the first day not shown | 16 | 2 | $0.039 | 18, $0.036 |
| 1 to 5 | a tip calculator | yes | 7 | 1 | $0.013 | |
| 1 to 5 | a pomodoro timer | yes | 9 | 0 | $0.012 | |
| 1 to 5 | a habit tracker | yes | 8 | 2 | $0.028 | |
| 1 to 5 | a bouncing ball, 3D cards | yes | 9 | 4 | $0.022 | |
| 1 to 5 | satellite clouds | yes | 7 | 0 | $0.014 | |
| 1 to 5 | the moon's phase | yes; judged right, names and percents 6 of 7 | 17 | 4 | $0.045 | |

The habit tracker's 23 rounds with changes 1 and 2 held ten trials,
most of them to find why a tap on a card missed (a layer meant to take
taps over the card was only as tall as its text), and a `finish`
refused for the icon ✓.

DeepSeek's six ideas took 76 rounds and $0.20 with changes 1 and 2,
and 57 rounds and $0.13 with all five, against 73 and $0.16 before:
no worse, within the spread of one run each. Every app was made.

The experiment cost about $1.81 in all, below the $3 it was given:
$1.80 in the runs, and $0.015 in sending run 5's last request again.

## Decision

The owner, on 2026-12-31: merge changes 1 to 5, and raise the cap to
80 rounds. The other proposals below are open.

## Proposals

- **Keep changes 1 to 5.** The last round with `finish` alone (4) is
  what turns the owner's failure into an app; the notice (2) makes it
  rarer; the answer without a finish (3) stops a hidden failure; the
  reference (5) is a correction.
- **Raise the cap to 80, not 100.** Of the 18 runs of the food map, 7
  used 35 to 40 rounds, 2 ran out, and 3 more finished in the last 5
  rounds, after the notice; an app of that size needs more room
  than 40 leaves, and the model works on usefully past it: the
  runs that ran out had apps that built and ran, and were still being
  improved. The cap is not what bounds the spend: $2 a prompt does. A
  round late in a run of DeepSeek costs about $0.001 to $0.004, with
  90% or more of its prompt read from the cache, so 40 rounds more
  cost a few cents; with a dearer model, such as Claude Sonnet, $2 is
  reached first. What the cap bounds is the time, about 11 seconds a
  round here, so 80 rounds is about 15 minutes and 100 about 18, and a
  loop that makes no progress, of which none was seen. 80 is picked as
  twice the cap that the longest runs reached. Not prototyped: one
  constant, best judged after the next point, which shortens runs.
- **An `edit_file` with several replacements**, `edits: [{old_text,
  new_text}]`, applied in order and refused whole if one does not
  apply, or a `replace_all` flag: in the launcher service's tools, in
  Rust. It would have made the 8 rounds of the same edit one, and a
  change of layout one round, whether the model follows the prompt or
  not. Not prototyped: it changes the trusted side, and the reference
  and its test with it.
- **Refuse only emoji in an icon**: the characters whose default
  presentation is emoji (Unicode's `Emoji_Presentation`) and U+FE0F,
  not the whole of U+2600 to U+27BF. It would have saved 15 rounds in
  these traces. Check first how ☀ and ☁ look on iOS, which may draw
  them as emoji without U+FE0F.
- **A trial that says what a tap hit**: when a tap lands on no button,
  the trial could say which layer took it, so that the model does not
  spend trials finding a layer that swallows presses.
- **A repeated identical error**: not proposed, as none was seen.
