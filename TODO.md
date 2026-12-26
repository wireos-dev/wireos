# TODO

Planned work, grouped by area. `[x]` marks a done item, `[ ]` an open one.
Priorities: `(P1)` next, `(P2)` later, `(P3)` only if time allows.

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
- [ ] Let one user connect several displays to the same launcher process,
  once users can log in. (P2)

## Apps

- [ ] Run OpenClaw as an app in a container. (P1)
- [ ] Apps in TypeScript, on ViewWire's widgets written again in
  TypeScript; only the core of WireOS stays in Rust
  ([design decision 11](docs/design-decisions.md#11-widgets-and-everything-above-them-are-written-in-typescript)).
  The experiments under [TypeScript apps](#typescript-apps) come
  first. (P1)
- [ ] Add and remove apps while the system runs, instead of a registry
  compiled into the launcher. (P2)
- [x] Build every app from source at a locked revision of its
  repository. (P2)
- [ ] Let apps talk to each other with MCP. (P2)
- [ ] A web browser for automation: an app operates sites in a
  headless Chromium on the server, and shows the user a picture now and
  then. Needs a way to show a picture an app made, and the network in
  the sandbox
  ([open question 7](docs/open-questions.md#7-how-does-an-app-show-a-web-browser)). (P2)
- [ ] A web page the user works in, with AI beside it: a web view in a
  native display, which can read the page. Needs a native display
  first. (P3)

## Orchestrator

The home screen of cards
([design decision 17](docs/design-decisions.md#17-the-home-app-is-replaceable-and-the-orchestrator-is-the-default)).

- [x] The orchestrator as a demo of the UI design: cards of fake
  data, one maximized and the others minimized at the left, started by
  default, with the launcher app behind `WIREOS_HOME=launcher`. (P1)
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
- [ ] Have a language model write a small app against the library from
  its documents alone. (P2)
- [ ] Keep each app's executable small: about 160 MB each carries the
  runtime. (P3)

## Isolation

- [ ] Log in users. (P1)
- [x] Step 1: start each app in namespaces of its own, with bubblewrap:
  no files but its own program and the system's libraries, no other
  process, no network
  ([design decision 12](docs/design-decisions.md#12-each-apps-process-starts-in-a-sandbox-made-by-bubblewrap)). (P1)
- [ ] Step 2: limit the memory, the processes, and the processor time
  of each app and each user, with cgroups
  ([Security](docs/security.md#the-sandbox-step-by-step)). (P1)
- [ ] Step 3: run each app from an image of its own, built from
  source. (P2)
- [ ] Step 4: let an app reach the hosts its entry in the registry
  names, and no others, and give it storage for each user. (P2)
- [ ] Step 5: filter the system calls an app may make, with seccomp. (P2)
- [ ] Decide which Linux user each process runs as
  ([open question 2](docs/open-questions.md#2-which-linux-user-does-each-process-run-as)). (P2)

## Quality

- [x] CI: build the whole system and test the launcher and the apps. (P1)
- [ ] CI: compare screenshots of the whole system
  (`scripts/screenshots.py`). This repository holds the main CI;
  ViewWire keeps only the checks of its own library. (P1)
