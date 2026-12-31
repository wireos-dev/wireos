# TODO

Planned work, grouped by area. `[x]` marks a done item, `[ ]` an open one.
Priorities: `(P1)` next, `(P2)` later, `(P3)` only if time allows,
`(P4)` kept in mind but not planned.

## v1.0: accounts and user sessions

Registering, signing in, a user session that outlives the connection,
and each user's data, for a local run and the installed service. The
owner's goal for v1.0, set on 2026-12-30 and started on 2026-12-31; the
design is the draft [Accounts and user sessions](docs/accounts-and-sessions.md),
pending open questions 16 to 23. This section replaces, once built, the
items on signing in, user sessions, and the settings store in a file
below.

- [ ] The owner decides open questions 16 to 23, and each answer
  becomes a design decision. (P1)
- [ ] Measure a user session's memory with Calendar, Reminders, Notes,
  the Terminal, and the agent open, idle and in use, to set
  `USER_SESSION_MEMORY_MAX` and `MAX_USER_SESSIONS`, in an experiment
  of its own. (P1)
- [ ] Try nested bubblewrap: a launcher service in a sandbox of its own
  that starts apps in theirs, under the installed unit's filters, in an
  experiment of its own
  ([open question 21](docs/open-questions.md#21-how-are-users-kept-apart-on-one-server)). (P1)
- [ ] The state directory: `--state-dir`, `StateDirectory=wireos` with
  mode 0700 in the unit, `.state/` for a local run, ignored by git and
  refused by `check-tracked.sh`, kept by `make-clean.sh`, and
  `uninstall-world.sh --purge`. (P1)
- [ ] `accounts.sqlite` in the server: accounts, passwords hashed with
  Argon2id, sign-ins kept as hashes, invitations, and the commands
  `wireos-server account` to reset a password and make a link. (P1)
- [ ] The sign-in pages, `/signin`, `/setup/`, `/invite/`, `/reset/`,
  and `/signout`, in plain HTML, with the cookie, the origin check on
  every `POST`, `frame-ancestors 'none'`, and the warning on plain HTTP
  beyond loopback. (P1)
- [ ] Limits on guessing, for each account and each address, a bound on
  hashes at once, and `--trusted-proxy`. (P1)
- [ ] `/` and `/ws` for signed-in browsers only, and `WIREOS_AUTH=none`
  for tests and development, on loopback only. (P1)
- [ ] A local run: `start-world.sh` makes `.config/state.key`, passes
  `.state/`, and prints a link that signs in as the owner. (P1)
- [ ] A mirror of the scene graph in ViewWire's `Session`, and a new
  display sent a snapshot of it: a design decision in `viewwire`, with
  tests that a display attached later draws the same scene. (P1)
- [ ] The server keeps one user session for each account, attaches a
  connection to it, and detaches it when the connection ends or stops
  answering the server's WebSocket pings; the control channel to the
  launcher service, with `session.attached`, `session.detached`, and
  `session.end`. (P1)
- [ ] One display at a time: a second connection takes the session
  over, and the web display shows why it was closed and does not
  reconnect. (P1)
- [ ] Limits of memory and tasks for each user session, on the cgroup
  `launcher-N`, and `--max-sessions`, with a page that says the server
  is full; list their tests in Security. (P1)
- [ ] Settings in `users/ID/settings.sqlite`, through the `Store`
  trait. (P1)
- [ ] The area `storage` of the system channel, with the permission
  `storage`, in `ts/` and in linux-ports' `lib/wireos-c`, with its
  limits. (P1)
- [ ] Calendar, Reminders, and Notes keep their data in storage, and
  stop relying on design decision 27 for it. (P1)
- [ ] The user's own OpenRouter API key kept for the account in
  `secrets.sqlite`, encrypted under the key of the secrets, given to
  the service as a credential. (P1)
- [ ] The public demo: anonymous cookies, a detached session kept for
  `DEMO_DETACHED_LIFETIME`, nothing written, and limits in all and for
  each address. (P1)
- [ ] Passkeys, where the page is a secure context, beside the
  password; added and removed in the Settings app. (P2)
- [ ] Account in the Settings app: the account's name, sign-out, "Sign
  out and close all apps", the browsers signed in, and invitations for
  the owner. (P2)
- [ ] A port's home: `files/PROGRAM/` bound at its home for a port
  that asks, measured and shown, with a warning past its share; the
  Terminal first. (P2)
- [ ] Keep an AI-generated app the user chooses to keep, its versions
  under `generated/` and its data in storage
  ([open question 13](docs/open-questions.md#13-what-of-ai-generated-apps-is-not-decided)). (P2)
- [ ] Each launcher service in a sandbox of its own, with its user's
  directory alone, once nested bubblewrap is shown to work. (P2)
- [ ] `wireos-server backup DIR`, which copies every database of the
  state directory while the server runs. (P2)
- [ ] Google Calendar sync: a process of the system's that holds the
  user's Google token and reconciles Google's events with Calendar's
  documents; Google linked from the Settings app. After v1.0's
  accounts. (P2)
- [ ] A user's own export and deletion of their data, from the
  Settings app. (P3)
- [ ] Several displays of one user at once
  ([open question 4](docs/open-questions.md#4-how-do-several-displays-share-one-launcher-process)). (P3)
- [ ] Sign in with Google, on the table of linked identities. (P4)
- [ ] User sessions that survive a restart of the server, in a daemon
  apart from the web server. (P4)

## Processes

- [x] Move the launcher and the demo server here from the ViewWire
  repository, with their history. (P1)
- [x] Run each app as a child process of the launcher, speaking the
  ViewWire protocol over a Unix domain socket
  ([Processes and sandboxes](docs/multiprocess-sandbox.md)). (P1)
- [x] Run one launcher process per user, started by the server. (P1)
- [x] Validate what an app sends before it reaches the display. (P1)
- [ ] Limit each app's share of the display's layers, and what a user
  and an app may cost in processes, memory, and messages. (P1)
- [ ] Wake the launcher service when an app's message or request
  arrives, instead of looking for them every 8 ms
  ([open question 5](docs/open-questions.md#5-how-does-a-process-wait-for-its-children-and-its-display)). (P2)
- [ ] Let an app run by hand, outside the launcher, for development. (P2)
- [ ] Measure how long an app takes to open and to close, and watch it
  over time; show a placeholder if opening is slow. (P2)
- [ ] A server daemon of its own, apart from the launcher, that users'
  displays connect to. (P2)
- [ ] A user's session outlives the WebSocket connection: the apps keep
  running and their state is kept when the display disconnects, and the
  display finds them again when it reconnects
  ([principle 5](docs/philosophy.md#5-a-users-session-outlives-a-connection)).
  A goal of v1.0, set by the owner on 2026-12-30. (P1)
- [ ] Let one user connect several displays to the same launcher process,
  once users can log in. (P2)
- [x] Install the system as a systemd service, in `/opt/wireos`, with a
  hardened unit, and uninstall it without a trace
  ([design decision 29](docs/design-decisions.md#29-an-installation-is-files-under-optwireos-and-commands-that-register-them)). (P1)
- [x] Log each app's start, with its name, its process ID, and how it
  is sandboxed, and its name with its stop; and the start and the end
  of each launcher service, with why it ended. (P1)
- [ ] Log errors at the `err` priority, so that `journalctl -p err`
  selects them, such as with the `<3>` prefix that journald reads. (P3)
- [ ] Leave out of the installation what is only for building, such as
  the ports' shared `base/` image, 83 MB that the launcher service
  never reads. (P3)
- [ ] A Docker image to try the system with one `docker run`, on macOS
  too, where Docker Desktop's Linux VM gives the sandbox. Bubblewrap
  and the delegated cgroup need `seccomp=unconfined`,
  `apparmor=unconfined`, and a private cgroup namespace, which take
  away Docker's own isolation: for trying and developing, not for
  deployment, which stays `install-world.sh`. (P4)
- [ ] A Mac app, for v1.0 or v1.1: one app bundle that runs the server
  locally and holds a native macOS display, so that WireOS runs on a
  Mac with no server of one's own, and then one for Windows; the
  server runs in a small Linux VM in each. Android, iOS, and iPadOS
  stay displays. Why, platform by platform:
  [Running WireOS on the user's device](docs/server-on-device.md). Asked by
  the owner on 2026-12-30. (P3)

## Apps

- [ ] Run OpenClaw as an app in a container. (P1)
- [x] A prompt under an app is a conversation of several rounds: the
  model asks when it lacks what it needs, and the user's reply, and the
  next, carry on with what was said, up to `MAX_MESSAGES`. The journeys
  R12, C12, and C13 test it with a user played by a model, and the
  Reminders scene of `scripts/record.py` answers from an intent. On
  2026-12-31 DeepSeek V4.1 Flash passed them 4, 2 (of 3), and 6 times
  of 6, with a clash booked, a list made up, and an event saved twice;
  after general fixes to Calendar's tools, the system prompt, and apps'
  own instructions
  ([design decision 41](docs/design-decisions.md#41-an-app-tells-the-agent-how-to-use-its-tools-in-mcps-instructions-which-the-model-is-given-as-the-apps)),
  5 of 5 each in the last five runs
  ([Results](docs/agent-cujs.md#2026-12-31-conversations-after-the-fixes)).
  The owner set it P1 on 2026-12-31. (P1)
- [ ] Take `timeZone` with a reminder's day in Reminders'
  `create_reminder`, as of no meaning, rather than refuse it: DeepSeek
  V4.1 Flash sent it in 2 of 11 runs of R12 and made every reminder a
  second time without it. (P3)
- [x] Fit Notes' toolbar of rich text styles on a phone: at 390 logical
  pixels wide it runs off the screen, as the screenshots of the
  checklist's boxes showed on 2026-12-31. Done as Apple Notes on an
  iPhone does it, with Aa and a panel of formats. (P2)
- [ ] On an iPad, bring up the on-screen keyboard for New Note in
  Notes. The app focuses the new note's editor when it hears the tap,
  a round trip later, and iOS's Safari shows its keyboard only for a
  focus given in the handler of the tap's `touchend`: the caret shows,
  and the keyboard stays down until the editor is tapped. Neither the
  launcher service's `set_keyboard_focus_again` nor the web display's
  tap decision, which goes by whether the tap lands where keys go, can
  know in `touchend` that the app will focus a field. It needs a way
  for an app to say so ahead, such as a property of the button's layer
  that the display reads in `touchend` to focus its hidden control,
  which then hands the keyboard on to the field. (P2)
- [x] Apps in TypeScript, on ViewWire's widgets written again in
  TypeScript; only the core of WireOS stays in Rust
  ([design decision 11](docs/design-decisions.md#11-widgets-and-everything-above-them-are-written-in-typescript)).
  The experiments under [TypeScript apps](#typescript-apps) come
  first. (P1)
- [ ] Add and remove apps while the system runs, instead of a registry
  compiled into the launcher. AI-generated apps are added to a
  connection's copy of the registry already; installed apps are not.
  (P2)
- [x] Build every app from source at a locked revision of its
  repository. (P2)
- [ ] Let apps talk to each other with MCP. (P2)
- [x] An MCP server for apps, `wireos/mcp`, of MCP's revision
  2026-07-28: tools, their arguments checked against their schemas
  ([design decision 28](docs/design-decisions.md#28-apps-are-mcp-servers-and-an-agent-reaches-them-through-a-system-service)). (P1)
- [x] Carry MCP between the launcher service and each app that is an
  MCP server, on the system channel, with the service as one MCP
  server in front of them
  ([design decision 30](docs/design-decisions.md#30-mcp-travels-on-the-system-channel-and-the-launcher-service-merges-the-apps-tools)). (P1)
- [x] An AI agent as the service's MCP client, under the open app: a
  prompt field that the system UI draws, an agent process that calls a
  model through OpenRouter, and the app asking before a change
  ([design decision 34](docs/design-decisions.md#34-a-model-is-reached-by-an-agent-process-of-the-systems-and-acts-only-through-the-launcher-services-tools)). (P1)
- [ ] Buttons for quick replies above the prompt field, such as the days
  the model offers when it asks. (P2)
- [ ] Wrap the prompt's conversation by the display's measure of the
  text, `report_size`, not by an estimate. (P3)
- [ ] Let the agent reach OpenRouter and no other host: rules for the
  network of its sandbox, or its traffic sent through the fetcher with
  OpenRouter as its one host. (P2)
- [ ] An assistant that reaches every app, with bounds on rate, tokens,
  and spending
  ([open question 12](docs/open-questions.md#12-what-of-the-llm-integration-is-not-decided)). (P2)
- [ ] Ask the user before a change in an app that is called while
  hidden. (P3)
- [x] More models in Settings › System: Claude Sonnet 5.6, Opus 5.6,
  and Fable 5.2, and GPT-6.2 Sol and GPT-6.3 Astra, of like cost. A
  public demo offers GPT-6 Luna and DeepSeek V4.1 Flash alone, and
  shows the others grayed out, "(unavailable in demo mode)". Asked by
  the owner on 2026-12-30. (P1)
- [x] DeepSeek V4.1 Flash in Settings › System › Model, which a public
  demo offers too, beside GPT-6 Luna; the default since, for now.
  Asked by the owner on 2026-12-30. (P1)
- [ ] Try the dearer models added on 2026-12-30, Claude Sonnet 5.6,
  Opus 5.6, and Fable 5.2, GPT-6.2 Sol, and GPT-6.3 Astra, at the
  agent's CUJs and at AI-generated apps, and record it beside
  [the agent's models, and its cache](docs/experiments/agent-models-and-cache.md).
  They stay offered meanwhile, the owner decided on 2026-12-30. (P1)
- [x] Decide whether a demo on the server's key has a spending cap: it
  has none but the bound of a prompt, the owner decided on 2026-12-30. (P2)
- [x] Decide whether Settings › System › Model offers DeepSeek V4.1
  Flash: it does, the owner decided on 2026-12-30. (P2)
- [x] "Use my own OpenRouter API key" in Settings › System: kept in
  memory only, gone when the page is reloaded, and unlocking the
  dearer models on a demo. Asked by the owner on 2026-12-30. (P1)
- [x] ~~A secret kind of ViewWire's text field, drawn as marks by the
  display, for the OpenRouter API key.~~ Not done, and no longer
  pursued: the owner decided on 2026-12-31 that the key's field needs
  no mask, since an API key is not something one remembers at a glance.
  It is a plain field, which takes a paste. (P2)
- [x] The home field's placeholder: "Create an app for me…". (P1)
- [x] When writing an app fails, hint at choosing another model in
  Settings, rather than retrying with a stronger one by itself. (P1)
- [x] Show "Replace a note" once: the conversation shows Notes'
  confirmation twice. (P1)
- [x] Without an OpenRouter API key, show the prompt fields grayed out
  with "Missing OpenRouter API key", not hide them. (P1)
- [x] Keep a dialog that confirms an agent's change clear of the
  conversation, which now covers its buttons when either is tall: let
  the dialog's height follow its wrapped text, and lay the
  conversation out above it. (P1)
- [x] Close the conversation while an app asks its user, so that it
  never covers the app's dialog, and open it again after if it was
  open: the service says `appAsks` in `systemUi.promptChanged`.
  Asked by the owner on 2026-12-30. (P1)
- [x] Draw "N% cached" in red under the field when it is under 80%.
  Asked by the owner on 2026-12-30. (P2)
- [x] Ask a step above the model's default reasoning effort for an
  AI-generated app and a step below for a prompt under an app, along
  the efforts each model takes. Asked by the owner on 2026-12-30. (P1)
- [ ] The system on an iPhone's small screen: the bar, the prompt
  field, the system menu, and the apps laid out for a narrow viewport.
  Asked by the owner on 2026-12-30. Found at scale 3, 390 points wide:
  the launcher app showed 2 columns of 88-point icons, where iOS shows
  4 of 60 (done: 4 columns, sized to the width); Calendar's toolbar did
  not fit, and "›" and "+" were cut off (done: two rows under 480
  logical pixels); the bottom strip leaves no room for the home
  indicator, so a home-screen web app needs `viewport-fit=cover` and
  the safe-area insets (done: ViewWire's page has `viewport-fit=cover`
  and keeps the canvas inside the safe area). (P2)
- [x] A light look for the List demo, with a switch under the list, to
  judge a fade over a light app; the scene `list-light`. Asked by the
  owner on 2026-12-30. (P2)
- [ ] Fade a tall system menu's rows into a color that suits a light
  app, not the dark panel's alone. Deferred by the owner on
  2026-12-30: the basics and the UX experiments come first. (P4)
- [x] Tools for Calendar, Reminders, and Notes. (P1)
- [ ] Sync Calendar with the user's Google Calendar, both ways, once
  users sign in. A goal of v1.0, set by the owner on 2026-12-30. (P1)
- [x] Keep an app that keeps its data in memory running when it is
  closed, until the launcher service ends
  ([design decision 27](docs/design-decisions.md#27-an-app-that-keeps-data-in-memory-runs-until-the-launcher-service-ends)). (P1)
- [ ] A web browser, Google Chrome, as an app the user browses with:
  pages drawn on the server and shown on the display, with input, tabs,
  and text fields, in a sandbox with the network. Chrome, not Chromium:
  Google's own build, which comes as a binary package under Google's
  terms, not from source as a port's recipe builds, so how it is
  installed and whether its terms let it be offered is to be found out
  first. A large challenge: no port so far has drawn arbitrary
  content, and a page is video, scrolling, and input at once
  ([open question 7](docs/open-questions.md#7-how-does-an-app-show-a-web-browser)). (P1)
- [ ] A web browser for automation: an app operates sites in a
  headless Chromium on the server, and shows the user a picture now and
  then. Needs a way to show a picture an app made, and the network in
  the sandbox
  ([open question 7](docs/open-questions.md#7-how-does-an-app-show-a-web-browser)). (P2)
- [ ] A web page the user works in, with AI beside it: a web view in a
  native display, which can read the page. Needs a native display
  first. (P3)

- [ ] Alarms of an app that is not in front, or not running, such as a
  reminder's: the launcher service keeps them and the display shows
  them with the Web Notifications API. Until then Reminders alerts
  only while it runs. (P3)
- [ ] An SSH client, held back until an app can be given outbound
  network that cannot reach the server's own services: a sandbox with
  pasta still reaches the cloud's metadata server, 169.254.169.254,
  and the server's loopback, as was tried on 2026-12-29. Needs a
  filter of egress, such as nftables in the app's network namespace or
  a proxy with an allowlist, and is not to be offered by a public
  demo. (P3)

## AI-generated apps

Apps a model writes from a description typed on the home screen
([design decision 35](docs/design-decisions.md#35-a-model-writes-an-app-from-a-description-which-is-built-offline-and-runs-as-an-untrusted-app-without-a-jit),
[AI-generated apps](docs/generative-apps.md)).

- [x] Apps generated from a description typed on the home screen,
  built offline and run without a JIT, with the internet through the
  system
  ([design decision 35](docs/design-decisions.md#35-a-model-writes-an-app-from-a-description-which-is-built-offline-and-runs-as-an-untrusted-app-without-a-jit)). (P1)
- [ ] Our own coding harness for writing AI-generated apps, in place of
  the loop in agent/src/generate/. Its first step does what the loop
  does now, a plain loop of tool calls with the model's reasoning kept
  across rounds, but is built to grow: planning, subagents, other tools,
  evaluating an app. Whether it is written in TypeScript or Rust is not
  decided; the owner leans to TypeScript, since it may also have to
  solve problems that are not coding, where TypeScript may be the more
  expressive. Asked by the owner on 2026-12-30. (P1)
  - [ ] Its first step: move the loop of writing an app out of
    agent/src/agent.ts into a module of its own, apart from the prompt
    field's loop, with each policy in a file of its own: what is done
    with a round cut off at its length, a nudge to write, how a model's
    reasoning is given back. The policies change as models do; the main
    loop should not. The tools and the sandbox stay in the launcher
    service, in Rust, as the trusted side. In TypeScript, which the
    owner finds easier to read, on 2026-12-30. (P1)
  - [x] A nudge to write before a round runs out: when a round has used
    about two thirds of its cap with no tool call, the agent ends the
    stream itself, carries the reasoning into the next round, and tells
    the model to write the code or call the tool now rather than reason
    on. OpenRouter has no endpoint to close a model's thinking, and
    `reasoning.max_tokens` is not followed by every model, so ending the
    stream is what works for all of them. Some of arc-agi-kaggle's
    experiments found writing earlier better, and one found that a
    thinking forced to end moved into the answer instead; so it is
    measured over the whole set of ideas against carrying on alone
    (af80c23) before it is kept. Suggested by the owner on 2026-12-30.
    Measured, and on by default since 2026-12-31
    ([the experiment](docs/experiments/write-nudge.md)). (P1)
  - [ ] Check that each family of models gives its reasoning back
    through OpenRouter's `reasoning_details` and takes it again,
    including a round cut off at its length: so far only DeepSeek V4.1
    Flash, through four providers, and GPT-6 Luna, whose reasoning is
    encrypted, were tried. Claude's thinking carries a signature that
    must come back unchanged; Gemini and the others are not tried. Where
    a model gives none, fall back to the reasoning's text in the answer,
    as arc-agi-kaggle does. (P2)
- [x] A field under an AI-generated app, for the user to keep changing
  it: a new request, such as "make the background yellow", goes to the
  model, which edits the app's source, builds, tries, and puts the new
  version in the old one's place. Unlike the prompt field under a
  native app, which has the model operate the app through its tools,
  this one changes the app itself
  ([design decision 38](docs/design-decisions.md#38-a-field-under-an-ai-generated-app-changes-it-from-its-files-as-they-are-through-the-same-tools)). (P1)
- [ ] Keep an AI-generated app's data across a new version of it. It
  needs a storage API first: an AI-generated app has none today, and
  keeps its data in its process's memory, which a new version does not
  have. Each app keeps one simple JSON value (or a few), and the model
  is told to keep what the new version saves compatible with what the
  old one saved, as Honu's change prompt does; the trial loads the old data
  into the new version before it replaces the old one, and a version
  that cannot read it is refused. (P1)
- [x] Go back to the version of an AI-generated app before a change:
  keep each version's source and bundle, the last 8, and an undo beside
  the field that changes the app. (P1)
- [ ] Decide the security proposals for AI-generated apps
  ([open question 13](docs/open-questions.md#13-what-of-ai-generated-apps-is-not-decided)). (P1)
- [ ] Refuse writable and executable memory to an AI-generated app with a
  seccomp filter, on top of the JIT being off. (P2)
- [ ] The user's real location for AI-generated apps, instead of SFO. (P2)
- [x] Copy the generator's kit, `out/generator`, into an installation. (P2)
- [ ] Mark an AI-generated app's icon as such. (P3)
- [ ] Fold AI-generated apps into cards at the left, as the
  orchestrator does; they are ephemeral by default. Asked by the owner
  on 2026-12-30. (P2)
- [x] Compare DeepSeek V4.1 Flash and GPT-6 Luna on AI-generated apps
  and the agent's CUJs, with reasoning kept across rounds, and record
  it: [the agent's models, and its cache](docs/experiments/agent-models-and-cache.md). (P1)
- [x] Use one term throughout the documents: "AI-generated app", not
  "generated app" or "an app a model writes". Identifiers and file
  names, such as `generative-apps.md` and `Kind::Generated`, keep
  theirs. (P2)

## Ports

Software written elsewhere, as apps
([design decision 18](docs/design-decisions.md#18-ports-are-a-repository-of-recipes-and-their-sources-are-under-out)).
Work on a port itself is in
[linux-ports](https://github.com/wireos-dev/linux-ports).

- [x] Keyboard input: the launcher service gives keys and the keyboard
  focus to the app in front
  ([design decision 21](docs/design-decisions.md#21-the-launcher-service-gives-keys-and-the-keyboard-focus-to-the-app-in-front)). (P1)
- [x] Measure how a terminal's grid of cells is best expressed with
  layers ([the experiment](docs/experiments/terminal-grid.md)). (P1)
- [x] The first port: `st`, a terminal emulator, built in a container
  image and started from it by the launcher service, as the Terminal
  on the launcher app's home screen
  ([design decision 19](docs/design-decisions.md#19-a-port-is-built-in-a-container-image-and-run-from-its-root-file-system)). (P1)
- [x] Build ports with the system, `scripts/make-world.sh`, and one at
  a time, `scripts/make-ports.sh`; skip a port whose image is up to
  date; keep `out/` from being removed with unsaved work on a port. (P1)
- [x] Resource limits for the Terminal, and every app: memory, tasks,
  and CPU time, in a cgroup of each app's own
  ([design decision 22](docs/design-decisions.md#22-each-app-runs-in-a-cgroup-of-its-own-with-limits)). (P1)
- [ ] Limits for each user, and on the number of connections, before
  the Terminal is offered to anyone who is not trusted: a visitor can
  open sessions until their apps' limits add up to the machine's
  ([Security](docs/security.md#an-app-from-a-container-image)). (P1)
- [ ] See that the tests of the resource limits run in CI, where a
  systemd manager for the runner's user is started with lingering: the
  step is allowed to fail, and the tests skip themselves without it. (P2)
- [ ] Build the ports in CI and fail the job when they do not build:
  the step is allowed to fail until it has been seen to pass on the
  runner's podman. (P1)
- [ ] Keep an app's standard output and standard error out of the
  server's log, or mark and limit them: a shell can write there. (P2)
- [ ] The clipboard: copy from the Terminal and paste into it. The
  Terminal selects now, but the protocol has no way to reach the
  device's clipboard. (P2)
- [x] The mouse and the wheel in the Terminal: selection, mouse
  reporting, and scrolling, with ViewWire's pointer buttons, modifiers,
  and wheel events. (P2)
- [ ] Autoscroll while a selection is dragged past the Terminal's edge,
  and Shift+PageUp and the other keys that scroll Ghostty's scrollback.
  (P3)
- [x] A phone's or a tablet's on-screen keyboard in the Terminal: a tap
  on it brings the keyboard up, and the web display sends what is
  typed as keys, text from an IME's composition among it. (P1)
- [x] An accessory row of keys over the on-screen keyboard for the
  Terminal, as Termius has: Esc, Tab, Ctrl, the arrows, and the like,
  which iOS's keyboard lacks, with Ctrl, Alt, and Shift that lock
  until tapped again, as the owner chose on 2026-12-31
  ([linux-ports/ghostty's decision 11](https://github.com/wireos-dev/linux-ports/blob/main/ports/ghostty/decisions.md#11-a-row-of-terminal-keys-above-a-soft-keyboard-drawn-by-the-terminal-with-modifiers-that-lock)). (P2)
- [ ] See the Terminal's row of keys on a real iPad and iPhone: that it
  comes up with the on-screen keyboard and not with a physical one,
  that a tap on it leaves the keyboard up, that a drag moves it, and
  that Ctrl stays blue and on until tapped again. (P1)
- [x] Keep the Terminal's cursor line above the on-screen keyboard,
  which covers the bottom of the screen: while the keyboard is up for
  keys, the display's drawing area ends where the visual viewport does
  ([ViewWire's design decision 34](https://github.com/wireos-dev/viewwire/blob/main/docs/design-decisions.md#34-the-drawing-area-ends-above-the-soft-keyboard-that-keys-brought-up)),
  and `scripts/test-onscreen-keyboard.py` checks it with a visual
  viewport made smaller. Raised by the owner on 2026-12-31: on an iPad
  without a keyboard the Terminal cannot be used without it. (P1)
- [ ] See on a real iPad that the Terminal's rows shrink when the
  on-screen keyboard comes up and grow back when it goes away, with the
  keyboard's key that hides it too, and that Safari does not pan the
  page as well. (P1)
- [ ] Show an IME's composition in the Terminal while it is in
  progress: the display sends its text only once it ends, and until
  then the text is seen only in the IME's candidates. Needs text input
  in ViewWire's protocol. (P3)
- [ ] Fixed-pitch text in ViewWire's protocol, so that characters from
  a fallback font, box-drawing characters and CJK among them, keep
  their columns
  ([the experiment](docs/experiments/terminal-grid.md#what-viewwire-should-gain)). (P2)
- [x] Scrolling back in the Terminal: libghostty-vt keeps 10,000
  lines, and the wheel reaches them. (P2)
- [ ] Hide the machine in the Terminal's `/proc`: its hardware, its
  load, and the path of the image
  ([Security](docs/security.md#an-app-from-a-container-image)). (P2)
- [ ] Show an app from an image that cannot be started, for want of
  its image or of the sandbox, as such on the home screen, instead of
  an icon that does nothing. (P2)
- [x] A terminal on `libghostty-vt`, under the same kind of front end
  as the port of `st`: `linux-ports/ghostty`, now the Terminal
  ([Ports of Linux software](docs/ports.md#the-realistic-path)). (P3)
- [x] Confirm or change what was proposed for linux-ports/ghostty, and
  record it: the owner decided on 2026-12-28; see
  [docs/ports.md](docs/ports.md#what-was-decided-for-linux-portsghostty-2026-12-28). (P1)
- [ ] Draw box-drawing and block characters to the edges of their
  cells, as Ghostty does, so that the lines of a box join between
  rows; a proposal for the protocol. (P2)
- [x] A system menu for the Terminal that sets its font size and its theme,
  of five built in, and Ctrl+=, Ctrl+-, and Ctrl+0 for the size. (P2)
- [x] Ghostty's theme files in the Terminal: the 1,243 that Ghostty
  ships, in its image, with eight in the system menu and steps through all,
  in place of the five built in. (P3)
- [x] Choose the Terminal's theme in the Settings app, among 27 of
  Ghostty's themes, each a card with a preview the port draws as data,
  and take the themes out of its system menu (v0.8.1). (P1)
- [x] Let the system UI scroll a system menu taller than the screen
  (v0.9). (P1)
- [x] Show that a tall system menu scrolls, with a fade at its edge (a
  layer over the rows at the edge, whose `background_gradient` goes from
  clear to the panel's color, so that the rows fade under it; it takes
  no pointer, and shows only while there is more to scroll to):
  ViewWire's `scrollFades`, from the scroll view's `onScroll`. Notes'
  system menu overflows a window less than 307 pixels high, the
  Terminal's one less than about 220; the scenes `system-menu-short*`
  and `list` show the fades. (P3)
- [ ] Scroll the item of a tall system menu that the arrow keys
  highlight into view, which needs a scroll-into-view in ViewWire; end
  a label too long for the system menu with an ellipsis. (P3)
- [ ] Keep the Terminal's font size and theme when it closes: needs
  storage for an app
  ([open question 9](docs/open-questions.md#9-how-do-apps-share-a-users-home-directory)). (P2)
- [ ] Build `linux-ports/ghostty` for arm64, whose hash of Zig is
  pinned and not tried. (P3)
- [ ] Measure the Terminal's memory and its time to update the render
  state, against st. (P3)
- [x] ~~The experiments on GTK 4 before any port of it: what GTK draws
  through Broadway, and the same font on both sides
  ([Ports of Linux software](docs/ports.md#experiments)).~~ Not done,
  and no longer pursued: the owner decided on 2026-12-28 that GTK apps
  are not a goal. (P3)
- [ ] Remove the images of ports that the registry no longer names
  from `out/images`, and podman's images that no recipe names. (P3)

## Orchestrator

The home screen of cards
([design decision 17](docs/design-decisions.md#17-the-home-app-is-replaceable-and-the-orchestrator-is-the-default)).

- [x] The orchestrator as a demo of the UI design: cards of fake
  data, one maximized and the others minimized at the left, started by
  default, with the launcher app behind `WIREOS_HOME=launcher`. Since
  [design decision 26](docs/design-decisions.md#26-the-launcher-app-is-the-default-home-app-again)
  the launcher app is the default again, and the orchestrator is
  behind `WIREOS_HOME=orchestrator`. (P1)
- [ ] Let the orchestrator open apps: a permission for it, and where an
  open app goes among the cards. Until then the default system opens
  none. (P1)
- [ ] Cards from real data instead of fake data: what a card is, who
  provides its content, and where its state is kept. (P1)
- [ ] Integrate agents: a card for long-running work that an agent
  does, with what needs the user's approval. (P1)
- [ ] Text input in a card's input field, which is a placeholder now.
  Needs text input in ViewWire's protocol, which does not exist yet
  ([open question 7](docs/open-questions.md#7-how-does-an-app-show-a-web-browser)
  notes it). (P2)
- [ ] Design the orchestrator for a narrow viewport, such as a phone in
  portrait: switch cards as a phone's browser switches tabs, by swiping
  left and right, with a gesture that enters the switching mode. Today
  the column is only reduced to a strip. (P2)
- [ ] A scene in `scripts/screenshots.py` of two cards swapping,
  halfway. It needs ViewWire's two renderers to draw a scaled-down
  rounded fill and scaled-down text alike, which they do not. (P3)

## Launcher

- [ ] Let the user arrange the home screen: move icons, and put apps
  in folders and take them out. The launcher app's tests already draw
  a list of their own, not the registry's order. (P2)

- [ ] Grow an app out of its rounded icon with clipping, instead of over
  a copy of the icon. (P2)
- [x] Split the launcher into the launcher service, in Rust and
  written with layers, and the launcher app, the home screen in
  TypeScript
  ([design decision 15](docs/design-decisions.md#15-the-launcher-is-a-service-and-an-app)),
  which talk over the system channel
  ([design decision 16](docs/design-decisions.md#16-an-app-asks-the-system-through-a-system-channel)). (P1)
- [x] Tell a launcher app that is started again which app is open, so
  that its home screen is where the user left it and the app shrinks
  into its icon ([The system channel](docs/system-channel.md#the-area-apps)). (P2)
- [x] Limit how often an app may send requests on its system channel,
  and how often the launcher app may ask for an app to be opened. (P2)
- [ ] Draw the screenshots of an app that opens and of one that closes,
  halfway, in `scripts/screenshots.py`: no scene shows the launcher
  service's own animations. (P2)
- [x] Take the size of the copy of an icon's glyphs and corners from the
  rectangle the launcher app sends, instead of a tile of 88 pixels. (P3)
- [x] An app's system menu, as data on the system channel, drawn by the system
  UI when the bar's menu button is tapped
  ([design decision 23](docs/design-decisions.md#23-an-apps-system-menu-is-data-and-the-system-ui-draws-it)). (P1)
- [x] Confirm or change
  [design decision 23](docs/design-decisions.md#23-an-apps-system-menu-is-data-and-the-system-ui-draws-it):
  the system UI as an app, the bar kept in the service, the bounds of
  a system menu. Confirmed on 2026-12-29. (P1)
- [ ] A screenshot scene of the Terminal's system menu in
  `scripts/screenshots.py`; Notes' is the scene `system-menu`. (P2)
- [x] Frosted glass on an open folder's panel and on the system menu,
  and the launcher's icons drawn with ViewWire's gloss. (P2)
- [ ] Frosted glass on the bar, if apps come to draw beneath it: today
  nothing is behind it to blur. (P3)
- [ ] System menus for the other apps, and for the home app, which has no bar
  to put the menu button in. (P3)
- [ ] Shortcuts, submenus, and icons in a system menu; a shortcut shown is one
  the app takes itself. (P3)
- [ ] Move the bar into the system UI, if the system UI takes the whole
  screen as the Dock and the menu bar do on macOS. (P3)

## TypeScript apps

Widgets and apps are to be written in TypeScript
([design decision 11](docs/design-decisions.md#11-widgets-and-everything-above-them-are-written-in-typescript))
and run on Bun, each built into one executable
([design decision 14](docs/design-decisions.md#14-typescript-apps-run-on-bun-each-built-into-one-executable)).

- [x] Measure a small library and two apps on Node and on Bun, beside
  Rust: memory, time to start, time for a message, the socket as
  standard input, one executable in the sandbox, types and TSX, and
  tests against the display
  ([the experiment](docs/experiments/typescript-apps.md)). (P1)
- [x] The first app in TypeScript in the registry: the calculator,
  built with Bun into one executable by its repository's
  `scripts/build.sh`, and started by the launcher in the sandbox, where
  it draws the same pixels as the Rust one did. (P1)
- [x] The demo apps in TypeScript: cards, controls, and list. (P1)
- [x] Remove the Rust widgets from `viewwire-sdk`: nothing here uses
  them any more. (P1)
- [x] Install the packages that check an app from a lock file with
  hashes and without install scripts, and audit them in its
  `scripts/check.sh`. An app runs with no package but ViewWire's
  library. (P1)
- [ ] Install packages without the network: keep the archives that
  `bun.lock` names where the build finds them. (P2)
- [ ] Let an app's repository be checked by itself. Its scripts need
  `VIEWWIRE_DIR` and Bun, which only the scripts here give them. (P2)
- [ ] Measure memory inside the sandbox, and with an AI provider's SDK
  that is called, not only loaded. (P2)
- [ ] Move apps to Bun's ahead-of-time compiler, `--aot`, once Bun no
  longer calls it experimental: half the memory, and a start in 15 ms. (P2)
- [x] Have a language model write a small app against the library from
  its documents alone: AI-generated apps, from
  [the reference](agent/src/generate/reference.md). (P2)
- [ ] Keep each app's executable small: about 154 MB of each is the
  runtime, and an installed version takes 2.4 GB. One Bun bound
  read-only into every sandbox, as AI-generated apps already run, is
  shared code as `/usr` already is; each app keeps its own bundle and
  sandbox. (P1)

## Isolation

- [ ] Let users register and sign in. A goal of v1.0, set by the owner
  on 2026-12-30. (P1)
- [ ] Store the user's own OpenRouter API key for the user once they
  sign in, encrypted at rest, so that it is not typed on each
  connection; how it is encrypted and where that key is kept are
  decided then. Decided by the owner on 2026-12-30, with v1.0's
  logins. (P1)
- [x] Step 1: start each app in namespaces of its own, with bubblewrap:
  no files but its own program and the system's libraries, no other
  process, no network
  ([design decision 12](docs/design-decisions.md#12-each-apps-process-starts-in-a-sandbox-made-by-bubblewrap)). (P1)
- [x] Step 2, for each app: limit its memory, its tasks, and its
  processor time, with a cgroup of its own
  ([Security](docs/security.md#resource-limits)). (P1)
- [ ] Step 2, for each user: limit what all of a user's apps and the
  launcher service take together, with the cgroup the server makes for
  each launcher service. (P2)
- [ ] Step 3: run each app from an image of its own, built from
  source. A port, the Terminal, runs from an image already, whose
  base is Debian's packages
  ([design decision 19](docs/design-decisions.md#19-a-port-is-built-in-a-container-image-and-run-from-its-root-file-system));
  the apps written for WireOS do not. (P2)
- [ ] Step 4: let an app reach the hosts its entry in the registry
  names, and no others, and give it storage for each user. An
  AI-generated app reaches the hosts it declared and the user allowed,
  through the area `net`; the other apps have no network. (P2)
- [ ] Give the agent no network of its own: it reaches the server's
  loopback, the private network, and the cloud's metadata server
  through `--share-net` today; an allowlist tunnel to OpenRouter over a
  Unix socket is proposed. (P1)
- [x] Step 5, for the Terminal first: a seccomp filter of its own, a
  denylist after Docker's default profile, so that agents that need a
  shell, such as OpenClaw and Hermes Agent, still run in it
  ([design decision 40](docs/design-decisions.md#40-the-terminal-runs-under-a-seccomp-denylist-after-dockers-default-profile)). (P1)
- [ ] Run agents that need a shell, such as OpenClaw and Hermes Agent,
  each from an image of its own with the Terminal's front end
  ([open question 14](docs/open-questions.md#14-how-do-agents-that-need-a-shell-such-as-openclaw-run)).
  Not before v1.x. (P4)
- [ ] Step 5: filter the system calls an app may make, with seccomp,
  an allowlist for the native and AI-generated apps, whose calls are
  few and known. (P2)
- [ ] Decide which Linux user each process runs as
  ([open question 2](docs/open-questions.md#2-which-linux-user-does-each-process-run-as)). (P2)
- [ ] An app can grow the launcher service's layers past its own, and
  so fill the scene of the user's session, which the display then
  refuses whole: a root that has a parent, whose parent the app then
  removes, stays in the launcher service while the app's scene, which
  checks what the app sends, drops it. Fix it in ViewWire's
  `RemoteApp` or the display, as its TODO.md says. Found by a random
  test on 2026-12-31. (P1)

## Quality

- [x] CI: build the whole system and test the launcher and the apps. (P1)
- [ ] The WebGPU and WebGL 2 renderers differ at hairlines and lines
  at fractions of a pixel: by up to 19 at Calendar's month grid, and
  by up to 93 at its week's grid, so `scripts/screenshots.py` fails
  its scenes `calendar`, `calendar-week`, and the four `prompt` scenes,
  which show the month under the field; the fix belongs in ViewWire's
  renderers. (P2)
- [ ] CI: compare screenshots of the whole system
  (`scripts/screenshots.py`). This repository holds the main CI;
  ViewWire keeps only the checks of its own library. (P1)
- [x] CI: test the Terminal in its image for real. The ports step built
  `linux-ports/st`, which is not registered, while the tests look for
  `linux-ports/ghostty`; it now builds `linux-ports/ghostty`, in 4 min
  40 s on the runner on 2026-12-31, and runs the tests of the seccomp
  filter too. (P2)
- [ ] CI: the ports step has passed on the runner, so make it required:
  remove its `continue-on-error` and the two conditions, as its comment
  says. (P2)
- [x] End-to-end tests of the rich text editor in Chromium and WebKit
  (`scripts/test-rich-text.py`). (P1)
- [ ] See the step of CI that runs `scripts/test-rich-text.py` pass, and
  let its failure fail the job. (P1)
- [ ] Test the rich text editor in Notes' wide layout, with the list of
  notes beside it, and with input methods that compose, as a Chinese
  keyboard does, which Playwright drives only in Chromium. (P2)
- [x] Name and source the magic numbers of the UI: the launcher app,
  the system UI, the Settings app, the launcher service's drawing, the
  built-in apps' views, and ViewWire's widgets, display, and web
  display. (P2)
- [ ] Name and source the magic numbers left outside the UI, each a
  limit or a default with no comment on where it comes from (P3):
  - `agent/src/messages.ts:31-95`, the lengths that `isText` checks
    (512, 256, 64, 200, 4096, 128, 8, 253) and the 8 hosts;
    `agent/src/openrouter.ts:207,474-494,684`, the lengths that `text`
    cuts to.
  - `crates/wireos-launcher/src/generator/mod.rs:76-80`, a host's 253
    and a label's 63 (RFC 1035), `:140` an icon's 2 characters, `:151`
    the luminance 0.45 an icon's color must stay under, `:345` the
    trial's viewport of 800 by 552; `generator/trial.rs:69,387,395,
    411,441` the lengths of what the trial reports (1000, 120, 40, 80,
    2000), and `:348,356,359` its thresholds of alpha and radius.
  - The built-in apps' tools: `calendar/src/tools.ts:89,302`,
    `reminders/src/tools.ts:91,256`, and `notes/src/tools.ts:244`, a
    time zone's 64 and a search's 256; `notes/src/tools.ts:86,230` and
    the `search` of `calendar/src/events.ts:222`,
    `notes/src/notes.ts:225`, and `reminders/src/reminders.ts:218`, the
    default of 50 results.
  - `world/viewwire/crates/viewwire-display/src/box_drawing.rs`, the
    geometry of the box-drawing characters, and
    `viewwire-sdk/src/effects.rs:63-66,226`, the lighting's and the
    lens's defaults, which the TypeScript library's documents.

## Settings

- [x] Keep every app's settings as (app, key) → value in one store of
  the user's, in SQLite, declared by each app and checked by the
  launcher service, and reconciled with a declaration that changed
  ([unified settings](docs/unified-settings.md)). (P1)
- [x] The area `settings` of the system channel, and `Settings` in the
  TypeScript package and in `lib/wireos-c` of linux-ports. (P1)
- [x] The Settings app, with the permission `settingsEditor`. (P1)
- [x] The first settings: Notes, Calendar, Reminders, the system's
  text size, and the Terminal's font size and theme through its
  adapter and its system menu. (P1)
- [ ] **Settings…** in an app's system menu, which the system adds and
  which opens the Settings app at that app: a reserved item id, and a
  way for the service to open an app at a place in it. Not built in
  v0.8.0. (P2)
- [x] A string setting's field in the Settings app is inside the
  page's scroll view, where the web display neither drew nor focused
  the field of a choice among many: a clipped field's transform was not
  invertible, so it took no tap (ViewWire b449b01); the OpenRouter API
  key's field now takes a tap and a paste on an iPad. (P2)
- [ ] Keep the store in a file of each user's once users log in; today
  it is in memory and lasts as long as the connection. (P2)
- [x] Remove the system's text size from Settings › System: no app
  followed it. (P2)
- [ ] A zoom level in Settings › System, in place of the old text
  size, once
  [open question 11](docs/open-questions.md#11-what-of-unified-settings-is-not-decided)
  says how it combines with an app's own. (P3)
- [ ] The adapter formats `ini`, `json`, `environment`, and
  `arguments`, each when a port needs it; only `key-value` is
  built. (P3)
- [ ] What a change does to a port that runs and has no system
  channel: restart it, or send it a signal. The Terminal hears
  `settings.changed` itself and needs neither. (P3)
- [ ] Reminders' time of day for an alarm on a day, once Reminders has
  alarms. (P3)
- [x] A preview for each choice of an `enum`, a drawing as data in a
  frame of 4:3, which the Settings app shows as a grid of cards
  ([design decision 33](docs/design-decisions.md#33-a-choice-may-carry-a-preview-a-drawing-as-data-that-the-settings-app-draws-knowing-nothing-of-the-app)). (P1)
- [ ] Offer every one of Ghostty's 1,243 themes, not 27: previews for a
  choice of `enumFrom`, given a page at a time with `settings.choices`
  and drawn from each theme file by the port's recipe, with a search
  over the cards. `enumFrom` stays in the schema for it; Ghostty no
  longer uses it. (P3)
- [x] Add to the README's "inspired by" SunView's defaults database, in
  SunOS 3.0 (1986), and NeXTSTEP's defaults (1989), from which unified
  settings come. (P3)

## Website

- [x] A website at wireos.dev, beside the demo at demo.wireos.dev:
  what WireOS is, the tour, and links to the demo and the
  repositories, in the repository `wireos-dev.github.io`. Raised by the
  owner on 2026-12-29. (P2)
- [ ] Record the demo again once the field that changes an AI-generated
  app works, with `scripts/record.py`, in this order: generate an app
  on the home screen, change it with the field under it, have the
  model work in Calendar and in Reminders, then edit rich text in
  Notes. Cut the wait while OpenRouter writes the app, and put in its
  place one second that says how long it took, such as "3 minutes
  later". Put it in the `media` repository under a new name, and show
  it on the home page and in the README. The owner's order of
  2026-12-30, which replaces the ones before it. (P1)
