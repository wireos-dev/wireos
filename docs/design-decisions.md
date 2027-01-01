# WireOS Design Decisions

This document records decisions that have been made, with their rationale.
Questions not decided yet are in [open-questions.md](open-questions.md).

Each decision is numbered and dated with the day it was made.

## 1. Four repositories, and a repository may hold several apps

**Decided:** 2026-12-25; a fifth, `linux-ports`, added by
[decision 18](#18-ports-are-a-repository-of-recipes-and-their-sources-are-under-out).
`wireos-dev.github.io` and `media` came later, outside the system,
with no version

- `viewwire` is the library: the protocol, the display, the web display,
  and `viewwire-sdk`, which apps are written with.
- `wireos` is the system: the server, the launcher, the documents about
  the whole system, and the main CI. Security and AI features of the
  system go here.
- `builtin-apps` holds the apps that come with the system, first the
  calculator. `demo-apps` holds the apps that show what ViewWire can do:
  3D cards, controls, and list.
- All are public, under the MIT license, in the `wireos-dev` organization,
  so their names need no prefix.

**Rationale.** A library and a system change for different reasons and
have different readers. A repository per app would be many small
repositories today; only a large app, developed by its own people, needs
one.

## 2. The launcher stands between the display and every app

**Decided:** 2026-12-25

A display connects to the system, never to an app. Each app sends its
scene graph to the launcher, which embeds it in its own.

**Rationale.** Only something that sees every app's UI can validate it
and composite several apps on one screen. AI applications are expected
to merge the UIs of several apps into one, which a display connected to
each app separately could not do without application logic on the
device. It also keeps authentication in one place.

## 3. One process per user, and one per user and app

**Decided:** 2026-12-25

- A launcher process serves one user. It is a child of the server.
- An app process serves one user. It is a child of that user's launcher,
  so two users running the same app run two processes with different
  parents.
- No process serves several users with threads. Threads share memory, so
  a bug while serving one user could expose another.
- Threads within one user's process, for example to do blocking network
  or IPC I/O, are allowed; so is an event loop on one thread. Which to use
  is not decided
  ([open question 5](open-questions.md#5-how-does-a-process-wait-for-its-children-and-its-display)).
- Without authentication, each connection counts as a different user.

Details are in [Processes and sandboxes](multiprocess-sandbox.md).

## 4. Processes speak the ViewWire protocol over a socket pair

**Decided:** 2026-12-25

A parent is the display of its children: the server of a launcher, a
launcher of its apps. Messages travel over a Unix domain socket, each
with a length prefix. The parent creates a socket pair and starts the
child with one end as its standard input.

**Rationale and alternatives** are in
[Processes and sandboxes](multiprocess-sandbox.md#the-stream).

## 5. The registry of apps is compiled into the launcher

**Decided:** 2026-12-25

For now the launcher's list of apps is part of its code. An entry
records the app's repository, since the long-term goal is to build the
whole system from source. The revision to build was part of the entry at
first and is now in `world.lock`
([decision 8](#8-one-file-names-the-revision-of-every-other-repository)).
Adding and removing apps at runtime is planned (P2). An AI-generated
app is the one exception so far: it is added to the session's registry
while the system runs
([decision 35](#35-a-model-writes-an-app-from-a-description-which-is-built-offline-and-runs-as-an-untrusted-app-without-a-jit)).

## 6. Apps in other languages, Python first

**Decided:** 2026-12-25

The choice of language here is superseded by
[decision 11](#11-widgets-and-everything-above-them-are-written-in-typescript):
TypeScript, and no Python library. That only the core stays in Rust
still holds.

Only the core of WireOS is to stay in Rust. New apps should mostly be
written in languages with the libraries AI applications use. Python is the
likely first one, because Node is not wanted in the system yet; TypeScript
on Node is the likely long-term choice, for its ecosystem, including the
OpenClaw family. Running OpenClaw as an app in a container is a P1 goal.

## 7. Containers are the preferred isolation

**Decided:** 2026-12-25

Every process runs as the same Linux user today. The long-term preference
is a container per app, each from an image of its own, which also avoids
version conflicts between apps over shared libraries. It costs disk
space, which is plentiful, and memory, since apps in different images
cannot share a library's pages; runtimes such as Node make that worse.
This is an accepted trade-off. How to do it is
[open question 3](open-questions.md#3-how-are-apps-put-in-containers).

## 8. One file names the revision of every other repository

**Decided:** 2026-12-25

The four repositories depend on each other as a graph, not a tree: the
apps and WireOS use ViewWire, and WireOS uses the apps. At first each
edge was pinned where it starts: ViewWire's revision in three
`Cargo.toml` files and the apps' revisions in the launcher's registry.
Upgrading ViewWire then took a commit and a push in three
repositories, in order.

Now `world.lock` in this repository pins one commit of ViewWire and one
of each repository of apps, and nothing else pins a revision. The
apps' repositories follow ViewWire's main branch; when the system is
built, every app is compiled with the lock's ViewWire. An upgrade is
one commit here, made by `scripts/bump-world.sh`
([Building and running WireOS](building-and-running.md#revisions)).

- **Not git submodules.** They can express that WireOS contains the
  other three, but not that the apps depend on ViewWire, so the apps would
  still pin it themselves and the two could disagree. They also do not
  fit apps that will come as container images.
- **Not one repository**, which would need no pins at all and is the
  simplest while one person develops everything and the protocol still
  changes. The reasons for separate repositories
  ([decision 1](#1-four-repositories-and-a-repository-may-hold-several-apps))
  still hold.
- **Not always the latest commits**, without a lock: a running system
  could not be traced to its sources, and a push to another repository
  could break this one's CI with no commit here to point at.

**Consequence:** the apps that come with the system cannot each use a
different ViewWire. While the protocol may still have breaking changes
they have to agree anyway. An app that is not built from this lock, such
as one in a container image, brings its own SDK and has to agree with
the launcher on the protocol only.

## 9. The other repositories are checked out inside this one, once

**Decided:** 2026-12-25

Building from `world.lock` first used clones that the build script kept
for itself, next to the working checkouts, with an option to build from
those instead. Two copies of each repository, and the question of which
one a build had used, were more than the task needs.

Now there is one checkout of each repository, under `world/`, and it is
both: the place to work in and what is built. The build script requires
it to be at the pinned commit, or is told to build it as it is
(`--local`), or to reset it to the pinned commit (`--force`, which asks
first). All build artifacts, Cargo's output for all four repositories
included, are in `out/`, so that removing `out/` loses nothing and
`world/` holds nothing that can be regenerated
([Building and running WireOS](building-and-running.md)).

- The script never changes a checkout unasked, except to fast-forward
  one that is clean and only behind the lock.
- `world/` and `out/` are not part of this repository. `world/` is
  excluded from this Cargo workspace, since Cargo would otherwise take
  ViewWire's crates there for members of it.

## 10. Every repository is built and checked through three scripts

**Decided:** 2026-12-25

The script that builds the system used to build each app with Cargo
itself: it named the package, overrode ViewWire through Cargo's
configuration, restored `Cargo.lock`, and took the binary from Cargo's
output directory. None of that holds for an app in another language,
and apps in other languages are planned
([decision 6](#6-apps-in-other-languages-python-first)).

Now every repository has `scripts/build.sh DIR`, `scripts/check.sh`, and
`scripts/clean.sh`, and the scripts here call only those
([Building and running WireOS](building-and-running.md#what-every-repository-provides)).
Two things are passed down to every repository, both as environment
variables: `VIEWWIRE_DIR`, the ViewWire to build and check with, and
`VIEWWIRE_BUILD_ID`, the version of the system that is being built,
which the web display shows. What a repository does with them is up to
it; the apps ignore the second.

**Changed 2026-12-29**: a third is passed down to every repository,
`WIREOS_DIR`, this repository, whose `ts/` is the library `wireos` that
an app in TypeScript uses to talk to the system: the system channel,
the system menu, and `wireos/mcp`
([decision 28](#28-apps-are-mcp-servers-and-an-agent-reaches-them-through-a-system-service)).
A variable like `VIEWWIRE_DIR`, and not a package published to npm, so
that the apps are built with the library of the same commit as the
launcher service that answers them. Decided by the owner.

**Changed 2026-12-27**, for a repository of ports
([decision 18](#18-ports-are-a-repository-of-recipes-and-their-sources-are-under-out)).
More is passed down to it, and more of it is called, and this list is
all of it:

- `PORTS_WORK_DIR`, an environment variable: where the repository
  fetches and builds its sources, `out/linux-ports`.
- `DIR` of `scripts/build.sh DIR` is `out/` itself, not the stage
  directory that the other repositories build into: an image is
  replaced by the repository, one at a time, and one that is up to date
  is not built again
  ([decision 19](#19-a-port-is-built-in-a-container-image-and-run-from-its-root-file-system)).
- The names of the ports to build, as arguments after `DIR`:
  `scripts/build.sh out st`. `make-world.sh` takes them from the
  registry, `make-ports.sh` from its own arguments. With none, the
  repository builds every port it has. Arguments and not a variable,
  since a variable that is not set and one that is empty would have to
  mean different things.
- `scripts/build.sh --force DIR NAME...` builds ports that are up to
  date, and `scripts/build.sh --list DIR` prints each port and whether
  its image is built and up to date; `make-ports.sh` uses both.
- `scripts/port.sh unsaved`, which `make-clean.sh` and
  `make-distclean.sh` call before they remove `out/`, since only the
  repository can tell which work in its sources is saved.

`make-world.sh` still knows nothing of podman, of a recipe, or of what
makes an image up to date.

**Changed 2026-12-29**, for unified settings
([decision 31](#31-every-apps-settings-are-app-key-value-in-one-store-that-the-system-keeps)):
`scripts/build.sh DIR` of a repository of apps may put the declaration
of an app's settings in `DIR/settings/PROGRAM.json`, beside
`DIR/bin/PROGRAM`, and a repository of ports may put a port's in
`settings.json` of its image's directory, beside `manifest.toml`.
`make-world.sh` replaces `out/settings` as it replaces `out/bin`, and
reads nothing in either file: the launcher service does. Nothing more is
passed down.

- **Cost:** the few lines that make Cargo use `VIEWWIRE_DIR` are
  repeated in each repository in Rust, as `scripts/viewwire.sh`.
- **Not decided:** what an app that is not one file puts in the system
  ([open question 6](open-questions.md#6-what-does-an-app-that-is-not-one-file-put-in-the-system)).

## 11. Widgets and everything above them are written in TypeScript

**Decided:** 2026-12-26

[Decision 6](#6-apps-in-other-languages-python-first) left open where
Rust ends and which language comes first. Widgets in Rust under apps in
another language would put the language boundary where the two
interact most.

- **The boundary between languages is the protocol.** The protocol, the
  scene graph, the display, the server, and the part of the launcher that
  starts apps, validates what they send, and composites it stay in Rust.
  Widgets, layout, views, and apps are written in TypeScript.
- **One widget library, not one per language.** There is no Python
  library. An app that needs Python's libraries runs them in a process of
  its own and uses it through a protocol the system can see
  ([principle 2](philosophy.md#2-app-sandboxing-and-isolation)).
- **The Rust widgets get no bindings for other languages.** They are removed
  once the TypeScript ones replace them, and `viewwire-sdk` in Rust then
  ends at `SceneGraphApp`, the level of layers.
- **The design of the widgets stays**: `update` and `view`, messages as
  values, and views reconciled with a tree of widgets
  ([ViewWire's design decision 16](https://github.com/wireos-dev/viewwire/blob/main/docs/design-decisions.md#16-apps-describe-their-widgets-as-views-reconciled-with-the-widget-tree)).
  TSX is a way to write views. React itself is not used.
- **The library does not depend on one JavaScript runtime.** Which
  runtime the system's apps run on is
  [decision 14](#14-typescript-apps-run-on-bun-each-built-into-one-executable).

**Why the protocol.** The Rust widgets are shaped by Rust: views are
generic types, and widgets send messages instead of calling closures
because of the borrow checker. With bindings, every message would cross
the language boundary many times, since the view is rebuilt after each,
and a widget written in the app's language would get a callback for
every `measure` and `place`. The protocol is already Protocol Buffers,
already the process boundary, and already where the launcher validates
an app, so the language boundary and the trust boundary are one.

**Why TypeScript and not Python.**

- The widget library runs layout and reconciles views after every
  message. A JIT compiler is fast enough for that; CPython is about ten
  times slower, and dragging and long lists would show it first.
- The design ports almost line by line: an enum of messages becomes a
  union type that the compiler checks for exhaustiveness.
- TSX is the way of writing a UI that language models know best, and AI
  applications are expected to generate and combine UIs.
- Agents, MCP, and the SDKs of AI providers are at home in TypeScript,
  and OpenClaw is written in it. Python's lead is in machine learning
  libraries, which fit a process of their own.
- The widgets are about 6,400 lines without their tests, small enough to
  rewrite.

**Security.**

- The threat model does not change. An app is trusted by nobody
  ([Security](security.md#trust-model)), whatever it is written in, and
  what validates it is in Rust on the other end of its socket.
- Dependencies are the regression. `cargo-deny` audits everything
  today; npm packages come in deep dependency trees, may run install
  scripts, and have been hijacked more than once. So the widget library
  depends on nothing but the Protocol Buffers runtime; packages are
  installed from a lock file with hashes, without their install scripts
  and offline; and each repository's `scripts/check.sh` audits them.
- TypeScript's types are erased at runtime. What a display sends is
  untrusted input, and the library validates it in one place, for every
  app.
- Isolation becomes urgent. One compromised package in an app can read
  the files and memory of every other process today. An app with
  third-party dependencies should not run before apps are isolated; how
  much of [open question 3](open-questions.md#3-how-are-apps-put-in-containers)
  that needs is part of that question.

**Consequences.**

- The launcher's home screen was written with the Rust widgets, which
  go. The launcher is split
  ([decision 15](#15-the-launcher-is-a-service-and-an-app)).

**Measured since.** This was decided before any benchmark. An
[experiment](experiments/typescript-apps.md) has since built a small
library and two apps: a message costs about 0.2 ms on a screen of 1,000
widgets, which is not slower than the Rust widgets, and the apps run in
the sandbox unchanged. The cost is memory, 8 MiB for each process on
Bun against less than 1 MiB in Rust. One reason above proved weaker
than written: TSX loses the type of an app's messages unless the view
annotates it, so the library must make the type-checked way the easy
one.

| Alternative | Why not |
|---|---|
| Bindings from the Rust widgets to Python or TypeScript | The boundary would be where the two languages interact most; see above |
| The Rust widgets compiled to WebAssembly, called from TypeScript | The same boundary, with copying added |
| Python | Too slow for the library itself, no common way to write a UI as a tree, and optional typing bolted on |
| A library in each language | Two widget sets that drift apart, and twice the work for every widget |

## 12. Each app's process starts in a sandbox made by bubblewrap

**Decided:** 2026-12-26

A container for each app, from an image of its own
([decision 7](#7-containers-are-the-preferred-isolation)), is weeks of
work: building images from source, storing them, and a registry that
names them. Apps with third-party dependencies
([decision 11](#11-widgets-and-everything-above-them-are-written-in-typescript))
cannot wait for it, and what they need first is less: that an app cannot
read the files and the memory of other processes.

- The launcher starts each app with
  [bubblewrap](https://github.com/containers/bubblewrap), in its own
  user, PID, network, and IPC namespaces. The app sees a read-only
  filesystem with its own binary and the host's libraries, no other
  process, no network, and an empty environment
  ([Processes and sandboxes](multiprocess-sandbox.md#the-sandbox)).
- On Linux this is the default, and an app does not start without
  bubblewrap. `WIREOS_SANDBOX=none` disables it, for development, and
  is the default elsewhere.
- Images, resource limits, and network rules come later, as steps of
  their own ([Security](security.md#the-sandbox-step-by-step)).

**Rationale.**

- Bubblewrap execs the binary itself, with the file descriptors it
  inherited, so the app's standard input is still the socket
  ([decision 4](#4-processes-speak-the-viewwire-protocol-over-a-socket-pair)).
  Nothing changes in the apps or in the stream, which is what
  [Processes and sandboxes](multiprocess-sandbox.md#goals) requires of
  every step toward isolation.
- It needs no daemon and no root: it is one small binary that the
  launcher starts as it started the app, and that Flatpak relies on.
- It adds about 5 ms to an app's startup.
- An app that does not start without its sandbox cannot run unsandboxed
  by accident. Disabling the sandbox takes an explicit variable.

| Alternative | Why not |
|---|---|
| Podman or Docker now | They proxy standard input through a process of their own, so the socket would have to be a path mounted into the container, which the stream avoids; and they need the images this step does without |
| Creating the namespaces in the launcher | Code between `fork` and `exec`, which is unsafe in Rust, to do what bubblewrap does and has been reviewed for |
| Landlock and seccomp only | They restrict files and syscalls but leave the app able to see and signal other processes; seccomp is a later step on top |
| A Linux user for each app | Needs root to create users and to switch to them, and leaves the network and the process list shared |

**Consequences.** Running the system and its tests on Linux needs
bubblewrap, and a kernel that allows unprivileged user namespaces. An
app that needs the network, or persistent storage, cannot run in the
sandbox yet.

## 13. All repositories carry the version of the system

**Decided:** 2026-12-26

ViewWire had versions of its own, up to v0.2.3. The other three
repositories had none: their `Cargo.toml` said 0.1.0 and nothing was
tagged.

- **A version is a version of the whole system**: this repository at
  one commit, and the commits of the other repositories that its
  `world.lock` pins. Every repository gets that version in its own
  files and the tag `vVERSION`, so the same tag in all of them is a
  system that was built and checked together.
- **A release is a separate step**, `scripts/release-world.sh VERSION`
  ([Building and running WireOS](building-and-running.md#releases)).
  Updating the lock with `scripts/bump-world.sh` releases nothing.
- **A repository that did not change gets the new version too.**
- **The first such version is v0.3.0**, the next after ViewWire's v0.2.3.
- **This holds for the repositories in `world.lock`.** An app that is
  not built from the lock, such as one that comes as a container image,
  has versions of its own, and has to agree with the system on the
  protocol only
  ([decision 8](#8-one-file-names-the-revision-of-every-other-repository)).
  Protocol version negotiation is another matter, left until
  somebody runs such an app.
- **Each repository sets its own version**, with a fourth script that
  every repository has, `scripts/set-version.sh VERSION`, next to the
  three of
  [decision 10](#10-every-repository-is-built-and-checked-through-three-scripts):
  where a version is written depends on the language.
- **A changelog stays with what it describes.** ViewWire's is about the
  library, for those who write apps. This repository's is about the
  system, the apps that come with it included, whose repositories have
  none. Both are under the system's versions, and a release is refused
  until every changelog has an entry for it.

**Rationale.**

- The protocol still has breaking changes, so everything built from one
  lock must agree anyway (decision 8). Versions for each repository
  would say nothing that the lock does not, and somebody would have to
  keep a compatibility table.
- The lock already says what one system is made of. A version is a name
  for that, which a commit hash is not: it can be said, compared, and
  written in a changelog.
- The lock is updated several times a day. Were each update a version,
  a version would mean nothing.
- One person develops all four repositories.

| Alternative | Why not |
|---|---|
| A version for each repository, by its own changes | Four numbers and a compatibility table, while only one combination is ever built |
| A version only here, and none in the others | A reader of ViewWire or of an app could not tell which system a commit belongs to |
| A new version with every update of the lock | Too many to mean anything |
| A date as the version | Says nothing about breaking changes for apps, which will matter once others write them |

## 14. TypeScript apps run on Bun, each built into one executable

**Decided:** 2026-12-26

[Decision 11](#11-widgets-and-everything-above-them-are-written-in-typescript)
left open which JavaScript runtime the system builds and starts its
apps with. An [experiment](experiments/typescript-apps.md) benchmarked
Node and Bun.

- **An app in TypeScript is built with Bun into a single executable**
  (`bun build --compile`), which its `scripts/build.sh` puts in `bin`
  like any other app's binary.
- **Apps move to Bun's ahead-of-time compiler, `--aot`, once it is
  mature.** Bun 1.5 calls it experimental.
- **The widget library stays runtime-independent**, but for a small
  file that reads and writes the socket, so this choice can be changed.

**Rationale.** There is a process for every user and app
([decision 3](#3-one-process-per-user-and-one-per-user-and-app)), so
the cost per process decides how many users a machine serves.

| With 100 processes | Memory of each | Startup time, in the sandbox |
|---|---|---|
| Node, single executable | 17.0 MiB | 55 ms |
| Bun, single executable | 7.8 MiB | 37 ms |
| Bun, `--aot` | 4.0 MiB | 15 ms |

- Bun needs less than half of Node's memory, and with an AI provider's
  SDK loaded still little more than half.
- One file is what the launcher starts and what the sandbox lets an
  app see, so nothing else has to change
  ([open question 6](open-questions.md#6-what-does-an-app-that-is-not-one-file-put-in-the-system)).
- Handling a message takes the same time on both.
- `--aot` would halve the memory again, and has no JIT warm-up on the
  first messages, but an experimental compiler under every app is a
  risk not worth taking for it yet.

**Costs.**

- One company, Anthropic, decides Bun's future, where Node has a
  foundation and LTS releases. The library not depending on Bun is the
  mitigation.
- An executable is about 160 MB, since each bundles the runtime.
- No runtime restricts what an app may access; the sandbox does
  ([decision 12](#12-each-apps-process-starts-in-a-sandbox-made-by-bubblewrap)).

| Alternative | Why not |
|---|---|
| Node | Twice the memory for each process, and slower startup |
| Bun with `--aot` now | Experimental; it warns about a module that an AI provider's SDK uses |
| Bun or Node running the source | More memory and slower startup than one executable, and files for the app to find at runtime |
| Deno | Its team joined Cloudflare in October 2026, and the runtime gets only fixes for a year |

**Note, 2026-12-30.** An AI-generated app is not built into an
executable: it is one JavaScript bundle that runs on the Bun of the
generator's kit, which every such app shares, with `BUN_JSC_useJIT=0`
([decision 35](#35-a-model-writes-an-app-from-a-description-which-is-built-offline-and-runs-as-an-untrusted-app-without-a-jit)).
The apps that come with the system are still one executable each.

## 15. The launcher is a service and an app

**Decided:** 2026-12-26

The launcher is two binaries:

- The **launcher service**, in Rust and written with layers. It is each
  user's only trusted process: it starts every app in its sandbox,
  validates what each sends, gives each a slot, and draws what no app
  may draw on, the bar with the Home button.
- The **launcher app**, in TypeScript and written with widgets: the
  home screen, with its icons, its folder, and its particles. The
  service starts it first, in a sandbox like any app, and never closes
  it. Its slot is the whole screen, below every other app's.

**Why.**

- Widgets are written in TypeScript
  ([decision 11](#11-widgets-and-everything-above-them-are-written-in-typescript)),
  and the home screen is made of widgets. What starts and validates
  apps must stay small and in Rust.
- The home screen is the largest part of the launcher and the one that
  changes most. In a sandbox, a bug in it cannot reach a file, the
  network, or another app's layers.
- The launcher app draws below the other apps only. Nothing an app
  draws may cover another app, and the home screen is not an exception.

**Costs.**

- What crossed no boundary now does: opening an app is one animation of
  the home screen, drawn by the launcher app, and of the app and the
  copy of its icon, drawn by the service. The two are synchronized
  over [the system channel](system-channel.md).
- The particles no longer fly over an opening app. They burst behind
  it.
- The home screen chooses which app starts, so the launcher app still
  has to be trusted not to open what the user did not ask for. It has
  no dependencies but ViewWire's library and WireOS's own.

| Alternative | Why not |
|---|---|
| The whole launcher in Rust, with widgets kept in Rust for it alone | Two widget libraries to keep in sync, which decision 11 ruled out |
| The whole launcher in TypeScript | The process that starts and validates every app would run on a large runtime |
| The launcher app outside a sandbox, since it is ours | One way to start an app is simpler than two, and the sandbox costs nothing here |
| A layer above the apps for the launcher app, to keep the particles' burst | An app that draws over another |

## 16. An app asks the system through a system channel

**Decided:** 2026-12-26

An app that may make requests to the system has a second connection
to the launcher service, the **system channel**, beside the ViewWire
stream. It carries JSON-RPC 2.0. The requests an app may make are set
by its registry entry, as **permissions**, and an app without any has
no system channel. [The system channel](system-channel.md) has the
messages.

The launcher app is the first to use it, to list the apps and to open
one. It is not specific to the launcher app: storage, the network, and
calling another app are to come the same way.

**Why.**

- The ViewWire protocol is for drawing and input between an app and
  whatever shows it. Opening an app is neither, and is WireOS's, not
  ViewWire's.
- One place where every request of every app arrives is one place to
  check permissions, and later to show a user what an app requests.
- Apps are to talk to each other through explicit protocols, with MCP
  first
  ([principle 2](philosophy.md#2-app-sandboxing-and-isolation)).
  MCP's messages are JSON-RPC 2.0, so the channel can become MCP
  without changing the transport.

**Costs.**

- The launcher service parses JSON from apps, so a JSON parser is part
  of the trusted computing base.
- A second file descriptor to pass to a process, and a second stream
  that needs backpressure.

| Alternative | Why not |
|---|---|
| Messages in the ViewWire protocol | Puts WireOS's requests into a protocol that is not specific to any system |
| The app's standard output, and arguments | One direction only: the service could not notify the app that an app closed |
| Protocol Buffers, as on the ViewWire stream | Typed, and needs no parser, but would be replaced or duplicated when MCP comes |
| MCP in full now | A handshake, tools, and schemas for two methods |

## 17. The home app is replaceable, and the orchestrator is the default

**Decided:** 2026-12-27; the default changed by
[decision 26](#26-the-launcher-app-is-the-default-home-app-again)

The registry has several **home apps**, and the launcher service starts
one of them as the home screen, chosen when the service starts: the
environment variable `WIREOS_HOME` names it, `orchestrator`, the
default, or `launcher`. Any other value is an error at startup.

The **orchestrator** is a new home app, in `apps/orchestrator`. Its home
screen is a set of cards, each of its own color. One card is maximized
and takes most of the screen; the others are minimized in a column at
the left, each scaled down and rotated about the vertical axis with
perspective, as the windows at the side are in macOS's Stage Manager.
Tapping a minimized card swaps it with the maximized card.

The orchestrator is an experiment in UX. Its cards show fake data,
the input field below each card is a placeholder that takes no input,
since ViewWire has no text input yet, and it opens no app: its registry
entry has no permission, so it has no
[system channel](system-channel.md). The launcher app stays as it is,
is still built and tested, and is the home screen with
`WIREOS_HOME=launcher`.

**Why.**

- WireOS runs apps on a server, which is where long-running work can
  run: a research project, email monitoring, a travel plan, with their
  external memory. A grid of icons that open one app at a time is the
  interface of the systems WireOS would then only repeat, so the home
  screen is where another interface is tried first.
- The first step is the UX, before any agent is integrated. UI
  streaming makes such an experiment cheap: a home app is an ordinary
  app in a sandbox, and the perspective, the shadows, and the
  transitions are the display's.
- Choosing the home app at startup keeps the launcher app, with what
  its tests and its screenshots cover, while the default changes.

**Costs.**

- By default the demo opens no app until the orchestrator can: the
  calculator and the demo apps are reached only with
  `WIREOS_HOME=launcher`.
- Two home apps to build and to keep working. The orchestrator's
  binary is as large as any app's
  ([decision 14](#14-typescript-apps-run-on-bun-each-built-into-one-executable)).
- With the orchestrator, the service's bar, its slot for an open app,
  and the area `apps` of the system channel are not used.
- The layout for a narrow viewport, such as a phone in portrait, is not
  designed yet: the column is reduced to a strip so that nothing
  overlaps. What is intended is to switch cards as a phone's browser
  switches tabs, by swiping left and right.

| Alternative | Why not |
|---|---|
| Replace the launcher app | The orchestrator cannot open an app yet, and the system must still be able to |
| Cards inside the launcher app, as another screen of it | The launcher app has the permission `apps`; an experiment with fake data needs none, and is simpler to change, or to drop, as an app of its own |
| Choose the home app with a request on the system channel, at runtime | Needs a permission and a UI for it; an environment variable is enough for an experiment |

## 18. Ports are a repository of recipes, and their sources are under `out/`

**Decided:** 2026-12-27

Software written elsewhere becomes an app as a **port**
([open question 8](open-questions.md#8-does-wireos-need-ports-and-ports-of-android-apps)):
a directory in the
[linux-ports](https://github.com/wireos-dev/linux-ports) repository that
names an upstream repository and a commit, and holds the patches and the
files that make the software a ViewWire app, as a port of FreeBSD does.
The first is `st`, a terminal emulator, which the launcher app shows as
**Terminal**.

- **The repository holds recipes, not sources.** Upstream's source is
  fetched at the commit the recipe names, verified against its SHA-256,
  and patched, in a work directory. `world.lock` names the revision of
  linux-ports as it names every other repository, so the lock still
  fixes what the system is built from: the recipe fixes the rest.
- **The work directory is `out/linux-ports`**, with a port's source in
  `out/linux-ports/st/source`. Everything generated is under `out/`
  ([decision 9](#9-the-other-repositories-are-checked-out-inside-this-one-once)),
  and a source that is fetched and patched is generated. It is also
  worked in: a patch is made by committing in the source and saving the
  commits into the recipe. So `make-clean.sh` and `make-distclean.sh`
  ask the repository for work that is not saved, and stop if there is
  any.
- **The checkout is `world/linux-ports`**, beside `world/viewwire`, and
  not under `world/apps`: a repository whose name ends in `-ports` is a
  repository of ports.
- **A port is named `REPOSITORY/NAME` outside its repository**:
  `linux-ports/st` in the registry, as the argument of
  `scripts/make-ports.sh`, and in the paths `out/linux-ports/st` and
  `out/images/linux-ports/st`. A bare `st` is an error. Ports of other
  kinds, of Node or Android software, would be other repositories, each
  with an `st` of its own if it wants one.
- **Two scripts build ports.** `make-world.sh` builds the ports the
  registry names, with the rest of the system. `make-ports.sh` builds
  the ports it is given and nothing else, from the checkouts as they
  are, which is what working on a port needs.

**Costs.**

- A fifth repository, with scripts of its own to learn.
- The first build needs the network for more than the checkouts:
  upstream's repository, and what
  [decision 19](#19-a-port-is-built-in-a-container-image-and-run-from-its-root-file-system)
  downloads.
- `rm -rf out` removes work on a port that was not saved. Only the two
  scripts look first.

| Alternative | Why not |
|---|---|
| A fork of each upstream repository, in the organization | A fork hides what was changed in upstream's history, has to be rebased by hand for every release, and is one more repository for each port. A recipe shows the change as patches |
| Upstream's source committed into linux-ports | The repository would be mostly code that is not ours, and its history the history of copying it |
| The sources inside the checkout, in `world/linux-ports/work` | Generated files in a checkout that `make-distclean.sh` removes, and two places to clean. The scripts of linux-ports still use `work/` when the repository is not inside a WireOS tree |
| A bare name for a port, with the repository guessed | Stops being right with the second repository of ports, and every script and document would then change |

## 19. A port is built in a container image and run from its root file system

**Decided:** 2026-12-27

Each port has a container image of its own, built with podman from a
`Containerfile` in the recipe, on a base image that all ports share and
that pins Debian by digest and by a snapshot's date. The image holds the
libraries the software needs, which the machine that runs WireOS then
need not have. podman is a build tool only: the image is exported to a
directory, `out/images/linux-ports/st`, with `rootfs/` and a
`manifest.toml`, and the launcher service starts the app with
bubblewrap, as it starts every app
([decision 12](#12-each-apps-process-starts-in-a-sandbox-made-by-bubblewrap)),
with `rootfs/` as the app's `/`, read-only, in place of the machine's
`/usr`. The image's layout and the arguments are in
[linux-ports' docs/images.md](https://github.com/wireos-dev/linux-ports/blob/main/docs/images.md);
what the sandbox of such an app does and does not protect is in
[Security](security.md#an-app-from-a-container-image).

The registry says which of the two an app is: a program in `out/bin`,
or a port. This is the first answer to
[open question 6](open-questions.md#6-what-does-an-app-that-is-not-one-file-put-in-the-system)
and a step toward
[decision 7](#7-containers-are-the-preferred-isolation): the app's file
system is an image's, and its isolation is still bubblewrap's.

- **Images are built in place, not staged.** `make-world.sh` builds its
  programs into a stage directory and moves them over `out/bin` at the
  end. Images are not part of that: linux-ports replaces each image's
  directory by a rename, and leaves an image alone when the digest of
  its inputs, recorded in its manifest, has not changed. A build that
  changes nothing about a port takes a fraction of a second for it, and
  does not disturb a Terminal that is open.
- **An app from an image needs the sandbox.** With
  `WIREOS_SANDBOX=none` it is refused, with a message: without
  bubblewrap there is nothing to make the image the app's root.
- **The manifest is parsed strictly**: a line that is not
  `key = "value"`, a repeated key, a UID of 0, or a path that is not
  absolute is an error, and the app does not start.

**Costs.**

- Building a port needs podman, rootless, and the network the first
  time. `make-world.sh --without-ports` builds the system without
  ports; the Terminal then does not start.
- This is the one place where WireOS runs binaries it did not build
  from source
  ([principle 3](philosophy.md#3-everything-is-built-from-source)):
  the base image is Debian's packages, pinned.
- An app that is open keeps the files it has mapped when its image is
  replaced, and loses what it opens next.
- podman's storage, in the user's home directory, is not under `out/`
  and is not removed with it.

| Alternative | Why not |
|---|---|
| Build the port on the machine, against its libraries | The build would depend on what the machine has installed, and so would the app at runtime |
| Run the app with podman | A second sandbox with rules of its own, a daemonless runtime in the trusted path, and a start that takes several times as long. The launcher service already has one way to start an app |
| A static binary in `out/bin` | Works for `st`; a shell, its tools, and terminfo are files all the same, and GTK cannot be linked statically |
| Stage the images and swap them with `out/bin` | Every build would replace every image, and the files under every open Terminal |

## 20. A port in C speaks the protocol in generated C

**Decided:** 2026-12-27

A port written in C encodes and decodes ViewWire's messages itself,
with code generated from ViewWire's `.proto` files when the port is
built, by nanopb. There is no C ABI over the Rust library, and no
widgets in C: `st` draws with layers, a layer for each row and a text
layer for each run of cells
([the experiment](experiments/terminal-grid.md)). The reasons, and what
a port needs of the protocol, are in
[Ports of Linux software](ports.md#how-a-program-in-c-speaks-the-protocol);
the library is `lib/viewwire-c` of linux-ports.

- **Cost:** what the Rust library checks and the launcher service
  validates, a port in C has to get right by itself, and a change to
  the protocol can break a port without any compiler saying so until
  the port is built again. The `.proto` files are an input of every
  port's build, so it is.
- **Cost:** no widgets. A port draws what its toolkit draws.

| Alternative | Why not |
|---|---|
| A C ABI over `viewwire-sdk` | One more layer, a Rust toolchain in the build of every port, and written again for the next language |
| The port in a process of its own behind a proxy in Rust | Two processes for each app, and a second protocol between them |

## 21. The launcher service gives keys and the keyboard focus to the app in front

**Decided:** 2026-12-27

ViewWire sends a key to the app whose layer has the keyboard focus, and
an embedded app can only ask for the focus: the app that embeds it
decides. The launcher service embeds every app, so it decides, and its
rule is one line: **the app in front gets the keys**. That is the open
app, from the moment it is opened until Home is tapped, and the home
app while no app is open. The service asks the display for the focus
that the app in front asks for, and for none if it asks for none; a key
that arrives is passed to that app and to no other.

- An app that is closing gets no keys, though it is still drawn while
  it shrinks: what is typed after Home does not reach a shell.
- The launcher service keeps no key for itself. There is no shortcut
  for Home yet. The shortcuts of the app's own system menu are the app's,
  though the service picks their items
  ([design decision 25](#25-a-shortcut-is-a-key-of-a-system-menu-item-and-the-display-names-its-modifier)).

| Alternative | Why not |
|---|---|
| Send keys to every app that asked for the focus | A terminal behind the home screen would take what is typed |
| Let the display decide, by where the pointer last was | The app in front fills the screen below the bar; the bar takes no keys |

## 22. Each app runs in a cgroup of its own, with limits

**Decided:** 2026-12-28

A shell in the Terminal could fork until the machine had no process
left, allocate until the kernel's out-of-memory killer chose a victim,
which could be the server, and keep every core busy. So **each app runs
in a cgroup v2 of its own, with limits of memory, tasks, and CPU
time**, and the rlimits that need no cgroup: no core file, and a
bounded number of open files. The numbers are in
[Security](security.md#resource-limits).

**The server takes a delegated cgroup and arranges it itself.** It is
started in a cgroup that is delegated to it, moves itself into a child
`server`, and makes a child `launcher-N` for each launcher service, in
which the service moves itself into `service` and makes `app-N` for
each app. The child that is started writes its own PID to its cgroup's
`cgroup.procs` between fork and exec; closing the app writes
`cgroup.kill` and removes the cgroup. These are a few writes to the
cgroup file system for each app: no process is added, and no IPC.

- **Where the delegated cgroup comes from is the deployment's choice.**
  On a machine with systemd, `systemd-run --user --scope -p
  Delegate=yes` or a unit with `Delegate=yes`; in a container, a cgroup
  namespace it may write. WireOS needs systemd only to start, and talks
  to it not at all: `systemd-run` reaches the user's manager on its
  private socket, `$XDG_RUNTIME_DIR/systemd/private`, and needs no
  D-Bus session bus. podman, by contrast, looks for the session bus at
  `$XDG_RUNTIME_DIR/bus`, which a user manager whose `dbus.socket` is
  not started does not have, and so warns that it found no systemd
  user session on the same machine.
- **Without a delegated cgroup, the server refuses to start**, and so
  does the launcher service, unless `WIREOS_LIMITS=none` says to run
  apps without limits, as `WIREOS_SANDBOX=none` does for the sandbox. A
  deployment then never runs without limits because something was
  missing, and a developer without a user manager says so once.
- **An app is one unit.** `memory.oom.group` is set, so that what the
  out-of-memory killer chooses in an app, it kills all of; the
  launcher service then closes the app as any app that exits. Killing
  only the largest process, a command in the Terminal, would keep the
  shell, but would leave an app half alive in general.
- **The limits are the same for every app**, the Terminal included:
  the measurements showed no app near them.

| Alternative | Why not |
|---|---|
| `systemd-run --user --scope` for each app | A process and a round trip to the user's manager for each app, 10 ms; the manager must be reachable for as long as the server runs, not only when it starts; and the launcher service would have to ask the manager to stop a scope, since killing bubblewrap does not kill a process that `WIREOS_SANDBOX=none` left behind |
| `RLIMIT_NPROC` against fork bombs | It counts every process of the Linux user, which runs the server and every user's apps: one app could use up everyone's share |
| `RLIMIT_AS` against memory | The apps in TypeScript reserve far more address space than they use, and it counts nothing that is not in the process, such as a tmpfs |
| `clone3` with `CLONE_INTO_CGROUP` | Puts the child in its cgroup atomically, but the standard library does not use it, and calling it directly would be much more unsafe code than one `write` before exec |
| Start apps without limits when no cgroup is delegated, with a warning | A deployment would run without limits for want of a unit setting, which a warning in a log does not catch |

## 23. An app's system menu is data, and the system UI draws it

**Decided:** 2026-12-29

The Terminal needs settings, a font size and a theme, and other apps
will need system menus of their own. **An app describes its system menu as data, and
the system draws it.** The app sets its whole system menu with one request,
`menu.set`, which needs the permission `menu`; the launcher service
validates it, keeps it, and shows a menu button in the bar while the
app in front has one. When the user taps the button, the system menu is drawn
by a new app, the **system UI** (`apps/system-ui`), which picks an item
by a request of its own; the service checks the pick and tells the app
the item's id, with the event `menu.picked`
([the system channel](system-channel.md#the-area-menu)).

The owner chose that the system draws, and why: the drawing lives
today in a TypeScript app that the launcher service starts, and if
another app later takes over the whole screen, as the Dock and the
menu bar do on macOS, that code moves there. What an app sends stays
the same.

- **The system UI is an app, made of widgets.** The launcher service
  draws with layers only, never with widgets
  ([design decision 15](#15-the-launcher-is-a-service-and-an-app)),
  and a system menu is what widgets are for: rows, hover and pressed looks,
  check marks, keys. `make-world.sh` builds it like the home apps. The
  service starts it in a slot of its own, above every other slot and
  below the bar, before the home app, and never closes it; it is
  restarted if it exits.
- **The service decides what is on top, not the system UI.** The slot
  is hidden, with opacity 0, until the system menu is opened, so a system UI
  that draws when it should not is neither seen nor given a pointer
  event. The service shows it when the menu button is tapped and hides
  it when the system menu closes, whatever the system UI does.
- **The bar stays in the service.** The bar holds Home, which is what
  the user relies on to leave any app, and the service draws it with
  layers above the system UI's slot, which covers only the screen below
  it. While the system menu is open, Home closes the app and its system menu, and the
  menu button closes the system menu. Moving the bar into the system UI is the
  larger step that the owner's reason points to, and is not taken.
- **The system UI never talks to an app.** It has one permission,
  `systemUi`: it is sent the system menu of the app in front, as an event,
  with the app's name and color from the registry, and may say only
  which item was picked or that the system menu was dismissed. A pick names an
  id that the service looks up in the system menu it holds; an item that is
  disabled, or that is not there, is refused.
- **Only the app in front has a system menu.** That is the open app. No home
  app has the permission, and the system menu of one that had it would be
  dropped, since the home screen has no bar. An app that closes, or exits, loses its system menu at once, and
  an open system menu closes with it. An empty system menu is no menu.
- **While the system menu is open, the system UI has the keys**, as the app
  in front ([design decision 21](#21-the-launcher-service-gives-keys-and-the-keyboard-focus-to-the-app-in-front)):
  the arrows, Enter, and Escape work in the system menu, and nothing typed
  reaches the app. The app gets the keyboard focus back when the system menu
  closes. A pick closes the system menu, as on macOS.
- **A system menu is small and plain.** At most 64 items in at most 16
  groups, two levels deep; labels of at most 64 characters with no
  control and no bidirectional formatting characters; ids of ASCII
  letters, digits, `.`, `_`, and `-`. A group is a heading over its
  items, or a radio group, of which at most one is checked. There are
  no icons and no submenus yet. An item may have shortcuts
  ([design decision 25](#25-a-shortcut-is-a-key-of-a-system-menu-item-and-the-display-names-its-modifier)).
- **A port speaks it in C.** linux-ports has `lib/wireos-c`, a client
  of the system channel with a JSON parser of bounded depth, as it has
  `lib/viewwire-c` for the protocol
  ([design decision 20](#20-a-port-in-c-speaks-the-protocol-in-generated-c)).
  The channel reaches an app from an image as it reaches any app:
  bubblewrap keeps the descriptors it inherits.
- **Nothing is kept.** The Terminal's font size and theme are lost when
  it closes: an app has no storage yet, and its home is a tmpfs
  ([open question 9](open-questions.md#9-how-do-apps-share-a-users-home-directory)).

| Alternative | Why not |
|---|---|
| Each app, or each port, draws its own settings | Rejected by the owner. Every app would draw a menu of its own, in its own way, and a port of a Linux program would need a UI toolkit it does not have; the drawing could not move to another app later |
| A TypeScript host that embeds the port with `RemoteApp` and draws the system menu over it | Rejected. It adds a process and a hop to every frame of the Terminal, and makes a host that is trusted with another app's stream; the system menu would be the host's, not the system's |
| The launcher service draws the system menu with layers | The service is written with layers only, and a system menu with hover, keys, and radio groups is what widgets are for; it would also keep the drawing in the trusted service, where moving it to another app is harder |
| The system UI as one app that also draws the bar | The larger step: Home must keep working whatever an app does, and today the service draws it. It can be taken when the system UI takes the whole screen |
| The app sends a change to its system menu, an item at a time | The whole system menu is small, and a whole system menu cannot be left half changed: the service keeps one value, and the system UI draws it again |
| The system UI talks to the app directly | Each would have to trust the other. Through the service, the system UI sees only the app in front's system menu, and the app sees only the ids of its own items |

## 24. The Terminal is linux-ports/ghostty, and st stays unregistered

**Decided:** 2026-12-28

The Terminal is `linux-ports/ghostty`: Ghostty's terminal core,
libghostty-vt, under a front end of layers of the port's own. The
registry names it and no other terminal. **`linux-ports/st` stays in
linux-ports**, with its image tests, as the reference port: a smaller
program to compare with, and to try a change of the protocol on first.
The registry does not name it, so `make-world.sh` does not build it;
`make-ports.sh linux-ports/st` does.

- An image of st that an earlier build left in `out/images` is not
  removed; that is the item on images that the registry no longer
  names in [TODO.md](../TODO.md).
- What concerns the port alone, such as its front end in C, its keys,
  and its themes, is in its own
  [decisions.md](https://github.com/wireos-dev/linux-ports/blob/main/ports/ghostty/decisions.md);
  that an image's build may download what Debian does not have, pinned
  and verified, is a rule of linux-ports, in its
  [docs/images.md](https://github.com/wireos-dev/linux-ports/blob/main/docs/images.md#what-uses-the-network).

| Alternative | Why not |
|---|---|
| Both registered, st as a second terminal in the Demo folder | Two terminals on the home screen that differ in ways a user cannot see, two images built with the system, and the tests of the Terminal run twice |
| st as the Terminal, and ghostty in a folder | The port with scrollback in its core, the Kitty keyboard protocol, and a blinking cursor would be the one users do not find |
| st removed from linux-ports | The reference port, and the smaller of the two to try a change of the protocol on, would be lost with its tests |

## 25. A shortcut is a key of a system menu item, and the display names its modifier

**Decided:** 2026-12-28

The Terminal makes its text larger on Ctrl++, as Ghostty does on
Linux, but on a Mac the shortcut is Cmd++, and Ctrl+- is the shell's
`^_` there. An app in WireOS runs on Linux and cannot tell the
platform of the screen it is shown on; only the display can. **A
shortcut is a key of a system menu item, and the platform's modifier is the
display's to name.**

- **The display names the modifier.** ViewWire's `Capabilities` carry
  `shortcut_modifier`: Meta (Command) on macOS, iOS, and iPadOS, and
  Control elsewhere, or when the display does not say
  ([protocol](https://github.com/wireos-dev/viewwire/blob/main/docs/protocol.md#capabilities)).
  The web display tells it from `navigator.userAgentData.platform`, or
  else `navigator.platform`, and sends Cmd with `+`, `=`, `-`, `_`, and
  `0` to the app instead of leaving them to the browser, which it still
  keeps from zooming on them.
- **An item has keys, not a modifier.** An item of a system menu may have
  `shortcuts`, at most four keys of one character each, such as `=`
  and `+`, and no key is two items'
  ([the system channel](system-channel.md#the-area-menu)). The app says
  nothing of the modifier, so it need not know the platform.
- **The launcher service picks the item.** When the open app is in
  front with its system menu closed, a key down on its focused layer with the
  platform's modifier, without Alt or the other of Control and Meta, and
  one of an item's keys picks the item, as a tap in the system menu does: the
  app is told `menu.picked`. Shift is let be, since it is what makes `+`
  of `=` on many layouts. Neither the down nor the up reaches the app,
  even for an item that cannot be picked. While the system menu is open the
  keys are the system UI's, and so are its shortcuts.
- **On a Mac only Command.** Ctrl++ is not an alias there: Control is
  the terminal's on a Mac, as in Ghostty for macOS.
- **The system UI shows the first key** of an item, after the
  modifier, which the service tells it with the menu: `⌘=` or
  `Ctrl+=`. (Since v0.8.2 the modifier and the key are drawn apart, as
  a Mac's menus draw them, with the key in a column of its own and
  shown as people know it: `⌘ +` and `Ctrl +` for `=`, `−` for `-`.)

| Alternative | Why not |
|---|---|
| The display swaps Command for Control on a Mac | A terminal on a Mac needs Control as Control: Ctrl+C would become Cmd+C |
| Each app, or each port, asks the platform and matches its keys itself | Every app would need the platform and would match keys in its own way, and the system menu could not show the shortcut |
| The modifier written in the shortcut, such as `CmdOrCtrl+=` as in Electron | The same in the end, with a grammar to parse and validate; a key of one character and one modifier is all a system menu needs yet |
| Ctrl++ kept on a Mac too | Ctrl+- is `^_` to the shell, and Ghostty for macOS takes Command only |

- An app's keys that are shortcuts are given up for every platform: on
  Linux the Terminal's shell hears no Ctrl+=, as before.
- Shortcuts with Shift as their own, such as Cmd+Shift+Z, cannot be
  told from those without it yet.

## 26. The launcher app is the default home app again

**Decided:** 2026-12-29

The launcher app is the home screen that the launcher service starts
when `WIREOS_HOME` is not set, and `WIREOS_HOME=orchestrator` starts
the orchestrator. The rest of
[decision 17](#17-the-home-app-is-replaceable-and-the-orchestrator-is-the-default)
stands: both are home apps, chosen when the service starts, and the
orchestrator is unchanged.

**Why.** The owner chose it. The system gains apps that are to be used,
Calendar, Reminders, and Notes first, and the orchestrator cannot open
any. With the orchestrator as the default, none of them could be
reached without setting a variable, which is the cost decision 17
named.

- `scripts/start-world.sh --demo` still starts the launcher app, as it
  does by default now, and still refuses a `WIREOS_HOME` that names
  another home app.
- The experiment of the orchestrator goes on behind
  `WIREOS_HOME=orchestrator`, until it can open apps.

| Alternative | Why not |
|---|---|
| Keep the orchestrator as the default | The new apps could not be opened by default |
| Let the orchestrator open apps first | Needs a permission for it and a place for an open app among the cards, which are not designed |

## 27. An app that keeps data in memory runs until the launcher service ends

**Decided:** 2026-12-29

Calendar, Reminders, and Notes keep their data in memory: there are no
users yet, so there is no one to store it for. An app is stopped when
Home closes it, so its data would be gone each time. **An app whose
registry entry says so keeps running when it is closed**, hidden, and
the same process is shown again when it is opened, until the launcher
service ends, with the connection that started it.

The owner decided it as a workaround, not as the design: what is to
replace it is storage for each user once users log in
([open question 9](open-questions.md#9-how-do-apps-share-a-users-home-directory)),
and a server daemon that outlives a connection (see
[TODO.md](../TODO.md)).

- Only the apps that ask are kept; the others, such as the demos, are
  stopped as before. The Terminal asks too, at the owner's request: its
  shell and what it printed are the user's work, and are there when it
  is opened again. An app that ends by itself, as the Terminal does
  when its shell exits, is not kept.
- A hidden app gets no keys and no pointer events, and cannot take the
  screen: the app in front is still the one that was opened last
  ([decision 21](#21-the-launcher-service-gives-keys-and-the-keyboard-focus-to-the-app-in-front)).
- It is still in its cgroup, with its limits
  ([decision 22](#22-each-app-runs-in-a-cgroup-of-its-own-with-limits)),
  so a user's kept apps cost memory for as long as the connection.
- It can keep running what it was doing, such as an alarm's timer, and
  answer an AI agent's calls ([decision 28](#28-apps-are-mcp-servers-and-an-agent-reaches-them-through-a-system-service)).

| Alternative | Why not |
|---|---|
| Storage for each app now | Needs users, and the decision on how apps share a home directory |
| Keep every app | An app that keeps nothing gains nothing, and costs memory for as long as the connection |

## 28. Apps are MCP servers, and an agent reaches them through a system service

**Decided:** 2026-12-29

The native apps, Calendar, Reminders, and Notes first, are each an
**MCP server**: their operations, such as creating an event or
completing a reminder, are tools. **The client is an AI agent**, and it
reaches the apps through a system service, never directly: the
launcher service, for now, which already starts every app and sees all
that passes between them
([principle 2](philosophy.md#2-app-sandboxing-and-isolation)).

- **The library is in this repository**, in the TypeScript package
  `wireos`, as `wireos/mcp`: what an app uses to talk to the system,
  and AI features of the system are this repository's. It is to move
  to a repository of its own only when apps outside the system need it
  published.
- **It is written here, not taken from npm**: an app runs with no
  package but ViewWire's and this one
  ([decision 11](#11-widgets-and-everything-above-them-are-written-in-typescript)),
  and what an app's tools need is small. It speaks MCP's revision
  2026-07-28, which has no handshake: each request carries its version
  and the client's capabilities.
- **What an agent sends is untrusted**: a tool's arguments are checked
  against a subset of JSON Schema that the validator checks in full,
  and what a tool throws is shown to the agent only if the tool meant
  it to be.
- **Every object an agent refers to has a UUID**: each event, reminder,
  note, and folder, which the apps use as their own keys.
- Not decided yet: the transport between the service and an app, how
  an agent is started and given access, and what the user approves
  ([open question 10](open-questions.md#10-how-does-an-ai-agent-reach-the-apps)).

| Alternative | Why not |
|---|---|
| A repository `wireos-sdk` now | A fifth repository in `world.lock`, with its scripts and versions, for one package that only the system's apps use |
| The MCP SDK from npm | A dependency tree in every app, against the rule of decision 11 |
| An agent connects to each app directly | The system could not see, limit, or log what an agent does |


## 29. An installation is files under /opt/wireos and commands that register them

**Decided:** 2026-12-29

`scripts/install-world.sh` installs the system as a service of the
machine. **It writes files under `/opt/wireos` only**, and registers
what must be known elsewhere with the system's own commands: the
service with `systemctl link` and `systemctl enable` on the unit in
`/opt/wireos/system`. `scripts/uninstall-world.sh` is those commands
undone and `/opt/wireos` removed, and leaves nothing behind. What the service
writes at run time, such as the journal, is the service's data and not
the installation's; a reverse proxy is the administrator's.

- The files are root's and read-only to the service, which writes
  only to its private `/tmp`: an app that escaped its sandbox as `wireos` could not change
  the system that runs the next session.
- **The unit confines the server, and every app with it**, since a
  child inherits it: no capabilities, `NoNewPrivileges`, a user
  namespace of its own, a read-only
  file system, a private `/dev` and `/tmp`, a filter of system calls.
  It has `Delegate=yes`, as the cgroups of
  [decision 22](#22-each-app-runs-in-a-cgroup-of-its-own-with-limits)
  need. Each directive was tried against bubblewrap and the delegated
  cgroups, and each one left out is listed in the unit with what it
  breaks. `systemd-analyze security` rates its exposure 3.0, "OK".
- `MemoryDenyWriteExecute` is left out, though the apps run with it:
  Bun's JavaScript engine then has no JIT, and a loop measured 7 times
  slower. (Which loop was not recorded. The 2.2 times of
  [AI-generated apps](generative-apps.md#decided-no-jit), 436 ms
  against 202 ms, is another loop, with the JIT turned off by
  `BUN_JSC_useJIT=0`; how much slower code is without a JIT depends on
  the code.)
- The address is set when installing, `127.0.0.1:8080` by default,
  behind a proxy. There is no configuration file: one more file for
  the uninstallation to know about, for one setting.
- **Each installation is a version of its own**, in
  `/opt/wireos/versions`, and `/opt/wireos/current` links to the one
  that runs. Run again, the script copies the new version while the old
  one runs, moves the link, and restarts the service, so that the
  service is down for a restart only; the last 3 versions are kept, and
  `--rollback` goes back to the one before. Each version keeps the
  unit it was installed with, so that going back to a version installed
  with `--demo`, whose name ends in `-demo`, or without it, runs it as
  it ran. Each version holds the apps' executables, the images of the
  ports, and the generator's kit, some 2.4 GB, hence 3. Until v0.8.1 an
  upgrade replaced `/opt/wireos`, and there was nothing to go back to.
- **The model's key is the administrator's**, in
  `/opt/wireos/etc/openrouter.toml`, root's, mode 600, in a directory
  of mode 700, outside the versions, so that every upgrade and rollback
  shares it. The script makes it empty the first time and never writes
  it again, demo or not, and never copies the checkout's
  `.config/openrouter.toml`: a key is chosen for the machine, such as
  one with little money on it for a public demo, and a copy taken on
  each upgrade would put the builder's key on every machine installed
  from that checkout, or bring back one the administrator removed. The
  unit loads it with `LoadCredential=`, and with `SetCredential=` of the
  same name as its fallback, a TOML comment and no key: `LoadCredential=`
  alone fails the unit, with status 243/CREDENTIALS, when the file is
  not there, and with the fallback the service starts without a model
  and takes the key at the next restart once it is there.
- **The script makes the user `wireos`** the first time, with
  `useradd --system`: no home, no login shell, a group of its own. A
  distribution's package does the same for its service, in its
  `postinst` or with `systemd-sysusers` (Debian's caddy, postgresql,
  and redis), so it is what an administrator expects, and it takes a
  step out of the installation. An account already there, made by an
  administrator who keeps accounts in a directory service or under
  configuration management, is used as it is. The uninstallation
  leaves it, as packages leave theirs: removing one may leave files
  that it owns elsewhere without an owner, and a UID used again would
  own them. Until v0.8.1 the script made it and removed it; from v0.8.1
  the administrator made it, which made the README's steps longer, and
  v0.9 goes back to making it.

| Alternative | Why not |
|---|---|
| A package, `.deb` or the like | One for each distribution, with its own tools; the script does the same with the commands every systemd machine has |
| Copy the unit into `/etc/systemd/system` | A file outside `/opt/wireos`, which the uninstallation must know about; `systemctl link` makes a link that `systemctl disable` removes |
| The administrator makes the user before installing | One more step for everyone, for the few who keep accounts elsewhere, who can still make it first |
| The uninstallation removes the user | Files it owns elsewhere would be left without an owner |
| `DynamicUser=yes` in place of `useradd` | Its user and its files' owner change each time the service starts, and it implies options, such as `RestrictSUIDSGID`, that break bubblewrap |
| Versions under `/var/lib/wireos` | A second place for the installation, which `/var/lib` keeps for a service's data |
| The key copied from the checkout's `.config/openrouter.toml` | The builder's key on every machine installed from that checkout, a public demo's included; an upgrade would bring back a key the administrator removed |
| `LoadCredential=` only in a unit installed when the key is there | A key added after installing would need the script run again, not a restart |
| `ImportCredential=` | It reads `/etc/credstore` and the like, outside `/opt/wireos` |
| A `--prefix` other than `/opt/wireos` | The rule names one place, and the unit names its paths; a test needs the commands only, which `--print` gives |
| A container, as the ports are built | The server starts sandboxes and needs a delegated cgroup, which a container would have to be given; systemd gives both directly |

## 30. MCP travels on the system channel, and the launcher service merges the apps' tools

**Decided:** 2026-12-29

How an app that is an MCP server
([decision 28](#28-apps-are-mcp-servers-and-an-agent-reaches-them-through-a-system-service))
and the launcher service talk, which answers part of
[open question 10](open-questions.md#10-how-does-an-ai-agent-reach-the-apps).

- **The system channel carries MCP**, as it was built to grow into
  ([decision 16](#16-an-app-asks-the-system-through-a-system-channel)).
  An app that is an MCP server has the permission `tools`, and the
  service sends it MCP's requests, `tools/list` and `tools/call`, the
  other way from the app's own requests, with `id`s of the service's.
  The app answers each with one response. The framing, the length of a
  message, and the rate are those of the channel; a response that
  answers no request the service made stops the app, as other broken
  input does.
- **The service is one MCP server for the agent.** It answers
  `server/discover` itself (since
  [decision 41](#41-an-app-tells-the-agent-how-to-use-its-tools-in-mcps-instructions-which-the-model-is-given-as-the-apps)
  it asks the apps for their `instructions`), and `tools/list` with the tools of every app
  that has `tools`, each named with the app's program and a dot before
  the app's own name, such as `calendar.create_event`. A `tools/call`
  goes to the app the name begins with, under the app's own name, and
  the app's result goes back to the agent as it came.
- **An app that is not running is started for a call**, hidden, and is
  kept as a closed app that keeps running is
  ([decision 27](#27-an-app-that-keeps-data-in-memory-runs-until-the-launcher-service-ends)),
  until the service ends. `tools/list` starts every app that has
  `tools`. The user opening it later shows the same process.
- An app that does not answer within 30 seconds is answered for, with
  an error to the agent; its answer, if it comes later, is dropped.
- **The client is a test for now.** How an agent runs, which model it
  calls, and what the user approves are still open.

| Alternative | Why not |
|---|---|
| A socket for MCP beside the system channel | A second channel with the same framing, limits, permission, and log, for messages of the same JSON-RPC |
| One MCP server for each app, which the agent sees apart | The agent would find and address each app; one list, with the app in each name, is what the system gives and can log in one place |
| Only apps that are running answer | The agent could not reach Calendar until the user opened it in this connection |

## 31. Every app's settings are (app, key) → value, in one store that the system keeps

**Decided:** 2026-12-29 (a draft, for v0.8.0). **Changed** 2026-12-29,
as it was built: a port declares its settings in a `settings.json` of
its recipe, not in `port.toml`, and its adapter has no `on-change`.

A user's settings, for every app, are one store of **(app, key) →
value**, as SunView's defaults database (SunOS 3.0, 1986) and
NeXTSTEP's defaults (1989) were. [Unified settings](unified-settings.md) has
the design.

- **Declared, then set.** Each app declares its settings, with type,
  bounds, default, and title, in a file that comes with it: a JSON file
  that its repository's `build.sh` puts beside the program, or a
  `settings.json` of the same form in a port's recipe, which the build
  puts beside its image's manifest. The system checks every value
  against the declaration.
- **Values are JSON scalars**: booleans, numbers, and strings, so that
  each is one control, and a port's adapter can write it in any format.
- **Settings are the user's**, on the server, the same on every device
  the user connects from and in one store for every app. **The
  launcher service keeps it**, in SQLite, in memory until users log
  in, then a file of each user's.
- **A value is reconciled with the declaration as it is read**: a
  number is clamped into new bounds, a value the declaration no longer
  admits reads as the default, and the store keeps what the user set,
  so that nothing is lost when a declaration changes.
- **Native apps** read and set their own over the system channel, with
  the permission `settings`, and hear of changes.
- **Ports are adapted** by the `adapter` of their declaration: a file
  in one of a few formats, `key-value` first, which the service writes
  and binds read-only into the sandbox. An adapter is data: no recipe
  runs code to write its settings. A port that has a system channel
  hears a change as a native app does; one that has none gets it when
  it starts again.
- **A Settings app** of the system shows and changes every app's, with
  a permission no other app has, and restores an app's defaults at
  once. A port's own UI, such as the Terminal's system menu, sets the
  unified setting too.

| Alternative | Why not |
|---|---|
| Each app keeps its own settings | What every system has, and what this is meant to end: settings in many places and forms, which no one tool shows, and none for a port of Linux software |
| An app declares its settings over the system channel when it starts | The Settings app could not show an app that does not run, and a port does not speak the system channel |
| A JSON file for the store | Rewritten whole for each change, and torn by a crash mid-write; SQLite writes one row in a transaction |
| Any JSON value, objects and arrays too | No one control for it, and no form to write it into a port's file |
| A port's adapter as a script of its own | Code that the service would run for every start, outside the sandbox or in it; a few formats cover the files of the programs to port |
| A port's settings as `[[settings]]` in `port.toml` and the manifest, as the draft had them | Those files are `key = "value"` lines that a shell script reads; a list of settings would need a parser of TOML in the shell, and two forms of declaration two validators |


## 32. Rich text is tested end to end, in Chromium and WebKit

**Decided:** 2026-12-29

A rich text field is the browser's own `contenteditable`, edited with
its own commands, under a toolbar the app draws on the canvas, with
each change on its way to the app and each command on its way back
([ViewWire's design decision 31](https://github.com/wireos-dev/viewwire/blob/main/docs/design-decisions.md#31-text-fields-are-edited-by-the-displays-own-controls)).
What it does depends on the browser engine, the pointer, and the timing
of messages: on an iPad, a tap on Notes' toolbar did nothing after a
new note, since WebKit, with touch, took the selection out of the field
before the field heard of it; and a second tap did nothing before the
first command came back, since the toolbar's button was made anew
between two messages of one press. Neither shows in a test of the
display or of the app alone.

- **`scripts/test-rich-text.py` drives Notes in real browsers**, with
  Playwright: Chromium and WebKit, the engine of every browser on an
  iPad. It starts a server of its own on the system that
  `make-world.sh` built, and taps, types, pastes, and uses the
  shortcuts as a person does, with the pointer, with touch, and as on
  a Mac.
- **It checks what the app is given and what it keeps**, not the page's
  markup: the Markdown of the last change the display sent, decoded
  from the WebSocket, and the Markdown of the note opened again, which
  the display builds from what the app kept. It fails if the display
  built the content from the app's text while it was edited. Where
  markup matters, it checks that pasted and typed markup never becomes
  elements and that no script runs.
- **Races are made to happen**, in a slow variant: each message of the
  WebSocket waits a random time, in order, from a fixed seed, so that a
  failure happens again with the same seed; Chromium's CPU is slowed
  too.
- **Nothing in the display is there for the tests.** The script reads
  only what any page could: the DOM, and the messages on the socket.
- **It runs apart from `check.sh`**, as `screenshots.py` does: it needs
  browsers and takes minutes, half an hour on CI's runner. CI runs it
  after the checks once a day on main, and when a run is started by
  hand, not on each push, in a step that is allowed to fail until it
  has been seen to pass there.
- A failure that is known and not yet fixed is marked in the scenario,
  for its engine, and recorded in ViewWire's TODO list: it is reported,
  and does not fail the run.

| Alternative | Why not |
|---|---|
| Tests of the display's `rich` module in a headless browser, with `wasm-bindgen-test` | They test the field alone; both bugs above were in the timing between the field, the app, and the commands |
| A hook in the display that the tests call, such as one that reads the field's Markdown | Code in every display that only tests use, and a test of the hook rather than of what the app is sent |
| Chromium only | The bug that was reported happened only in WebKit, with touch |
| A real iPad | Not automatic; Playwright's WebKit with touch reproduced it |


## 33. A choice may carry a preview, a drawing as data that the Settings app draws knowing nothing of the app

**Decided:** 2026-12-29, for v0.8.1

A theme is known by its colors, not by its name, and the Terminal's
1,243 names, in a list or in its system menu, were hard to choose from.
A choice of an `enum` may now carry a **preview**, as Mac Terminal
shows its profiles, and the Settings app shows such choices as a grid
of cards, several in a row, the one chosen ringed, its title under
each.

- **The preview is data**: `enumPreviews` of the declaration, one for
  each value of `enum`, each a list of at most 16 elements, a `rect`
  or a `text`, in fractions of a frame of 4:3
  ([unified settings](unified-settings.md#previews)). The Settings
  app turns any such drawing into widgets. It has no code, string, or
  layout of a terminal's: what a terminal's preview shows, a prompt in
  its foreground and a listing in its ANSI colors, is the port's, which
  linux-ports generates from each theme's file.
- **Checked as the rest of a declaration**: every coordinate from 0 to
  1, a rect inside the frame, colors `#rrggbb`, texts of 1 to 32 bytes
  with no control character, sizes above 0 and at most half the
  frame's height, a font among `monospace`, `sans-serif`, and `serif`,
  and no field the service does not know; the file stays at most
  32 KiB, which fits in one message.
- **A curated list first.** The Terminal offers 27 themes the owner
  chose, an `enum`, rather than `enumFrom` of every file; all of them,
  with previews a page at a time, is in the [TODO](../TODO.md).
- **The system menu has no theme.** It keeps the font size, which a
  menu suits.

| Alternative | Why not |
|---|---|
| The app's own pane, embedded in the Settings app | The port would have to be started to show its settings, its UI is in C, the system has no mechanism to compose one app's views into another's, the panes would look unlike each other, and a pane could imitate the system's; kept as a possible later mechanism in [open question 11](open-questions.md#11-what-of-unified-settings-is-not-decided) |
| A picture of each choice, made by the app | The display cannot yet show a picture an app made; a picture is larger, and cannot be checked; a possible upgrade, in open question 11 |
| The Settings app drawing a terminal from a theme's colors | Terminal logic in the Settings app, which the owner refused: every app with a look to choose would add its own |
| Circles, paths, gradients | Not needed for a first preview; rects and text are enough to show colors and their pairing, and a smaller format is a smaller attack surface |

## 34. A model is reached by an agent process of the system's, and acts only through the launcher service's tools

**Decided:** 2026-12-29, for v0.9.0

How WireOS calls a large language model; [LLM integration](llm-integration.md)
has the design. It answers what
[open question 10](open-questions.md#10-how-does-an-ai-agent-reach-the-apps)
left open: where the agent runs, and what the user approves.

- **First, a prompt under the open app**: the system UI draws one prompt
  field under an app that has tools, Calendar, Reminders, and Notes,
  and the model reaches that app's tools and no other's. No assistant
  app yet.
- **A question of the model is answered in the same field**: a small
  conversation area above the field, over the app, shows the exchange,
  and the field asks for a reply; no dialog. The model's words appear
  only there, and an app's confirmation of a change only in the app.
  The field shows by animations of its layers that the model works or
  waits for a reply, and nothing moves while it is idle.
- **The agent is a process of its own**, in TypeScript, in a sandbox
  with a network and nothing of the machine: it holds the key, which
  comes on its standard input, calls the model through OpenRouter's
  chat completions with tool calling, which it checks the model
  supports, keeps one conversation for each app, and is the MCP client
  of the launcher service, which scopes each prompt to its app.
- **The app asks the user before a change**: a tool that changes or
  deletes data shows what it is to do in the app's own UI and answers
  the call when the user has chosen; one that only reads runs at once.
  Such a tool says so in its declaration, `dev.wireos/asksUser` in its
  `_meta`, and its calls are given 5 minutes.
- **The cost of each request**, as OpenRouter reports it, is shown under
  the field.
- **The settings are one TOML file**, `api_key`, mode 600 (the model
  was in it too, until
  [design decision 36](#36-the-model-is-a-setting-of-the-system-and-the-file-keeps-only-the-key)):
  `.config/openrouter.toml` in a checkout, and in an installation
  `/opt/wireos/etc/openrouter.toml`, root's, which the administrator
  writes and systemd gives the service with `LoadCredential=`
  ([decision 29](#29-an-installation-is-files-under-optwireos-and-commands-that-register-them)).
  A public demo started from a checkout has none unless `--with-model`
  asks for one; an installed one has the key its administrator put
  there, which is to be one with little money on it.
- **Bounds** other than a cap on rounds for one prompt come with an
  assistant that reaches every app.

| Alternative | Why not |
|---|---|
| An assistant app that reaches every app, first | More to decide at once: which app a request is for, bounds, and approval across apps; one app's tools under that app is the smallest journey that is useful |
| Each app draws its own prompt field | The same field in every app, and every app knowing of the model; the system UI draws it once for all |
| The launcher service calls the model itself | Text from the network that an event's notes can steer, an HTTP client, and TLS, in the one process that is trusted |
| The system UI asks before a change | The app is on the screen, knows best how to show its own change, and already runs the call |
| A dialog for the model's question | It would cover the app the question is about, and be mistaken for the app's own confirmation |
| Each model provider's own API | One client for each; OpenRouter reaches them all in one format |
| The key in an environment variable of the unit | The unit file is world-readable, and every child inherits the environment |
| The settings in `/etc/wireos` | A file outside `/opt/wireos`, which the uninstallation either leaves behind with the key in it or removes from under the administrator |

## 35. A model writes an app from a description, which is built offline and runs as an untrusted app without a JIT

**Decided:** 2026-12-30, for v0.9.0; the security proposals in
[AI-generated apps](generative-apps.md#security) are not decided

The user types what app they want in a field on the home screen, and a
model writes it; [AI-generated apps](generative-apps.md) has the design.

- **The field is the system UI's**, a pill near the bottom of the home
  screen, as a phone's search bar, whenever the generator's kit is
  built; without a key it is grayed out and says so. The service tells the system UI to draw it
  with `place: "home"`, and the prompt goes to the agent as a prompt of
  the kind `generate`. The launcher app knows nothing of it.
- **The model works through the launcher service's tools**, under the
  name `generator`: it writes files, builds and tries the app, and
  finishes. It is given a compact reference of ViewWire's widgets and
  the `wireos` package, with complete apps, which a test type-checks
  against the libraries.
- **The build is offline**: the native `tsc` and `bun build`, each in
  bubblewrap with no network, the kit read-only, no install, no macros.
- **The trial** runs the bundle in its sandbox, in a scene nobody sees,
  taps and types as the model asks, and answers with the screen as
  text.
- **An AI-generated app is an untrusted app**: bubblewrap, an app's limits,
  the permission `net` alone, its data in memory, for the session.
- **AI-generated apps run without a JIT**: `BUN_JSC_useJIT=0` for their
  process only, which a test verifies by the absence of writable and
  executable memory.
- **The internet is mediated**: `net.fetch`, answered by the service,
  which allows only hosts the app declared and the user allowed in a
  question the service draws itself, over the bar; the fetcher, a
  process of the system's with a network, fetches from public addresses
  only, and a picture is served on the WireOS origin.
- **The model is the system's setting**, the same as under an app
  ([design decision 36](#36-the-model-is-a-setting-of-the-system-and-the-file-keeps-only-the-key));
  until then it was configurable apart, `generator_model` in the file
  or `WIREOS_GENERATOR_MODEL`. A budget of $2 and 40 rounds a prompt (80 since 2026-12-31,
  [the experiment](experiments/round-cap.md)).
- **The user's location is SFO** until there is a real one.

| Alternative | Why not |
|---|---|
| The launcher app draws the field and relays the prompt | The launcher app is replaceable and untrusted; a field that starts code that runs on the server, and spends the owner's money, belongs to the system, as the prompt field under an app does |
| The model writes HTML for a web view | The display has no web view, and an app of the system is a ViewWire app; HTML would run on the user's device, not in the sandbox |
| The AI-generated app runs in the agent's process, or in the service | Untrusted code next to the key, or in the one process that is trusted |
| Installing packages from npm for the app | The network in the build, and code nobody chose |
| An AI-generated app with its own network | It could reach the server's network and send what it has anywhere; the fetcher refuses private addresses, and the user sees each host |
| A fetch of any host, without a question | A prompt-injected app could send its data anywhere |
| The JIT on, for speed | A JIT is the most common way from a bug in the engine to code execution, and the apps are untrusted; a UI does not need the speed |

## 36. The model is a setting of the system, and the file keeps only the key

**Decided:** 2026-12-30, for v0.9.0

Which model the agent asks is the user's choice, made in the Settings
app, Model under System, and not a line of `.config/openrouter.toml`.

- **A choice among models**: an `enum` of OpenRouter's IDs in the
  system's declaration, `crates/wireos-launcher/src/settings/system.json`,
  each with its title. GPT-6 Luna, `openai/gpt-6-luna`, then the cheapest, was
  the default first. A model was to be added once an experiment found it good
  enough at the agent's CUJs and at writing apps; on 2026-12-30 the owner asked for Claude
  Sonnet 5.6, Claude Opus 5.6, and Claude Fable 5.2, and OpenAI's models
  of like price, GPT-6.2 Sol (as Sonnet, $2 and $10 a million tokens)
  and GPT-6.3 Astra (as Fable, $8 and $40; OpenAI has none at Opus's $4
  and $20), the newest of each line on OpenRouter. They were added
  then, and still need that experiment ([TODO](../TODO.md)). DeepSeek
  V4.1 Flash, `deepseek/deepseek-v4.1-flash`, the undated ID, at $0.05
  and $0.24, cheaper than Luna's $0.10, was added on 2026-12-30 too, at
  the owner's request; GPT-6 Luna stayed the default. The experiment
  [the agent's models, and its cache](experiments/agent-models-and-cache.md)
  compared the two, once each: Luna made the same five apps for a third
  of DeepSeek's cost and passed 17 of 20 journeys against 15. Later
  on 2026-12-30 the owner made DeepSeek V4.1 Flash the default, for
  now, after an app that needs real arithmetic, the moon's phase for
  the next 7 days, came out right in 2 of DeepSeek's 3 apps and in none
  of Luna's 3 ([the experiment](experiments/agent-models-and-cache.md#the-moons-phase-an-app-that-needs-real-arithmetic)).
  DeepSeek finished 3 of 5 tries, so the default is to be weighed again
  as more is measured. The
  dearer models are not measured yet, and stay offered: the owner
  decided so on 2026-12-30, answering
  [open question 12](open-questions.md#12-what-of-the-llm-integration-is-not-decided).
- **A public demo offers GPT-6 Luna and DeepSeek V4.1 Flash** on the
  server's key, which every visitor spends, the two cheapest: the others
  are shown grayed out, "(unavailable in demo mode)", and the service refuses them, whatever the Settings
  app shows. There is no cap on what a demo spends beyond the bound of
  a prompt, the owner decided on 2026-12-30; its key is to be one with
  little money on it. With the user's own OpenRouter API key, which the Settings
  app gives for the connection and the service keeps in memory alone
  ([LLM integration](llm-integration.md#the-users-own-key)), every
  model can be chosen there too. Once users log in, that key is stored
  for the user, encrypted at rest, the owner decided on 2026-12-30; how
  is decided with the logins. A model chosen under a declaration that
  later dropped it reads as the default, as any choice does
  ([design decision 31](#31-every-apps-settings-are-app-key-value-in-one-store-that-the-system-keeps)).
- **One model for both fields**, the one under an app and the one that
  writes apps: two settings would ask the user a question that only
  experiments answer.
- **Named with each prompt**: the service reads the setting as it sends
  `agent.prompt`, which carries the model; `agent.start` carries the
  key alone. A change takes effect with the next prompt, in the agent
  that runs, and the field names the new model at once.
- **The file keeps what is secret or of the installation**: `api_key`,
  and `base_url` for another server of the API. A `model` or
  `generator_model` line in an older file is ignored, and the log says
  that the model is chosen in the Settings app.
- **A variable for experiments**: `WIREOS_OPENROUTER_MODEL` names a
  model in place of the setting, for both fields, so that
  `scripts/test-agent-cujs.py` and `scripts/test-generated-apps.py` can
  try a model that is not yet a choice. It replaces
  `WIREOS_GENERATOR_MODEL`, which was for writing apps alone. It is for
  development, not for an installation.
- **A choice of one is shown as its value**, at the end of its row,
  with nothing to tap.
- **Writing an app that fails is followed by a hint** at choosing
  another model in Settings › System; the system never retries with a
  stronger model by itself, which would spend more of the user's money
  than they chose.

| Alternative | Why not |
|---|---|
| Keep the model in the file | The owner edits a file that holds the key to change a choice that is the user's, and restarts the server for it to take effect |
| The file's `model` as an override of the setting | Two places that say which model, and the one in the file silently wins; the variables of experiments do that job and are named as such |
| A free text field for any of OpenRouter's IDs | A model that cannot call tools, or that does the CUJs badly, is one typo away; the choices are the models that experiments found good |
| A setting for each field | Twice the experiments before either can be chosen |
| Tell the agent the model as it starts, and start it again on a change | The conversations under the apps are lost, and the agent knows more than it needs |

## 37. An AI-generated app sees its runtime's libraries, and nothing else of `/usr`

**Decided:** 2026-12-30, for v0.9.0

An AI-generated app's sandbox binds, read-only and one file at a time,
the kit's Bun, the bundle, the ELF interpreter and the shared libraries
that Bun loads, and the loader's cache, `/etc/ld.so.cache`; not the
machine's `/usr`, `/bin`, `/sbin`, `/lib`, or `/lib64`. On a glibc
machine that is `ld-linux`, `libc`, `libm`, `libpthread`, and `libdl`:
no shell, no other program, no setuid file, no library Bun does not
load. Untrusted code is given as little of the machine as it can run
with. The owner asked for it after a glibc bug, there for some twenty
years, was found to let `sudo` give root: a setuid program, or a
library that only some other program loads, is attack surface an app
of a model's has no use for.

- **The list is resolved on the machine that runs the app**, by
  `crates/wireos-launcher/src/runtime_files.rs`: it reads Bun's
  interpreter from its `PT_INTERP` header, asks that interpreter with
  `--list`, as `ldd` does, with no environment, and keeps the answer
  until the file changes. The loader is the one program that decides
  what is loaded, so the list is what it loads, on any distribution,
  with no path of the build machine recorded; the cache is bound so
  that it finds each library where it listed it. A library that is not
  found stops the app with that message.
- **Time zones and locales need no file**: Bun carries ICU and its data,
  and formats a date in any zone without `/usr/share/zoneinfo`. The app's
  own zone is UTC, as it was, since `/etc/localtime` was never bound.
- **Tests**: `generated_files_tests` runs a hand-written bundle in the
  very sandbox and checks that it sees exactly those files, no program
  and no setuid file, formats dates in time zones, and talks over its
  socket; `runtime_files` tests the resolver.
- **Other apps and the build keep `/usr`** for now: apps of the system
  are trusted code, a port has its image, and the build runs `tsc` and
  `bun build`, which are the kit's, on sources it does not run. An
  image for each app ([open question 3](open-questions.md#3-how-are-apps-put-in-containers))
  is the general answer.

| Alternative | Why not |
|---|---|
| Keep `/usr` read-only | Python, Perl, `curl`, a shell, and every setuid program are code an escape needs no more than a `spawn` to run |
| Record the list when the kit is built, with `ldd` | The kit is built on one machine and may run on another, whose libraries are elsewhere; a stale list fails at the start, or binds a path that holds something else |
| A list of paths in the code | Distributions put the loader and libc in different places |
| Parse `ld.so.cache` and resolve the libraries in Rust | Reimplements the loader's search, and can disagree with it |
| A static Bun, or an image of its own | Bun is released linked to glibc; an image is the general plan for every app, not done yet |

## 38. A field under an AI-generated app changes it, from its files as they are, through the same tools

**Decided:** 2026-12-30, for v0.9.0

Under an open AI-generated app the system UI draws a field, "Change
this app…", where the user asks for the app to be changed, such as
"make the background yellow". Unlike the field under an app with
tools, where the model operates the app, here the model changes the
app itself; [AI-generated apps](generative-apps.md#changing-an-app) has
the design. The owner asked for it after Honu, an experiment two months
earlier, where it worked well.

- **The service keeps each app's source**: the generator keeps, for
  each AI-generated app it made, the files and the bundle of its last 8
  versions, the one that runs last, in memory and in its private work
  directory, for as long as the connection. Nothing of it outlives the
  connection, as the app does not.
- **A change starts from the version that runs**: the field's
  conversation has files of its own, which each prompt there resets to
  those of the version that runs, whatever a change that failed or was
  undone left. The prompt goes to the agent as a prompt of the kind
  `change`, with the app's name, icon, color, and hosts; the agent
  reads its files with the generator's `list_files` and `read_file`
  and gives them whole in the user's message, with the request. A
  message of the agent's channel is 64 KiB at most and an app's files
  128 KiB, so they are not carried in `agent.prompt` itself.
- **The same tools, build, and trial**: the generator's tools, the build
  with no network, the trial in the app's sandbox, and the same checks
  of the name, icon, color, and hosts at `finish`, but for the app's
  own name, which it may keep; `start_new_app` is refused there. The
  system prompt is a generation's, so that the reference in it is read
  from the provider's cache for both fields; each app's changes are one
  conversation in the agent, apart from the home screen's, with the
  model's reasoning kept across its prompts.
- **The new version takes the old one's place**: the same ID, place on
  the home screen, and permission `net` alone; the open app is stopped
  and started again in its slot, as the new version, and fades in. If
  the model does not finish, the old version runs on, and the
  conversation says "‹App› is unchanged", and that another model may do
  better, as for an app not written.
- **Hosts are asked about again unless still declared**: the user's
  answer about a host, allowed or refused, stays for the new version
  only if it still declares that host; a host it newly declares is asked
  about on its first fetch, as for a new app. A host is what the app
  may send its data to, so a change does not widen it unseen.
- **Undo**: an Undo button beside the field, while no change is made and
  there is a version before, asks `systemUi.undo`; the service puts that
  version back, by the same rules, and the conversation says so.
- **One build at a time**: a change is refused while another app is
  being written, "another app is being written: wait until it is done".
- **Data across versions is not kept**: an AI-generated app has no way
  to save, but its memory, which the old process takes with it. Keeping
  it needs a storage API first: [TODO](../TODO.md), "Keep an
  AI-generated app's data across a new version of it".

| Alternative | Why not |
|---|---|
| The home screen's field changes apps, as its second prompt already did | The user has to go home and name the app; the field under the app knows which it is |
| A change starts from what the conversation left | A change that failed or was undone leaves files that do not run, and the model would build on them |
| The files in `agent.prompt` | Over 64 KiB they do not fit in a message |
| A system prompt of its own for changes | Another prefix to cache: the reference is most of what is sent |
| Keep every grant of the old version | A change could add a host and send the app's data there without the user being asked |
| Ask about every host again | A change of color would ask again for the weather API the user allowed |
| The open app closes, and the user opens the new version | The user asked for a change of what they see |

## 40. The Terminal runs under a seccomp denylist after Docker's default profile

**Decided:** 2026-12-31, for v0.9.1

The Terminal runs a shell, and so any program of its image, with every
system call open to it but those the installed service's filter takes
away, which is the weakest point of security that the README warns
of. The owner asked on 2026-12-30 for a seccomp filter on it first,
one that still lets agents that need a shell, such as OpenClaw and
Hermes Agent, run.

- **A denylist, modeled on Docker's default profile.** What an
  ordinary program uses is allowed; what reaches parts of the kernel
  that only an administrator needs, or that have been the way into the
  kernel for exploits, fails with `EPERM`: loading kernels and modules,
  `bpf`, `perf_event_open`, `userfaultfd`, the keyrings, mounting by
  the old interface and the new, `unshare`, `setns`, and `clone` with a
  namespace's flag, `io_uring`, files by handle, the clock, swap,
  accounting, quotas, `reboot`, the kernel's log, `fanotify`, NUMA
  placement, I/O ports, and old calls that nothing current makes.
  `personality` takes the five values Docker allows, so that `setarch`
  and `uname` work and address space randomization cannot be turned
  off. [Security](security.md#an-app-from-a-container-image) lists
  each.
- **`clone3` fails with `ENOSYS`**, as if the kernel had none: its flags
  are in memory, which a filter cannot read, and glibc, musl, Go, and
  Rust's standard library then fall back to `clone`, whose flags it
  can.
- **A call of another architecture kills the process**: i386's, through
  `int 0x80` on x86_64, 32-bit Arm's on aarch64, and x32's. Their
  numbers differ, so the rules would read them wrong.
- **Written by hand as classic BPF**, in
  `crates/wireos-launcher/src/seccomp.rs`, some 70 instructions, each
  readable there; its tests run the program as the kernel would. The
  launcher service writes it into its private directory of mode 700,
  once a connection, and a shell opens it as descriptor 9 and `exec`s
  `bwrap --seccomp 9`, which installs it as the last step before the
  port's program starts, with `no_new_privs` set. Every process the
  shell starts inherits it, and none can take it off. Beneath it, an
  installed service's own filter still applies: a call passes only if
  both allow it.
- **For the ports alone, for now.** A port's image is a Linux system
  with a shell, so what it runs is not known in advance. The apps
  written for WireOS and AI-generated apps make few and known calls,
  and get an allowlist of their own later
  ([TODO](../TODO.md), "Step 5").

**What it breaks.** Checked in the Terminal's image, with and without
the filter: `bash`, pipes, jobs, `timeout`, `ps`, `top`, `htop`,
`btop`, `fastfetch`, `vim.tiny`, `less`, `watch`, `free`, `vmstat`,
`pmap`, `lsns`, `flock`, `mkfifo`, `nice`, `ionice`, `chrt`,
`taskset`, `prlimit`, `linux32`, `perl`, `tar` and `gzip`, `apt-cache`,
and `dpkg -l` behave the same; `dmesg`, `slabtop`, `lsblk`, `lscpu`,
`unshare`, `nsenter`, and `mount` fail either way, for want of a
privilege or of `/sys`. Only `setarch -R` fails that worked before.
Outside the image, Python's threads and processes, Bun with its JIT,
workers, and child processes, and `git` work under the same filter.
What a program outside the image loses, by what each is known to do
under Docker's profile, which denies the same calls; none of these is
in the image, and none was run:

| Program | What it does under the filter |
|---|---|
| `gdb` | Debugs; cannot turn off address space randomization, and says so |
| `perf`, `bpftrace`, BCC | Fail: no `perf_event_open`, no `bpf` |
| Node and others on libuv, liburing | `io_uring_setup` fails, and libuv falls back to threads; a program that needs `io_uring` fails |
| `bwrap`, `podman`, `unshare`, Chromium's sandbox, Flatpak | Fail, as they did already with `--disable-userns`; Chromium runs with `--no-sandbox` |
| CRIU, live migration of a process | Fails: no `userfaultfd` |
| `keyctl`, Kerberos with a kernel keyring, `pam_keyinit` | Fail, or fall back to files |
| `numactl`, a JVM with `-XX:+UseNUMA` | Fail to place memory |

| Alternative | Why not |
|---|---|
| An allowlist for the Terminal | A shell runs any program; a call left out breaks programs one at a time, as they are found, and agents that need a shell are what the Terminal is kept for |
| Docker's profile itself, read as JSON | It is written for `runc`, with rules by capability and kernel version; this one has the part that applies to a process with no capability, in 70 instructions |
| `libseccomp` or a crate that compiles rules | A dependency, and in C, for a program short enough to read whole; the kernel's own samples are written by hand |
| Installing the filter in the launcher service, before `exec` | Code between `fork` and `exec`, which is unsafe in Rust, to do what bubblewrap does already |
| Only the installed service's filter | It must allow what bubblewrap needs, mounting and namespaces among them, so every app may call them too |
| gVisor | A kernel in user space, against the same attack surface: a runtime to install and to keep up, for one app |

**Consequences.** A program in the Terminal that needs a denied call
fails with `EPERM`, as it would without the privilege, and most say
so. An agent that needs a shell runs under the same filter from an
image of its own
([open question 14](open-questions.md#14-how-do-agents-that-need-a-shell-such-as-openclaw-run)).
`tests/run-image.sh` of `linux-ports` starts an image without it, so
the image tests there do not check it; the launcher service's tests do.

## 41. An app tells the agent how to use its tools in MCP's `instructions`, which the model is given as the app's

**Decided:** 2026-12-31, for v0.9.0

An app's tools each have a description, but some of what a user of
the tools needs spans several of them: look the day up before adding
an event, or ask which reminders before making any. The journeys of
2026-12-31 ([Results](agent-cujs.md#2026-12-31-conversations)) showed
a model that booked over an event it had made itself, and one that
made up a list it should have asked for. The owner's rule: the system
prompt, which every app shares, stays general and is never tuned to
one app or one journey; but each app is its own MCP server, which
already offers its own API, and how to use that API is part of its
documentation. So an app may say it, as MCP's servers do, and every
app the same way.

- **MCP's own field.** An app declares its instructions as MCP's server
  `instructions`, which `server/discover` returns, in the revision
  2026-07-28 that the system speaks (`initialize` in earlier ones).
  With the `wireos` package, it is `instructions` in the `ServerInfo`
  of `new McpServer(...)`, beside the tools added to the same server.
  Calendar, Reminders, and Notes declare theirs so, and nothing of any
  app's text is in the agent or the launcher service.
- **The service relays `server/discover`** to the apps in scope, as it
  does `tools/list` (decision 30, which had it answered by the service
  alone). Scoped to one app, the app of a prompt, it passes on that
  app's `instructions` as they came, and so is that app's MCP server
  to the agent; for several, the app's follow its own line, each under
  its program. The rest of the result, the capabilities and the
  server's name, is the service's.
- **The agent asks with every prompt**, beside `tools/list`, and goes
  on without them if the request fails. It puts them last in the
  system prompt, after the system's rules, between
  `<app-instructions>` tags, after a line that says that the app wrote
  them, not the user or WireOS, and that they are followed on how to
  use the tools, as the tools' descriptions are, and never over the
  rules above. The tags are taken out of the app's text, so that it
  cannot end its frame. They stay the same from one prompt to the next,
  and so are read from the provider's cache with the rest of the
  system prompt.
- **At most 2048 characters** (`MAX_INSTRUCTIONS` of `wireos/mcp`,
  which refuses a longer text when the server is made, and
  `MAX_APP_INSTRUCTIONS` of the agent, which cuts one that came by
  another way): twice what the model is given of a tool's
  description, a few short paragraphs.
- **Untrusted, as a tool's description is.** What they can steer is the
  model of a prompt in that app, which reaches only that app's tools,
  which the app already controls, and whose changes the app asks the
  user about in its own UI. They cannot reach another app's prompt:
  the service sends a prompt's `server/discover` to its app alone.
- **What goes in them** is what any user of the app's tools needs, not
  what one journey checks.

**How it maps to MCP.** One to one: an app is an MCP server whose
`server/discover` carries `instructions`, and whose `tools/list`
carries the tools with their descriptions. If WireOS's apps are
reached over MCP from outside
([open question 26](open-questions.md#26-can-an-assistant-outside-wireos-such-as-groks-app-use-its-apps-over-mcp)),
an endpoint scoped to one app passes both on as they are, and one for
every app gives the merged form above, as an MCP gateway does.

| Alternative | Why not |
|---|---|
| The rules of each app in the agent's system prompt | The shared harness tuned to apps it knows, which an AI-generated app could not join; the owner's rule forbids it |
| A field of WireOS's own, in `tools/list`'s `_meta` or a message of the system channel | MCP has the field already; a second would break the mapping to MCP, and a client of MCP would never read it |
| Only in the tools' descriptions | A description is cut to 1024 characters, and says what one tool does, not which to call before another |
| The instructions as a user's message | They would move with the conversation and be trimmed with it, and read as the user's words |
| Instructions in the system prompt without a frame | An app's text could pose as the system's rules |

## 42. An app may link to a web page, which opens in a new window of the browser

**Decided:** 2027-01-01 by the owner, for v0.9.3

The owner asked for a link to WireOS's source on GitHub, at the bottom
right of the home screen over the photo, and, where a phone has no room
for it, in the Settings app under About; a tap opens it in a new window
of the browser. No app could open an address: an app draws only
layers, from a sandbox with no network, and the system channel has no
request for it. Of a request over the system channel, a layer of
ViewWire, or an element of the web display's page, the owner chose the
layer.

- **ViewWire's `link`.** A layer may have an `https:` address, as
  HTML's `<a>`, which the display opens in a new window or tab of the
  browser, with no opener and no referrer, when the layer is tapped
  ([ViewWire's design decision 41](https://github.com/wireos-dev/viewwire/blob/main/docs/design-decisions.md#41-a-layer-may-be-a-link-which-the-display-opens-in-the-browser)).
  It is opened in the handler of the press, which a browser requires of
  a page that opens a window, so the launcher service, which sees the
  press only after the display, cannot be asked in time: the link is
  the app's layer's, and the service passes it on with the rest.
- **Any app may set one.** The service checks each app's messages
  against a scene as the display would, so an app that sets any other
  address is stopped; an `https:` address passes, whoever sets it, an
  AI-generated app and a port included. Whether less trusted apps
  should be held back is
  [open question 27](open-questions.md#27-should-the-launcher-service-hold-back-links-from-apps-it-trusts-less).
- **What protects the user is the browser.** The new window is the
  browser's own, with its address bar and its warnings about unsafe
  sites, which no app can draw over, and none of the session's state:
  an app can make a label say one thing and link elsewhere, as any web
  page can, but the address shown is where the window went. An app
  learns nothing of whether the window opened.
- **The home screen's link** says GitHub, in a dark capsule at the
  bottom right: beside the system UI's field where there is room for
  it, as on a computer's screen, and else right above the field's
  strip. Narrower than `SOURCE_LINK_LEAST_WIDTH` of the launcher app's
  `layout.ts`, a phone's `PHONE_WIDTH` of 500, it is not drawn, and
  About has it. It fades with the home screen under an app.
- **About** is a page of the Settings app below the list of apps, on
  every screen: a sentence of what WireOS is, and a row, Source Code,
  whose whole area is the link.
