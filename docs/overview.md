# WireOS documentation

## Main documents

- [Design philosophy](philosophy.md): what WireOS is for and its
  principles (a draft)
- [Processes and sandboxes](multiprocess-sandbox.md): how the server, the
  launcher service, the home app (the orchestrator or the launcher
  app), and the apps are split into
  processes, and how they communicate
- [The system channel](system-channel.md): how an app makes requests to
  the system, with JSON-RPC 2.0, and which requests its permissions allow
- [LLM integration](llm-integration.md): how a model is called through
  OpenRouter by an agent process of the system's, which acts only
  through the launcher service's tools; the prompt field under an app,
  its conversation, and where the key is kept (v0.9.0)
- [AI-generated apps](generative-apps.md): apps a model writes from a
  description typed on the home screen, built offline and run as
  untrusted apps without a JIT, with the internet through the system;
  a large section on security, mostly proposals (v0.9.0)
- [Running WireOS on the user's device](server-on-device.md): what macOS,
  Windows, Android, iOS, and iPadOS allow for running the server on the
  device, and the tentative decision to offer it on macOS and Windows
  only, in a Linux VM
- [Agent CUJs](agent-cujs.md): the critical user journeys of the prompt
  field in Reminders, Calendar, and Notes, what each must do, and the
  runs against a real model
- [Unified settings](unified-settings.md): every app's settings as (app, key)
  → value in one store that the system keeps, declared by each app and
  adapted to each port's own settings file, and the Settings app (v0.8.0)
- [Security](security.md): what is protected between the processes on
  the server, and what is not yet
- [Building and running WireOS](building-and-running.md): the
  directories, building the whole system from source, building its
  ports, the pinned revisions it is built from, running it, and
  serving it over HTTPS
- [Design decisions](design-decisions.md), with their rationale, and
  [open questions](open-questions.md), not decided yet
- [Ports of Linux software](ports.md): what the sources of `st`, GTK 4,
  and Ghostty say about porting them, what ViewWire lacked for it, and
  the experiments to run first. Written before the port of `st`
  existed; the port itself, the Terminal, is documented in
  [linux-ports](https://github.com/wireos-dev/linux-ports#readme), and
  building it in
  [Building and running WireOS](building-and-running.md#ports)

## Experiments

Benchmark results from before or after a decision, one document for
each experiment, in [`experiments/`](experiments):

- [Apps and widgets in TypeScript](experiments/typescript-apps.md):
  memory, startup time, and time per message on Node and on Bun,
  compared with Rust
- [A terminal's character grid as layers](experiments/terminal-grid.md):
  layers, bytes, time, and alignment of text layers for runs of cells,
  for the port of `st`, compared with a grid layer on paper
- [The agent's models, and its cache](experiments/agent-models-and-cache.md):
  GPT-6 Luna and DeepSeek V4.1 Flash writing five AI-generated apps and
  on the CUJs of Calendar and Notes, with and without their reasoning
  given back, and the share read from the cache before and after the
  stable prefix
- [Carrying cut-off rounds over](experiments/cut-off-rounds.md): why
  DeepSeek V4.1 Flash wrote no app, its reasoning thrown away and its
  cut-off rounds counted as empty; which providers go on from a round
  carried over; and the apps made with it, at 32,000 tokens a round
- [A nudge to write at two thirds of a round](experiments/write-nudge.md):
  ending a long round of reasoning and telling the model to write,
  against the runs before; on by default since, and
  `WIREOS_AGENT_WRITE_NUDGE=0` turns it off
- [Where the 40 rounds of an app go](experiments/round-cap.md): why
  "黃社長的美食地圖" made no app, one tool call a round and an answer
  without `finish`; the model told to batch its edits, when its rounds
  run out, and when it has not finished; and the cap itself
- [Dragging in AI-generated apps](experiments/drag-in-ai-generated-apps.md):
  sticky notes that can be dragged, generated three times before and
  after `Draggable`, the reference's example, and the trial's `drag`,
  each app dragged in Chromium; and why a card is dragged by what lies
  outside its text fields
- [The scripts' Chromium on a GPU](experiments/gpu-in-headless-chromium.md):
  what headless Chromium needs to draw on an NVIDIA L4, how much faster
  `scripts/screenshots.py` runs there, and why its two renderers
  differed: WebGL's mipmaps made by the driver, since drawn by the 2D
  canvas, and screenshots that race the app

## Elsewhere

- [TODO](../TODO.md): planned work, by section and priority
- [Changelog](../CHANGELOG.md): what changed in each version of the
  system
- The README in other languages, which may lag behind the English one:
  [繁體中文](translations/zh-TW/README.md) and
  [简体中文](translations/zh-CN/README.md)
- [ViewWire's documentation](https://github.com/wireos-dev/viewwire/blob/main/docs/overview.md):
  the scene graph, the protocol, the widgets, and the display
