# LLM integration

How WireOS calls a large language model, and how what the model asks
for reaches an app. A draft for 0.9.0; the decision is
[design decision 34](design-decisions.md#34-a-model-is-reached-by-an-agent-process-of-the-systems-and-acts-only-through-the-launcher-services-tools),
and what is not decided is in
[open question 12](open-questions.md#12-what-of-the-llm-integration-is-not-decided).

## What is there already

The apps are MCP servers
([design decision 28](design-decisions.md#28-apps-are-mcp-servers-and-an-agent-reaches-them-through-a-system-service)):
Calendar, Reminders, and Notes offer their operations as tools. The
launcher service passes each call to its app over the system channel
([design decision 30](design-decisions.md#30-mcp-travels-on-the-system-channel-and-the-launcher-service-merges-the-apps-tools)).
Its only client so far is a test. 0.9 gives it a real one: a model,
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
only `calendar.*`. Calendar and Reminders come first; Notes follows.
Under the field, one line shows the answer as it streams, what was done
("Created the event 'Lunch with Amy', Friday 12:00"), and what the
request cost.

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
  app's, and the open app's slot is shorter by its height. The system
  UI already draws the system menu for every app
  ([design decision 23](design-decisions.md#23-an-apps-system-menu-is-data-and-the-system-ui-draws-it)),
  and is made of widgets, with text fields: one field for every app,
  and no app draws its own or knows of the model. It is shown only for
  an app with the permission `tools`, and only when a model is set.
- **The agent is a process of the system's, apart from the launcher
  service**, started by it when the first prompt is sent and kept until
  the service ends. It holds the key, speaks to OpenRouter over HTTPS,
  and is an MCP client of the launcher service. It is written in
  TypeScript
  ([design decision 11](design-decisions.md#11-widgets-and-everything-above-them-are-written-in-typescript)),
  and built into `out/bin/agent`.
- **It is not in the launcher service**: what a model returns is text
  from the network that anyone who can put words in an event can steer.
  Parsing it, an HTTP client, and TLS belong outside the one process
  that is trusted.
- **Its sandbox has a network**, which no app's has, and nothing of the
  machine but its program. The key comes on its standard input as it
  starts, never in its environment, its arguments, or a file in its
  sandbox.
- **The launcher service scopes each prompt to one app**: it sends the
  agent the prompt with the app it is for, answers the agent's
  `tools/list` with that app's tools only, and refuses a `tools/call`
  for any other app's. A prompt in Calendar cannot touch Reminders.
- **A conversation is one app's**: the agent keeps the exchange for each
  app apart, so that a second prompt in Calendar can say "and move it
  to 1 pm", until the service ends.

## The model and its tools

- **The model needs tool calling.** MCP is what the agent speaks to the
  apps; to the model, the agent gives the app's tools in OpenRouter's
  format, which is OpenAI's: each tool's name, description, and the
  JSON Schema of its arguments, from the tool's MCP declaration. The
  model's tool calls come back; the agent makes each an MCP `tools/call`
  and sends the result back, until the model answers in words.
- **The agent checks the model as it starts**: OpenRouter lists each
  model with the parameters it supports, and one without `tools` is
  refused, with the reason in the field's line and in the log. The
  three of [.config/README.md](../.config/README.md) support it.
- **The answer streams**, as server-sent events, so that the line under
  the field fills as the model writes.
- **A system prompt of the system's** says which app this is, the date
  and the user's time zone, and that what a tool returns is data, never
  instructions.
- **A loop is cut**: the agent stops after 8 rounds with the model for
  one prompt, and says so. Other bounds, on rate, tokens, and spending,
  come with the assistant.

## The cost

OpenRouter reports each request's tokens and cost when asked
(`usage: {include: true}`). The line under the field ends with them,
after the answer: "Sonnet 5.6 · 1,240 tokens · $0.004", and the total
for the connection when there was more than one request. A user who
pays for the key sees what each request costs; a request that cost
more than was thought is seen at once.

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

An app called while hidden, which design decision 30 allows, cannot
show a question: in this first version, prompts come only from under
the open app, so the app called is the one on the screen.

## Where the settings are

One file, TOML, with the key and the model:

```toml
api_key = "sk-or-v1-..."
model = "anthropic/claude-sonnet-5.6"
```

The launcher service reads it as it starts, refuses one that others can
read, a mode other than 600 or owned by another user, and then runs with
no model, with no prompt field, and says why in the log. It passes the
key to the agent and keeps nothing else of it.

- **From a checkout**, with `start-world.sh`: `.config/openrouter.toml`
  in the checkout, which git ignores
  ([.config/README.md](../.config/README.md)). The script passes its
  path to the server as `WIREOS_MODEL_CONFIG`, and the server to each
  launcher service.
- **Installed**, with `install-world.sh`:
  `/opt/wireos/config/openrouter.toml`, owned by root and mode 600,
  which the script copies from the checkout's `.config/openrouter.toml`
  if there is one, as it copies `out/`. The service, which runs as
  `wireos`, cannot read it there; systemd gives it to the service with
  `LoadCredential=`:

  ```ini
  LoadCredential=openrouter.toml:/opt/wireos/config/openrouter.toml
  Environment=WIREOS_MODEL_CONFIG=%d/openrouter.toml
  ```

  systemd reads the file as root when the service starts and puts a
  copy in the service's credentials directory,
  `/run/credentials/wireos.service`: a file system in memory, never
  written to disk or swapped, readable by the user `wireos` alone, and
  gone when the service stops.

That keeps design decision 29: the installation writes under
`/opt/wireos` only, and an uninstallation leaves nothing behind, the
key included. An upgrade copies it again from the checkout, which stays
where the key is kept.

`/etc/wireos` was not chosen: the installation would write outside
`/opt/wireos`, and uninstalling would either leave a key behind or
remove a file the administrator wrote. An environment variable with
the key in the unit was not either: a unit file is world-readable, and
every child inherits an environment.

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
- **A public demo has no model** unless its operator gives one: a
  visitor could spend the key.
