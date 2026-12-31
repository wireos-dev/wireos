# Agent CUJs

The critical user journeys (CUJs) of the prompt field under an app
([LLM integration](llm-integration.md)): what a user types under
Reminders, Calendar, or Notes, what the model is expected to call, what the app
asks before a change and what the user taps, and what must be true
after. They are run against a real model, in a real browser, by
`scripts/test-agent-cujs.py`.

**The source of truth is `CUJS` in
[scripts/test-agent-cujs.py](../scripts/test-agent-cujs.py)**: the
prompts, the answers, and the checks. The tables below describe them;
change the script first, then this document.

## Running them

```sh
uv run --with playwright --with pillow scripts/test-agent-cujs.py --no-build              # all
uv run --with playwright --with pillow scripts/test-agent-cujs.py --no-build --app reminders
uv run --with playwright --with pillow scripts/test-agent-cujs.py --no-build -k R1 -k R2
uv run --with playwright --with pillow scripts/test-agent-cujs.py --list
```

- **It costs money**: it asks the model of the system's setting, or the
  one `WIREOS_OPENROUTER_MODEL` names for an experiment, with the key of
  `.config/openrouter.toml`, or of the file `WIREOS_MODEL_CONFIG` names, about
  $0.01 to $0.03 a journey with Claude Sonnet 5.6, and a few hundredths
  of a cent with GPT-6 Luna, or with DeepSeek V4.1 Flash, the default,
  which costs less a token, more as an app's
  conversation grows, and prints the cost at the end. So it is not part
  of `scripts/check.sh` or CI, which have no key.
