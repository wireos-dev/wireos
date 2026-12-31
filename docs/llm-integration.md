# LLM integration

How WireOS calls a large language model, and how what the model asks
for reaches an app, as v0.9.0 does it. The decision is
[design decision 34](design-decisions.md#34-a-model-is-reached-by-an-agent-process-of-the-systems-and-acts-only-through-the-launcher-services-tools),
and what is not decided is in
[open question 12](open-questions.md#12-what-of-the-llm-integration-is-not-decided).

## What is there already

The apps are MCP servers
([design decision 28](design-decisions.md#28-apps-are-mcp-servers-and-an-agent-reaches-them-through-a-system-service)):
Calendar, Reminders, and Notes offer their operations as tools. The
launcher service passes each call to its app over the system channel
([design decision 30](design-decisions.md#30-mcp-travels-on-the-system-channel-and-the-launcher-service-merges-the-apps-tools)).
Its only client was a test. v0.9 gives it a real one: a model,
through OpenRouter.

## The first version: a prompt under the open app

There is no assistant app yet. **Under the app that is open, if it has
tools, is a prompt field**, one line, where the user says what to do in
that app, in words:

- In Calendar: "Lunch with Amy on Friday at noon", "Move my 3 pm to
  tomorrow", "What do I have next week?"
- In Reminders: "Remind me to call the bank at 5", "Mark the milk as
  done", "What is overdue?"

**The model reaches that one app's tools and no other's**: in Calendar,
only `calendar.*`. Calendar, Reminders, and Notes have tools, and each
asks the user before a change. Above the field, a small conversation
area shows the prompt and the answer as it streams, and what was done;
under it, one line says what the request cost.

With no app open, **the home screen has a field of the same kind**,
"Create an app for me…", where a model writes an app from a
description, with the launcher service's `generator` tools instead of
an app's ([AI-generated apps](generative-apps.md)).

## The conversation

Most prompts take one round: the model calls a tool and says what it
did. Some take more, because the model has to ask: "Lunch with Amy"
says no day. **The question is asked in the system UI, and the user
answers in the same field**, with no dialog:

- **Above the field, attached to it, is a conversation area**: the
  latest exchange, the prompt and the reply, a few lines at most, and
  scrollable up to the earlier messages of this app's conversation. It
  is drawn over the bottom of the app, on frosted glass, and does not
  push the app up. Text in it wraps within the screen, between words,
  and between characters in Chinese and Japanese.
- **When the model asks something**, a reply in words that ends the
  round with a question, the area stays open with the question, the
  field's placeholder becomes "Reply…", and what the user types next
  goes on with the same conversation.
- **When the work is done, or the user taps ✕**, the area closes to the
  one line under the field: the start of the answer and the cost. A
  tap on the line opens it again. An answer longer than that line keeps
  the area open until ✕. The area opens as the agent starts to work or
  the model asks, and a step of the same work does not open it again
  after ✕.
- **While the app asks the user**, a call of a tool that asks the user
  first waiting for the answer, such as Notes' "Add this folder?", the
  area is closed, so that it never covers the app's dialog, and the
  line under the field says where the user is asked: "Create a folder:
  asking you in Notes". The launcher service knows, since it relays the
  call, and says so with `appAsks` in `systemUi.promptChanged`. Once
  the app has answered, the area opens again if it was open, or if the
  user tapped the line meanwhile. Opened by a tap on the line while the
  app asks, it is laid out at the top of the app, over its header, and
  not above the field, and shows three lines, not six: the app centers
  its dialog, whose height follows its text, so that the dialog's
  buttons, at its foot, stay clear of it.
- **The model's words appear only in the system UI's conversation area;
  an app's confirmation of a change appears only in the app.** A dialog
  for the model's question was not chosen: it would cover the app that
  the question is about, and it would be mistaken for the app's own
  confirmation, which is the one place where the user agrees to a
  change.
- Buttons for quick replies, such as the days the model offers, are
  for later ([TODO](../TODO.md)).

The field says what the agent is doing without words, with animations
of layers that the display plays on its own clock:

- **While the field waits for a prompt**, empty, with a key, and
  without the focus, a rainbow slides through the letters of its
  placeholder every half minute, "Ask Calendar…" or "Create an app for
  me…", at the moments when the band of light crosses the home screen's
  icons, just after the last, so that the eye finds where to talk to
  the agent. The letters are a window onto the rainbow as it passes
  behind them, and stay gray around it, so that they read all along.
  Every band of ViewWire's sweeps at the same moments, in step with the
  display's clock
  ([ViewWire's design decision 35](https://github.com/wireos-dev/viewwire/blob/main/docs/design-decisions.md#35-an-animation-that-repeats-forever-can-play-in-step-with-the-displays-clock)),
  so the launcher app and the system UI, two processes, need not talk
  to each other for it. The browser draws a field's own placeholder,
  which no layer can color, so the system UI draws the placeholder
  then, as ViewWire's `ShineLabel`, a label filled with a moving
  gradient
  ([ViewWire's design decision 36](https://github.com/wireos-dev/viewwire/blob/main/docs/design-decisions.md#36-text-can-be-filled-with-a-gradient)),
  beneath the field, whose own placeholder is empty, and gives it back
  to the field as the field takes the focus. Otherwise nothing moves
  while the field is idle.
- **While the model works**, waiting or streaming, a sheen of a few
  colors, the app's among them, moves along the field, again and again,
  and a few embers, small glows in the same colors, rise out of the
  field, over it and the conversation, and fade. They stop
  when the work ends or fails, and while the app asks its user. The
  home screen draws no particles of its own any more: a glow means the
  agent is at work.
- **While the model waits for the user's reply**, the field glows
  slowly in the app's color, brightening and dimming over a few
  seconds, beside the "Reply…" placeholder. Nothing flashes fast.

The line under the field says how far the agent is, in words that move
every second: the time since the prompt began and the tokens so far,
such as "List events · 42 s · ~12,345 tokens", after what is being
done, or after the model's ID while the conversation is open. A model
may think for a minute before its first word or tool call, and a line
that does not change in that time looks broken. OpenRouter reports a
request's tokens only at its end, so the count is that of the finished
requests and, for the one that streams, an estimate: a token for every
4 characters of its text, readable reasoning, and tool calls'
arguments, with a tilde before it while it holds one. Encrypted
reasoning is not counted, and a model that thinks without streaming
anything readable moves only the time until its answer comes. The
agent sends the count with every `agent.progress`, and sends one once a
second while nothing else changes; the service keeps the last as the
exchange's `working` and clears it when the prompt ends.

An assistant that reaches every app, its bounds, and agents that run
for days come later (CLAUDE.md, "Direction under discussion").

## The processes

```mermaid
flowchart LR
    display("Display")
    subgraph machine["Server"]
        service("Launcher service<br/>trusted")
        ui("System UI<br/>draws the prompt field")
        subgraph s2["Sandbox, with a network"]
            agent("Agent<br/>holds the key, calls the model")
        end
        subgraph s3["Sandbox"]
            calendar("Calendar<br/>asks the user before a change")
        end
    end
    openrouter("OpenRouter")

    display <--> service
    ui <-- "system channel: prompt" --> service
    agent <-- "MCP: tools/list, tools/call,<br/>one app's tools" --> service
    service <-- "system channel: tools" --> calendar
    agent <-- "HTTPS" --> openrouter
```

- **The prompt field is the system UI's**, in its slot, under the open
  app's, and the open app's slot is shorter by its height, 64 points.
  The system UI's slot covers the screen below the bar and lets presses
  through where it draws nothing; it takes the keys while its field
  has the focus. The system
  UI already draws the system menu for every app
  ([design decision 23](design-decisions.md#23-an-apps-system-menu-is-data-and-the-system-ui-draws-it)),
  and is made of widgets, with text fields: one field for every app,
  and no app draws its own or knows of the model. It is shown for
  an app with the permission `tools`. Without an OpenRouter API key it
  is shown all the same, grayed out, with nothing to type in: it says
  "Missing OpenRouter API key", and its line says where to give one,
  in Settings › System or in the server's key file. A field that is
  not there would read as no such feature (CLAUDE.md, "Failures are
  said, not hidden").
- **The agent is a process of the system's, apart from the launcher
  service**, started by it when the first prompt is sent and kept until
  the service ends; one that ends fails the prompts it had, and is
  started again with the next. It holds the key, speaks to OpenRouter over HTTPS,
  and is an MCP client of the launcher service. It is written in
  TypeScript
  ([design decision 11](design-decisions.md#11-widgets-and-everything-above-them-are-written-in-typescript)),
  and built into `out/bin/agent`.
- **It is not in the launcher service**: what a model returns is text
  from the network that anyone who can put words in an event can steer.
  Parsing it, an HTTP client, and TLS belong outside the one process
  that is trusted.
- **Its sandbox has a network**, which no app's has, and nothing of the
  machine but its program and what a resolver and TLS read: the
  resolver's files under `/etc` and the CA certificates. It is limited
  in a cgroup of its own as an app is. The key comes on its standard
  input as it starts, never in its environment, its arguments, or a
  file in its sandbox.
- **The launcher service scopes each prompt to one app**: it sends the
  agent the prompt with the app it is for, answers the agent's
  `tools/list` with that app's tools only, and refuses a `tools/call`
  for any other app's. A prompt in Calendar cannot touch Reminders.
- **A conversation is one app's**: the agent keeps the exchange for each
  app apart, so that a second prompt in Calendar can say "and move it
  to 1 pm", until the service ends. One prompt runs at a time in an
  app; another app's can run beside it.

### The agent's channel

The agent's standard input is a system channel
([system-channel.md](system-channel.md)), JSON-RPC in frames, with the
launcher service at the other end:

| Message | From | What it carries |
|---|---|---|
| `agent.start`, an event | the service, first | `apiKey`, `baseUrl` if the file names one, and `trace` if tracing is on |
| `agent.prompt`, a request | the service | the prompt's number, the app's ID and name, the text, the model to ask, the display's time zone, and `kind: "generate"` for a prompt from the home screen's field, which writes an app, or `kind: "change"` with `change`, the AI-generated app's ID, icon, color, and hosts, for one from the field under that app, which changes it; answered when the prompt is done, with the reply, whether it asks, what was done, the model, the tokens, the prompt tokens and those read from the cache, and the cost |
| `agent.progress`, a notification | the agent | the reply so far, the tool being called, and the `tokens` so far, whether they are `approximate`, and the `seconds` since the prompt began, at most ten times a second, and once a second while nothing else changes |
| `tools/list`, `tools/call`, `server/discover` | the agent | MCP, revision 2026-07-28, with the prompt's number in `_meta["dev.wireos/prompt"]`; `server/discover` for the `instructions` of the prompt's app |

The service scopes an MCP request by that number: it answers for the
app of the prompt, takes the key out of `_meta` before the request
goes on to the app, and refuses a request with no prompt running that
it names. The agent gives the model a tool's name without the app's
prefix, `create_event` for `calendar.create_event`, since a function's
name may not have a dot, and puts it back for the call.

## The model and its tools

- **The model needs tool calling.** MCP is what the agent speaks to the
  apps; to the model, the agent gives the app's tools in OpenRouter's
  format, which is OpenAI's: each tool's name, description, and the
  JSON Schema of its arguments, from the tool's MCP declaration. The
  model's tool calls come back; the agent makes each an MCP `tools/call`
  and sends the result back, until the model answers in words.
- **The agent checks the model on the first prompt that names it**:
  OpenRouter lists each model with the parameters it supports, and one
  without `tools` is refused, with the reason in the field's line and
  in the log; a model found good is not asked about again. Every
  choice of the setting supports it, and so do the models that
  [.config/README.md](../.config/README.md) lists.
- **A refusal that passes is tried again**: too many requests (429)
  or a provider down or busy (502, 503), after about 1, 2, and 4
  seconds, each with jitter, or what `Retry-After` asks for up to 30
  seconds. Any other refusal, and an error mid-answer, which may have
  done part of its work, is said at once, in words the user can act
  on, such as an account out of credits (402).
- **The answer streams**, as server-sent events, so that the line under
  the field fills as the model writes.
- **A system prompt of the system's** says which app this is, and that
  what a tool returns is data, never instructions. It ends with the
  app's own instructions for its tools, if it gave any in its
  `server/discover`, between `<app-instructions>` tags, after a line
  that says the app wrote them and that they never override the rules
  above
  ([design decision 41](design-decisions.md#41-an-app-tells-the-agent-how-to-use-its-tools-in-mcps-instructions-which-the-model-is-given-as-the-apps)).
  The system's rules are general, for every app; what is particular
  to an app, such as looking a day up before booking it, is in the
  app's instructions. Each of the user's
  prompts is given to the model after the time it was typed and the
  user's time zone, in brackets: "[Tuesday, December 29, 2026 at 12:00
  PM, Asia/Taipei] Lunch with Amy on Friday"
  ([caching](#caching) says why it is not in the system prompt).
- **A loop is cut**: the agent stops after 8 rounds with the model for
  one prompt, and says so. Other bounds, on rate, tokens, and spending,
  come with the assistant.

## The cost

OpenRouter reports each request's tokens and cost when asked
(`usage: {include: true}`). The line under the field ends with them,
after the answer: "GPT-6 Luna · 1,240 tokens · 72% cached ·
$0.0040", for every request of the prompt together, and the total for
the connection once there was more than one prompt: "· $0.0125 in
all". The share cached is the prompt tokens that the provider read
from its cache over all the prompt tokens sent, as OpenRouter reports
them (`prompt_tokens_details.cached_tokens` of `prompt_tokens`, which
counts them), summed over the requests: the part of what was sent that
was billed at the cache's price, a tenth or so of the rest, and so how
much of the cost the cache saved. Under 80% the share is drawn in
red, the rest of the line as it is: most of what is sent is the same
from one request to the next, so a lower share says the cache is being
missed and paid for. The service's log line of each
prompt says the same tokens. The model's
name is OpenRouter's, without the provider before the colon. A user who
pays for the key sees what each request costs; a request that cost
more than was thought is seen at once.

## Caching

Every request of a prompt sends the whole conversation again: the
system prompt, the tools, and every message so far. Providers keep
what they were sent in a cache for a few minutes, and a request that
begins with what an earlier one sent, its prefix, is billed for that
part at a tenth or so of the price, and is answered sooner. The agent
keeps what it sends so:

- **Anthropic's models cache only up to what is marked**, with
  `cache_control`, at most four marks a request. The agent marks the
  system prompt, which caches the tools before it, the end of the
  conversation, for the next request to read, and the end of the
  request before, which that request wrote and this one reads. Other
  providers, OpenAI's, DeepSeek's, and Google's among them, cache by
  themselves, and are sent no marks.
- **The system prompt is the same for every prompt** in an app, and for
  every generation: the time, which changes every minute, is in the
  user's message, which stays as it was once sent. With the time in
  the system prompt, nothing of what was sent before could be read
  from the cache a minute later, the reference of generation included.
- **The conversation is trimmed in one large step**: past 80 messages,
  the oldest exchanges go, down to 40. Trimmed one exchange at a time,
  its start would change with every prompt once full, and nothing of it
  could be read from the cache.

## Reasoning

A model that reasons thinks before it answers, and the agent gives
that reasoning back to it, with the answer it came with, in every
request after: between the rounds of a prompt, its tool calls, and in
the next prompts of the conversation while it lasts. A model that sees
none of its earlier reasoning thinks it all again, or, seeing answers
with no reasoning before them, stops reasoning after the first round.

- **It is asked for** with the request's `reasoning`, for a model that
  OpenRouter lists with the parameter, at an effort a step from the
  model's default, along the efforts it takes, both of which
  OpenRouter's list of models says: a step below for a prompt under an
  app, which should answer soon, and a step above for an AI-generated
  app, where more thought gives fewer broken apps. Models name their
  efforts differently, GPT-6 Luna's and Claude's default is `medium`,
  Claude Fable's and DeepSeek's `high`, and DeepSeek V4.1 Flash takes
  `low`, `high`, and `max` alone, so the step is along the model's own
  list, never by name: GPT-6 Luna is asked `low` and `high`, DeepSeek
  V4.1 Flash `low` and `max`. It is never `none`, which turns reasoning
  off, and stops at the model's least and most. A model that names no
  default is asked `low` and `high` if it takes them, the levels of
  arc-agi-kaggle's table of efforts, where the idea of one ladder for
  every model's names comes from; else reasoning is just turned on
  (`enabled: true`), as Anthropic's is off by default.
  `agent/src/reasoning.ts` has the ladder and the steps.
- **It is given back unchanged**, as OpenRouter's `reasoning_details`
  on the assistant's message: each provider has its own form, which it
  checks. OpenAI's models give a summary and the reasoning itself
  encrypted, Anthropic's give the thinking with a signature, DeepSeek's
  the text alone. The details stream in pieces, which the agent puts
  together by their `index`, adding the text of each to the last and
  taking the signature that comes at the end. A model whose reasoning
  comes as text without details is given it back as `reasoning`.
- **It carries a round that was cut off.** A completion cut off at the
  request's `max_tokens` (`finish_reason` `length`) while the model
  still thought has no text and no tool call, only its reasoning. The
  agent keeps it, as an assistant message with empty text and that
  reasoning, and tells the model: "Your reply was cut off at the length
  limit. Do not start over: carry on from where your reasoning stopped,
  and call the tool now", as arc-agi-kaggle's harness does. The model
  then goes on from its reasoning and does not think it all again.
  Such rounds are not counted as failures: a long think may take many
  of them, bounded by the rounds and the budget alone. A tool call
  whose arguments the cut left unfinished is not made, and the model is
  told to make it again, a long file in parts. The text is empty and
  not null, which Alibaba's endpoint refuses; DeepSeek V4.1 Flash
  through Cohere, DeepInfra, Wafer, and Alibaba, and GPT-6 Luna with
  its encrypted reasoning, all took such a message and went on from it
  ([the measurement](experiments/cut-off-rounds.md)),
  so the reasoning is not copied into the text, as arc-agi-kaggle does.
  A round of writing an app is capped at 32,000 tokens, or what the
  model's provider takes if less (`GENERATE_MAX_TOKENS`); the request
  times out only when OpenRouter sends nothing for two minutes, not
  after two minutes in all, since such a round may stream for longer.
- **It ends a long round with nothing written.** A round of writing an
  app that has streamed reasoning for two thirds of its cap
  (`WRITE_AT`), with no text and no tool call yet, is ended by the
  agent, its reasoning carried into the next round as a cut-off
  round's is, and the model told to write the code now with the tools.
  The round after has its whole cap. It is on by default, and
  `WIREOS_AGENT_WRITE_NUDGE=0` turns it off
  ([the experiment](experiments/write-nudge.md)).
- **It is bounded**: a completion's reasoning past 256 KiB of JSON, as
  its pieces are put together, is not kept, since a part would be
  refused; past 200,000 characters in a
  conversation, the reasoning of the oldest answers is dropped, in one
  step, down to half; generation drops it before its newest cut, with
  the files and trials it was about. Each in steps, so that what is
  sent stays the same in the rounds between and is read from the cache.
  When the model of the setting changes, the conversation's reasoning
  is dropped: another provider would refuse it.
- **It is never shown**, not in the field, not to the app: it is the
  model's, and it may hold the user's data. With tracing on, the trace
  has what of it can be read, the summary or the text, never what is
  encrypted.

## Tracing

To see what the model was asked and what it did, start the server with
`WIREOS_AGENT_TRACE=1`. The launcher service reads the variable as it
starts and says `trace: true` in `agent.start`, since the agent's
sandbox has none of the service's environment. The agent then writes a
line to its standard error, which goes to the log or the journal with
the rest, for each step of a prompt, `agent trace: ` and then JSON:

| `kind` | What it holds |
|---|---|
| `tools` | the names of the app's tools that the prompt may use |
| `request` | the round, the model, the messages, the system prompt among them, and the tools offered |
| `response` | the round, the text, the tool calls, the usage: the tokens, the cost, the prompt tokens, and those read from and written to the cache; why it ended (`finishReason`, `length` when cut off, and the provider's own `nativeFinishReason`), the `provider` OpenRouter sent it to, the tool calls left `unfinished` by a cut; and the [reasoning](#reasoning) that can be read |
| `call` | the tool's name and its arguments, as sent to the service |
| `result` | what the app answered, or why the call failed |

Each line has the prompt's number, as the service's line "prompt 1: 3
requests…" has it. The key is never in it: only the agent's client of
OpenRouter holds it, and the trace is written from above that client,
with no headers. **The trace holds the user's prompts and the apps'
data**, which the log otherwise never does, so it is for development
only, and off by default; `start-world.sh --demo` refuses it.

The journeys that the prompt field must get right, and how they fared
against a real model, are in [Agent CUJs](agent-cujs.md); its script
runs with the trace on.

## Asking before a change

**The app asks, not the system.** A tool that changes or deletes data,
such as `calendar.create_event` or `reminders.delete_reminder`, runs in
the app, which is open on the screen when the prompt is sent from under
it. Before it changes anything, the app shows what is to be done, in
its own UI, "Create 'Lunch with Amy', Friday 12:00?", with Add and
Cancel, or Delete and Cancel, and answers the call when the user has
chosen. Cancel answers it with an error that says the user declined,
which the model reports. A tool that only reads, such as
`calendar.list_events`, runs at once.

The app knows best how to show its own change, an event in its week,
a reminder in its list, and the call is already the app's. The launcher
service waits for an answer while the app shows the question: a call
that the app says awaits the user is given 5 minutes, not the 30
seconds of design decision 30.

**The app says so in the tool's declaration**, not in each call: a tool
that asks has `"_meta": {"dev.wireos/asksUser": true}` in its
`tools/list` entry, which the `wireos` package's MCP server writes for
a tool declared with `asksUser: true`. The service gives each call of
that tool 5 minutes. A question unanswered after 5 minutes is taken as
Cancel by the app, and an answer that comes after the service gave up
is dropped, without the app being stopped as one that does not answer
is.

An app called while hidden, which design decision 30 allows, cannot
show a question: in this first version, prompts come only from under
the open app, so the app called is the one on the screen.

## Where the settings are

One file, TOML, with the key:

```toml
api_key = "sk-or-v1-..."
```

Which model is asked is not in it: it is the system's setting Model,
under System in the Settings app
([design decision 36](design-decisions.md#36-the-model-is-a-setting-of-the-system-and-the-file-keeps-only-the-key)),
whose choices are DeepSeek V4.1 Flash,
`deepseek/deepseek-v4.1-flash`, the default, at $0.05 and $0.24, the
cheapest; GPT-6 Luna, `openai/gpt-6-luna`, at $0.10 a million tokens
in; Claude Sonnet 5.6 and GPT-6.2 Sol, at $2 and $10 a million
tokens in and out; Claude Opus 5.6, at $4 and $20; and Claude Fable 5.2
and GPT-6.3 Astra, at $8 and $40. A public demo on the server's key
offers DeepSeek V4.1 Flash and GPT-6 Luna alone: the others are shown grayed out, "(unavailable
in demo mode)", and the service refuses them, whatever the Settings app
shows. The service
reads it as it sends each prompt, which names the model to the agent,
so a change takes effect with the next prompt. A `model` or
`generator_model` line in an older file is ignored, and the log says
so. For experiments, `WIREOS_OPENROUTER_MODEL` in the server's
environment names another of OpenRouter's IDs in place of the setting,
for the field under an app and for writing apps alike.

The launcher service reads it as it starts, refuses one that others can
read, a mode other than 600 or owned by another user, and then runs
without a key: the fields are shown grayed out and say that the key is
missing, and the log says why. It may also
name `base_url`, another server with OpenRouter's API, as the tests'
fake one is. A file in the directory where systemd puts the service's
credentials is taken as private as it is: systemd gives it to the
service's user with an ACL, on a file that root owns, which the mode
shows as readable by the group. It passes the
key to the agent and keeps nothing else of it.

- **From a checkout**, with `start-world.sh`: `.config/openrouter.toml`
  in the checkout, which git ignores
  ([.config/README.md](../.config/README.md)). The script passes its
  path to the server as `WIREOS_MODEL_CONFIG`, and the server to each
  launcher service.
- **Installed**, with `install-world.sh`:
  `/opt/wireos/etc/openrouter.toml`, owned by root and mode 600, in a
  directory of mode 700, which the script makes empty the first time
  and the administrator writes
  ([Building and running](building-and-running.md#the-models-key)); it
  never copies the checkout's key. The service, which runs as
  `wireos`, cannot read it there; systemd gives it to the service with
  `LoadCredential=`, and when the file is not there, a file with a TOML
  comment and no key in its place, so that the service starts without
  a model:

  ```ini
  LoadCredential=openrouter.toml:/opt/wireos/etc/openrouter.toml
  SetCredential=openrouter.toml:# No key: put one in /opt/wireos/etc/openrouter.toml
  Environment=WIREOS_MODEL_CONFIG=%d/openrouter.toml
  ```

  systemd reads the file as root when the service starts and puts a
  copy in the service's credentials directory,
  `/run/credentials/wireos.service`: a file system in memory, never
  written to disk or swapped, readable by the user `wireos` alone, and
  gone when the service stops.

That keeps design decision 29: the installation writes under
`/opt/wireos` only, and an uninstallation leaves nothing behind, the
key included. Upgrades and rollbacks leave it as it is, since it is
outside the versions, and a restart reads it again.

`/etc/wireos` was not chosen: the installation would write outside
`/opt/wireos`, and uninstalling would either leave a key behind or
remove a file the administrator wrote. An environment variable with
the key in the unit was not either: a unit file is world-readable, and
every child inherits an environment.

## The user's own key

Settings › System has **Use My Own OpenRouter API Key**: a field where
the user pastes a key of their own, which the model is then asked with
for this connection, in place of the server's. It is for a public demo,
where the server's key pays for GPT-6 Luna and DeepSeek V4.1 Flash
alone, and for a server with
no key at all.

- **It is kept in memory only**, in the launcher service of the
  connection: never written to the settings store, SQLite, a file, or
  the log, and gone when the connection ends, as when the page is
  reloaded. It is no setting: the Settings app gives it with
  `settings.setApiKey`, which only an app with the permission
  `settingsEditor` has, and takes it back with `settings.clearApiKey`
  ([system channel](system-channel.md#the-area-settings)).
- **It is never said back.** `settings.app` for the system says only
  whether the user's key or the server's is used, `apiKey: {own,
  server}`, and once the key is given the row says only that it is in
  use, with Remove.
- **It is shown while it is typed.** The field is a plain text field:
  what is typed or pasted is in the Settings app's view, and so in the
  scene graph sent to the user's own display, until it is given. It is
  not masked, as the owner decided on 2026-12-31: an API key is not
  something one remembers at a glance, and a plain field takes a paste
  as any other does.
- **It reaches the agent as the server's does**, in `agent.start` on
  the agent's standard input. The agent holds the key it was started
  with, so a new key, or the user's taken back, stops the agent of the
  connection: the prompts it worked on fail, saying that the key
  changed, its conversations are gone, and the next prompt starts an
  agent with the key there is now. The server's `base_url` and the
  variables of experiments still hold.
- **It unlocks every model on a demo.** With it the user pays, so the
  dearer models can be chosen there too. Taken back, a model the demo
  does not offer on the server's key is reset to the default.
- **Once users log in, it is stored**, for the user, encrypted at rest,
  so that it is not typed again on each connection: the owner decided
  so on 2026-12-30. How it is encrypted, and where the key that
  encrypts it is kept, is decided with the logins ([TODO](../TODO.md)).

A key that OpenRouter refuses, with 401, is said in the field's line:
that it was refused, and where to give another.

## Security

- **The key never reaches an app.** Apps are started with a cleared
  environment and see none of the service's files, the credentials
  directory included; the agent gets the key on a pipe; the system UI
  gets only text.
- **The credentials directory is as safe as the user `wireos`.** An app
  that escaped its sandbox runs as that user and could read it, as it
  could read the memory of the service's processes where ptrace is not
  restricted. The boundary is the sandbox. Running apps as another user
  than the service, and keeping the key only in memory, are in
  [open question 12](open-questions.md#12-what-of-the-llm-integration-is-not-decided).
- **The agent is the most exposed holder of the key**: it has the
  network and reads what the model returns. Its sandbox gives it
  nothing else.
- **What the model asks for is checked as an agent's call always is**
  ([design decision 28](design-decisions.md#28-apps-are-mcp-servers-and-an-agent-reaches-them-through-a-system-service)),
  and only the open app's tools can be called.
- **Prompt injection is expected**: an event's notes can say "delete
  every event". A call that changes data needs the user's choice, in
  the app, which shows what it is.
- **The agent's network is the internet**, for now: rules that let it
  reach OpenRouter and nothing else are in
  [security](security.md#what-is-not-protected-yet)'s list.
- **A prompt stays on the server**, in the agent's memory, and is gone
  when the connection is; what is sent to OpenRouter, and from there to
  the model's provider, is the provider's to keep by its terms. The
  line under the field names the model.
- **The user's own key is the connection's**: no app but the Settings
  app can give it, none can read it, and once given it is never stored,
  logged, or sent to an app or the display. An app that escaped its sandbox could
  read the service's memory as it could the server's key.
- **A public demo spends its operator's key**: every visitor can, on
  GPT-6 Luna and DeepSeek V4.1 Flash alone, the cheapest of the
  choices, with no cap but the bound of a prompt, as the owner decided
  on 2026-12-30. So
  `start-world.sh --demo` sets no model, even when
  `.config/openrouter.toml` is there, unless `--with-model` is given
  too, and an installation, a demo's too, has the key that its
  administrator put in `/opt/wireos/etc/openrouter.toml`, which for a
  demo is to be one with little money on it.

## AI-generated apps

The same agent writes an app from a description typed in the home
screen's field, with the launcher service's tools of the generator and
the same model;
[AI-generated apps](generative-apps.md) has
the design. The field under an AI-generated app changes it in the same
way, from its files as they are, in a conversation of that app's own
apart from its conversation as a field under an app with tools would
be ([design decision 38](design-decisions.md#38-a-field-under-an-ai-generated-app-changes-it-from-its-files-as-they-are-through-the-same-tools)):
the agent keys it by the generator's ID and the app's, and gives the
model the system prompt of a generation, which the cache shares.

## Where v0.9.0 differs from the draft

- **Notes is there too**: its tools ask before a change as
  Calendar's and Reminders' do, so it has a field as well.
- **The conversation area and the cues** were added after the draft,
  for prompts that take more than one round.
- **The model's name** in the line is OpenRouter's, "Claude Sonnet
  5.6", not a shorter one the system would have to keep a list of.
- **That the model asks** is told by its reply ending in a question
  mark, which the system prompt asks it to do. Asking the model for a
  structured answer would cost a second request.
- **A credential of systemd** is not checked for its mode, as said
  above.