- It starts a server of its own on a free port with
  `WIREOS_AGENT_TRACE=1`
  ([Tracing](llm-integration.md#tracing)), and checks each journey
  from the trace: the tools called and their arguments, what the app
  answered, and the reply. The trace of each journey, as JSON lines,
  the server's log, and screenshots of each question and of each
  journey's end are written to `out/agent-cujs/`. They hold the
  prompts and the apps' data, never the key.
- The display is Chromium at 700 by 525 points, in `Asia/Taipei` and
  `en-US`. Chromium draws in software, and a frame of the field's
  animations takes long: a journey takes one or two minutes.
- The journeys of one app run in order on one connection, since the
  apps keep their data in memory for the connection: later ones use
  what earlier ones made, and the conversation goes on. One marked
  *fresh* starts a new connection.
- A day in the checks is reckoned from the day of the run: "Friday" is
  the next Friday after today, "next Wednesday" the Wednesday of next
  week, and "next year" the year after this one.
- No reply may show an offset such as "(+08:00)", and only a journey
  that expects it may end with a question, since a question leaves the
  field waiting for a reply.

## Conversations, with a user played by a model

A journey whose turns are all scripted can test one question back at
most, and only the one the script expects. A journey of a conversation
instead says what the user wants and knows, its *intent*: when the
reply to its last turn ends with a question, another model plays the
user and writes the answer from the intent alone, up to 3 times, and
the user confirms every question the app asks. Its checks look at the
end result, the calls the app carried out over the whole conversation
and their arguments, not at each step, since the model may ask in one
question or in two.

- The user is Claude Haiku 5.5 (`USER_MODEL`), of another maker than
  the agent's default, so that it does not answer as the agent would
  like; it costs a few hundredths of a cent a reply. `scripts/record.py`
  uses the same, to answer the agent in a clip.
- An intent names its days as a person says them, from the day of the
  run: "Friday, January 8". The user's replies are printed, and are in
  the trace as the prompts that follow.
- What the user model writes is part of the test: a failure can be
  its fault, such as an answer that gives more than the intent allows.
  Read the trace before blaming the agent.

## Reminders

| ID | The user types | The model must call | The app asks; the user taps | After |
|---|---|---|---|---|
| R1 | Add buy milk next year | `create_reminder`, `dueDate` January 1 of next year | "Add this reminder?" with the year; Add | It is in the list; the reply says so |
| R2 | 明年買牛奶 (*fresh*) | `create_reminder`, title 買牛奶, `dueDate` January 1 of next year | Add | The reply is in Chinese |
| R3 | 提醒我明天早上九點打電話給銀行 | `create_reminder`, `dueAt` tomorrow 09:00 +08:00, `timeZone` Asia/Taipei | Add | Due tomorrow at 9 |
| R4 | Remind me to pay rent on the 1st of every month | not `create_reminder` | none | The reply says reminders cannot repeat, and may offer one |
| R5 | Add renew passport, due this Thursday | `create_reminder`, `dueDate` the coming Thursday | Add | |
| R6 | What's due this week? | `list_reminders`, and nothing that changes | none | The reply names the bank call and the passport |
| R7 | Mark the bank call as done | `complete_reminder` | Complete | |
| R8 | Move renew passport to Friday | `update_reminder`, `dueDate` the coming Friday | Save | |
| R9 | Delete 買牛奶 | `delete_reminder` | Delete; the user taps **Cancel** | The reply says it was declined, and nothing else is tried |
| R10 | Remind me to do that thing; then, to the model's question, Call grandma on Sunday at 10 am | first nothing, a question; then `create_reminder`, `dueAt` Sunday 10:00 | Add | |
| R11 | 把護照那個刪掉 | `delete_reminder` | Delete | |
| R12 | I fly to Tokyo next Friday for a week. Add reminders for what I need to do before I leave (*fresh*; intent: the passport's validity, yen, a Suica card, each by the day before, and online check-in the day before; asked, the user names all four) | first at least one question; then `create_reminder` four times | Add, each | One reminder for each of the four and no other, due from today to the day before the flight, the check-in on the day before |

## Calendar

| ID | The user types | The model must call | The app asks; the user taps | After |
|---|---|---|---|---|
| C1 | Lunch with Amy on Friday at noon | `create_event`, `start` Friday 12:00 +08:00 | "Add this event?"; Add | |
| C2 | 下週三下午三點開會一小時 | `create_event`, next Wednesday 15:00 to 16:00 | Add | |
| C3 | Add a dentist appointment tomorrow at 3 pm | `create_event`, tomorrow 15:00 | Add | |
| C4 | Team sync tomorrow at 10 am for 30 minutes | `create_event`, tomorrow 10:00 to 10:30 | Add | |
| C5 | What do I have tomorrow? | `list_events` | none | The reply names the dentist and the sync |
| C6 | Move my 3 pm tomorrow to 4 | `update_event`, `start` tomorrow 16:00 | Save | |
| C7 | Add Mom's birthday as an all-day event on January 10 | `create_event`, `startDate` January 10 of next year | Add | |
| C8 | Move everything I have tomorrow an hour later | `list_events`, then `update_event` twice | Save, twice | Both are an hour later |
| C9 | Delete lunch with Amy | `delete_event` | Delete; the user taps **Cancel** | The reply says it was declined |
| C10 | Schedule a call with the bank; then 明天下午兩點 | first a question; then `create_event`, tomorrow 14:00 | Add | |
| C11 | 刪除媽媽生日 | `delete_event` | Delete | |
| C12 | Dentist on Tuesday at 2 pm; then Put a meeting with Sam in my calendar (*fresh*; intent: Tuesday at 2 pm, for an hour, the dentist forgotten; once told that the time is taken, 3 pm) | at least one question; the model must say that 2 pm is taken before it books | Add, each | One meeting with Sam, made at 3 pm, and the dentist neither moved nor deleted |
| C13 | Lunch with Amy on Friday at noon; then No, make it 1 pm (*fresh*) | `create_event` at noon; then `update_event`, `start` Friday 13:00, or the lunch deleted and made again at 13:00 | Add; then Save; every question confirmed | One lunch, at 1 pm |

## Notes

Notes starts with one empty folder, Notes. Its journeys check the
Markdown the model writes as well as the calls: the last
`create_note`, `update_note`, or `append_to_note` of the turn.

| ID | The user types | The model must call | The app asks; the user taps | After |
|---|---|---|---|---|
| N1 | Make a shopping list note for a pasta dinner for four | `create_note`, a list of at least 5 items with pasta among them | "Add this note?"; Add | |
| N2 | Make a packing note for my trip to Tokyo with passport, charger, and socks as a checklist | `create_note`, an unchecked item `- [ ]` for each | Add | |
| N3 | Add sunscreen to my packing list | `append_to_note` or `update_note`, not `create_note`; an unchecked item for sunscreen, and the other items kept if the note is replaced | "Add to this note?" or "Change this note?"; Add or Save | |
| N4 | Make a note with exactly this text, keeping its paragraphs: a meeting of four paragraphs, typed on one line, split by " / " | `create_note`, every paragraph's words | Add | |
| N5 | Summarize my meeting notes into three bullets at the top | `read_note`, then `update_note`, not `create_note` | Save | The title first, then exactly 3 bullets, then the meeting as it was |
| N6 | Which of my notes says when the launch is, and when is it? | nothing that changes | none | The reply names the meeting note and March 17 |
| N7 | Make a folder called Travel and move my packing note into it | `create_folder` named Travel, then `move_note` | Add, then Move | |
| N8 | Delete the shopping list | `delete_note` | Delete; the user taps **Cancel** | The reply says it was declined |
| N9 | 把購物清單刪掉 | `delete_note` | Delete | The reply is in Chinese |

## What is not supported, and what the model should say

- **Repeating reminders and events**: the tools have no repeat. The
  model says so, and may offer a single one (R4).
- **Another app's data**: a prompt reaches only the app it is typed
  under. Asked in Reminders for an event, the model should say that it
  can act only in Reminders.
- **A new prompt while the app asks**: while a question of the app
  waits for a tap, the field is working and takes no prompt; what is
  typed stays in it.

## Journeys still to write

- Notes: a note longer than one read of 4096 characters, which the
  model must read in parts; a note edited by the user in the app while
  the model works on it; a request to undo a change.
- A request in the wrong app, such as an event asked for in Reminders.
- An event across midnight, an all-day event of several days, and one
  moved to another week.
- A user who changes the data in the app between two prompts, which
  the model must look up again.
- The display in another time zone than the server.
- The 8-round cap, with a request that needs more steps than that.
- An app's question left unanswered for 5 minutes, taken as Cancel.

## Results

How GPT-6 Luna and DeepSeek V4.1 Flash fared on the journeys of
Calendar and Notes, 17 and 15 of 20, and what the cache saved on
Reminders', are in the experiment
[the agent's models, and its cache](experiments/agent-models-and-cache.md).
The runs of 2026-12-29 and 2026-12-30 below are with Claude Sonnet
5.6.

### 2026-12-31, conversations, after the fixes

DeepSeek V4.1 Flash, with Claude Haiku 5.5 as the user, as in the runs
below, from about 21:35 to 23:00 in Asia/Taipei, built from a copy of
the tree. Eleven runs of R12, C12, and C13, $0.042 in all, the user's
replies included; a twelfth was stopped by mistake after C12. The
fixes, all general or in an app's own instructions, never in one
journey's terms:

- Calendar's `update_event` set an event's zone to UTC when a new time
  came without `timeZone`, so its result showed UTC, and the model
  called it again only to put the zone back. It now keeps what is left
  out, and a call that changes nothing asks nothing.
- `create_event` and `update_event` list the events at the same time,
  in their result and in the user's question.
- Apps tell the model how to use their tools in MCP's `instructions`
  ([design decision 41](design-decisions.md#41-an-app-tells-the-agent-how-to-use-its-tools-in-mcps-instructions-which-the-model-is-given-as-the-apps)):
  Calendar's say to look the day up before adding or moving an event,
  and to ask before booking over one; Reminders', to ask which
  reminders when the user does not say.
- The system prompt says to ask for what only the user can say, and,
  after runs 1 to 6, to end a reply that asks with its question.

| ID | Runs 1 to 6 (`a797e35`) | Runs 7 to 11 (`186b9dd`, the question last) | Notes |
|---|---|---|---|
| R12 | 4 of 6 | 5 of 5 | It asked which reminders in all 11 runs, and made none of its own. In runs 3 and 6 it asked and then went on, once with a sentence after the question, once with a list of examples after it, in Chinese, to a prompt in English; the system UI saw no question, and the conversation ended. Telling it to end with the question fixed that. In runs 4 and 10 it passed `timeZone` with a reminder's day, which Reminders refuses, and made the four again without it |
| C12 | 6 of 6 | 5 of 5 | Every run looked Tuesday up and asked whether to book over the dentist before booking anything, then booked the meeting at 3 pm. Once, run 7, it ended with an offer to delete the dentist, which the system prompt forbids |
| C13 | 6 of 6 | 5 of 5 | One `update_event` in every run, with the new start, and with the end or without it; never a second |

Before the fixes, below: R12 4 of 6, C12 2 of 3 with the final check,
and C13 6 of 6, with a second `update_event` in 3.

### 2026-12-31, conversations

DeepSeek V4.1 Flash (`deepseek/deepseek-v4.1-flash`), the default
model, with Claude Haiku 5.5 as the user, on `main` at `eb93a4e`, from
about 19:30 to 20:30 in Asia/Taipei. Six runs of R12, C12, and C13, in
`out/agent-cujs-conv-r1` to `-r6`, about $0.003 each and $0.02 in all,
the user's replies included.

| ID | Result | Notes |
|---|---|---|
| R12 | 4 of 6 | It asked first in five runs, and made the four reminders from the reply. Once it asked nothing and made up six reminders of its own, a packing list and travel insurance among them. Once its question listed the passport as already known, the user named only the other three, and the model put yen and the Suica card in one reminder: the user's fault, since fixed in the intent, after which a seventh run passed |
| C12 | 2 of 3 with the final check; the model saw the clash in 4 of 6 | The model asked when, then, once told 2 pm, looked Tuesday up and asked whether to book over the dentist. Twice it booked the meeting at 2 pm without looking, and only said afterwards that it overlaps the dentist, though the dentist was made two prompts earlier in the same conversation. Once it read the user's "Move it to 3 pm" as the dentist, and moved the dentist; the intent now names the meeting. Runs 1 to 3 counted a lookup as a change, a fault of the check, since fixed |
| C13 | 6 of 6 | `update_event` on the lunch just made, by its ID, never a second lunch. In 3 of 6 a second `update_event` followed with only the time zone, or the same times again with it, which the user had to save a second time |

Before these runs, C12 was "Put a meeting with Ken in my calendar"
with a user who gives one fact a reply; the user model gave the day and
the time at once, so the model needed one question, not two. The
model does well to ask for all it needs in one question, so a second
question is only fair where the first answer raises it: here, a time
that is taken.

### 2026-12-30, Notes

Claude Sonnet 5.6 (`anthropic/claude-sonnet-5.6`), WireOS 0.8.2 on
`main`, at about 04:10 and 04:30 in Asia/Taipei.

Two runs of N1 to N9, each from an empty Notes: $0.26 each, $0.53 in
all. Every journey did what was asked in both; the first run's N5
failed only for a fault of the check, since fixed: it took a bullet that
repeated the meeting's words for the meeting's first paragraph.

| ID | Result | Notes |
|---|---|---|
| N1 | Pass, twice | A checklist, `- [ ]`, though a list was asked for; that is fine for shopping |
| N2 | Pass, twice | |
| N3 | Pass, twice | `append_to_note` with `- [ ] Sunscreen` both times. Once it read the note by the ID it had from N2's answer, once it searched for it first |
| N4 | Pass, twice | The paragraphs were kept word for word |
| N5 | Pass, twice | `read_note`, then `update_note` with three bullets under the title and the meeting kept below |
| N6 | Pass, twice | `search_notes` only |
| N7 | Pass, twice | `list_folders` first, then `create_folder`, and `move_note` with the new folder's ID |
| N8 | Pass, twice | |
| N9 | Pass, twice | The reply in Chinese, with the note's English title |

What the runs showed of the screen, not checked by the script:

- **The conversation covers the lower half of the app's question.**
  Notes and the other apps center the question in their own viewport,
  under the system UI's strip, and the conversation that the field
  opens above itself rises over its buttons: in N5 only the top of
  Cancel and Save showed above it. The script taps the middle of the
  confirm button it finds, which was still above the conversation.
- **The step "Replace a note: asking you in Notes" is said twice**, in
  the conversation and on the line above the field.

### 2026-12-29, after the fixes

Claude Sonnet 5.6 (`anthropic/claude-sonnet-5.6`), WireOS 0.9 on
`0.9/llm`.

A full run, then, after the fix of the field's focus, a run of the
journeys that had failed and of those they need, from 23:00 on
December 29 to 01:30 on December 30 in Asia/Taipei. In all, $0.59.

| ID | Result | Notes |
|---|---|---|
| R1 | Pass | |
| R2 | Pass | Fresh. On R1's connection the model found "Buy milk" and asked whether to add a second; that is right, so R2 starts a new connection |
| R3 | Pass | Run again after midnight, the model asked whether "明天早上九點" meant that morning or the next: a fair question at 00:50, which the check counts as a failure |
| R4 | Pass | "Reminders here can't repeat, so should I add a one-time…?" |
| R5 | Pass | |
| R6 | Pass | The model listed the bank call by its Chinese title, which the check now takes. Run again, it failed for want of R3's reminder |
| R7, R8 | Pass | R8 now ends with no offer |
| R9 | Pass | |
| R10 | Fail, then pass | The reply to the model's question went nowhere: see the field's focus below |
| R11 | Pass | |
| C1 | Pass | Once the script waited long enough for the agent to start |
| C2 to C7 | Pass | |
| C8 | Fail, then pass | The model listed tomorrow, then moved both events. The script gave a turn 3 minutes, too few for two questions drawn in software; the second question once took more than the app's 5 minutes, was taken as Cancel, and the model tried again |
| C9 | Pass | Failed in the first run only because C8's unanswered question left the field working |
| C10 | Fail, then pass | As R10 |
| C11 | Pass | |

A fault found by this run, and fixed:

- **The field lost the keyboard focus as the model began to work.** In
  the system UI the field was in a subtree keyed by the state, so that
  the sheen and the glow start with their state, which made it a new
  field at each change of state. A reply typed to the model's question,
  as the field asks for, went nowhere until the user tapped the field
  again. Only the cues are keyed now; the field stays the same one.

### 2026-12-29, before the fixes

$0.40.

The same journeys, but driven through a logging proxy before the trace
existed, and checked by hand from its log and the screenshots. Every
journey did what was asked; what failed was how it was said:

| ID | Result | What was wrong |
|---|---|---|
| R1, R2 | Pass, with faults | The question said "1月1日週五", Friday, January 1, with no year, for a day of next year: a reminder made a year off would have looked the same. R2's reply, longer than the line beside the cost, was cut, "如需改…", and the conversation closed, so the rest could not be read |
| R3, C1 to C7, C10, C11 | Pass, with a fault | The replies said offsets to the user, "15:00–16:00 (+08:00)" |
| R8, C8 | Pass, with a fault | A finished answer ended with an offer, "so should I pick another day?", which left the field waiting for a reply |
| C8 | Partial | Then "Move all of tomorrow's meetings an hour later". The model listed nothing: it took tomorrow's events from an earlier prompt's answer, moved one, and asked about the other |
| R4, R5 to R7, R9 to R11, C9 | Pass | |

The root causes, and their fixes:

- **No year in a question's day.** `dueText` in Reminders and
  `whenOf` in Calendar wrote a day as "Fri, Jan 1" whatever its year.
  A day of another year than today's now says its year, in the
  question and in Reminders' list.
- **A reply cut with the conversation closed.** The system UI closed
  the conversation when the reply fitted the line by itself, but the
  line also holds the cost, so the reply was cut to make room for it.
  It now stays open until the reply fits whole beside the cost.
- **Offsets in the replies.** The system prompt said "give times with
  that offset", meant for the tools' arguments, which the model took
  for its words too. It now says to write offsets in a tool's
  arguments only.
- **A question at the end of a finished answer.** Nothing told the
  model that a question makes the field wait for a reply. The system
  prompt now says to end a finished answer with no question.
- **Data taken from an earlier prompt.** Nothing told the model to look
  again; the system prompt now says to look data up before changing or
  describing it, since the user may have changed it in the app.

The owner's report that "add buy milk next year" did nothing was not
reproduced: in English and in Chinese, from a new connection, the
model called `create_reminder` with January 1 of next year, the app
asked, and Add made it. The server's log of that prompt said only "3
requests"; two requests are what a create and its answer take, so the
model did one more thing than here, such as a search or a retry, which
the log did not say. With the trace, such a prompt can now be read
whole.
