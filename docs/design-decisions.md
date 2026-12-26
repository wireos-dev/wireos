# WireOS Design Decisions

This document records decisions that have been made, with their rationale.
Questions not decided yet are in [open-questions.md](open-questions.md).

Each decision is numbered and dated with the day it was made.

## 1. Four repositories, and a repository may hold several apps

**Decided:** 2026-12-25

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
scene graph to the launcher, which places it in its own.

**Rationale.** Only something that sees every app's UI can check it and
put several apps on one screen. AI applications are expected to merge the
UIs of several apps into one, which a display connected to each app
separately could not do without application logic on the device. It also
keeps authentication in one place.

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
- Without login, each connection counts as a different user.

Details are in [Processes and sandboxes](multiprocess-sandbox.md).

## 4. Processes speak the ViewWire protocol over a socket pair

**Decided:** 2026-12-25

A parent is the display of its children: the server of a launcher, a
launcher of its apps. Messages travel over a Unix domain socket with a
length before each. The parent makes a connected pair and starts the child
with one end as its standard input.

**Rationale and alternatives** are in
[Processes and sandboxes](multiprocess-sandbox.md#the-stream).

## 5. The registry of apps is compiled into the launcher

**Decided:** 2026-12-25

For now the launcher's list of apps is part of its code. An entry
records the app's repository, since the long-term goal is to build the
whole system from source. The revision to build was part of the entry at
first and is now in `world.lock`
([decision 8](#8-one-file-names-the-revision-of-every-other-repository)).
Adding and removing apps while the system runs is planned (P2).

## 6. Apps in other languages, Python first

**Decided:** 2026-12-25

The choice of language here is replaced by
[decision 11](#11-widgets-and-everything-above-them-are-written-in-typescript):
TypeScript, and no Python library. That only the core stays in Rust
still holds.

Only the core of WireOS is to stay in Rust. New apps should mostly be
written in languages with the libraries AI applications use. Python is the
likely first one, because Node is not wanted in the system yet; TypeScript
on Node is the likely long-term choice, for its tools, including the
OpenClaw family. Running OpenClaw as an app in a container is a P1 goal.

## 7. Containers are the preferred isolation

**Decided:** 2026-12-25

Every process runs as the same Linux user today. The long-term preference
is a container per app, each from an image of its own, which also keeps
apps from fighting over versions of shared libraries. It costs disk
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
Moving to a newer ViewWire then took a commit and a push in three
repositories, in order.

Now `world.lock` in this repository names one commit of ViewWire and one
of each repository of apps, and nothing else chooses a revision. The
apps' repositories follow ViewWire's main branch; when the system is
built, every app is compiled with the lock's ViewWire. Moving forward is
one commit here, made by `scripts/bump-world.sh`
([Building and running WireOS](building-and-running.md#revisions)).

- **Not git submodules.** They can say that WireOS contains the other
  three, but not that the apps depend on ViewWire, so the apps would
  still pin it themselves and the two could disagree. They also do not
  fit apps that will come as container images.
- **Not one repository**, which would need no pins at all and is the
  simplest while one person develops everything and the protocol still
  changes. The reasons for separate repositories
  ([decision 1](#1-four-repositories-and-a-repository-may-hold-several-apps))
  still hold.
- **Not always the newest commits**, without a lock: what a running
  system was built from could not be told, and a push to another
  repository could break this one's CI with no commit here to point at.

**Consequence:** the apps that come with the system cannot each use a
different ViewWire. While the protocol may still change incompatibly
they have to agree anyway. An app that is not built from this lock, such
as one in a container image, brings its own SDK and has to agree with
the launcher on the protocol only.

## 9. The other repositories are checked out inside this one, once

**Decided:** 2026-12-25

Building from `world.lock` first used clones that the build script kept
for itself, next to the checkouts that changes are made in, with an
option to build from those instead. Two copies of each repository, and
the question of which one a build had used, were more than the task
needs.

Now there is one checkout of each repository, under `world/`, and it is
both: the place to work in and what is built. The build script requires
it to be what the lock names, or is told to build it as it is
(`--local`), or to make it what the lock names (`--force`, which asks
first). Everything generated, Cargo's output for all four repositories
included, is in `out/`, so that removing `out/` loses nothing and
`world/` holds nothing that can be regenerated
([Building and running WireOS](building-and-running.md)).

- The script never changes a checkout unasked, except to fast-forward
  one that is clean and only behind the lock.
- `world/` and `out/` are not part of this repository. Cargo is told
  that `world/` is not part of this workspace, since it would otherwise
  take ViewWire's crates there for members of it.

## 10. Every repository is built and checked through three scripts

**Decided:** 2026-12-25

The script that builds the system used to build each app with Cargo
itself: it named the package, replaced ViewWire through Cargo's
configuration, restored `Cargo.lock`, and took the program from Cargo's
output directory. None of that holds for an app in another language,
and apps in other languages are planned
([decision 6](#6-apps-in-other-languages-python-first)).

Now every repository has `scripts/build.sh DIR`, `scripts/check.sh`, and
`scripts/clean.sh`, and the scripts here call only those
([Building and running WireOS](building-and-running.md#what-every-repository-provides)).
Two things are passed down, both in the environment: `VIEWWIRE_DIR`, the
ViewWire to build and check with, and `VIEWWIRE_BUILD_ID`, the version of
the system that is being built, which the web display shows. What a
repository does with them is its own business; the apps ignore the
second.

- **Cost:** the few lines that make Cargo use `VIEWWIRE_DIR` are
  repeated in each repository in Rust, as `scripts/viewwire.sh`.
- **Not decided:** what an app that is not one file puts in the system
  ([open question 6](open-questions.md#6-what-does-an-app-that-is-not-one-file-put-in-the-system)).

## 11. Widgets and everything above them are written in TypeScript

**Decided:** 2026-12-26

[Decision 6](#6-apps-in-other-languages-python-first) left open where
Rust ends and which language comes first. Widgets in Rust under apps in
another language would put the boundary between two languages where the
two talk most.

- **The boundary between languages is the protocol.** The protocol, the
  scene graph, the display, the server, and the part of the launcher that
  starts apps, validates what they send, and composes it stay in Rust.
  Widgets, layout, views, and apps are written in TypeScript.
- **One widget library, not one per language.** There is no Python
  library. An app that needs Python's libraries runs them in a process of
  its own and uses it through a protocol the system can see
  ([principle 4](philosophy.md#4-apps-talk-to-each-other-through-explicit-protocols)).
- **The Rust widgets are not bound to other languages.** They are removed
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
because of the borrow checker. Bound to another language, every message
would cross between the two many times, since the view is made anew after
each, and a widget written in the app's language would be called back for
every `measure` and `place`. The protocol is already Protocol Buffers,
already the boundary between processes, and already where the launcher
checks an app, so the boundary between languages and the security
boundary are one.

**Why TypeScript and not Python.**

- The widget library runs layout and reconciles views after every
  message. A JIT compiler is fast enough for that; CPython is about ten
  times slower, and dragging and long lists would show it first.
- The design ports almost line by line: an enum of messages becomes a
  union of types that the compiler checks for missing cases.
- TSX is the way of writing a UI that language models know best, and AI
  applications are expected to make and combine UIs.
- Agents, MCP, and the SDKs of AI providers are at home in TypeScript,
  and OpenClaw is written in it. Python's lead is in libraries for
  machine learning, which fit a process of their own.
- The widgets are about 6,400 lines without their tests, small enough to
  write again.

**Security.**

- What the system protects does not change. An app is trusted by nobody
  ([Security](security.md#trust-model)), whatever it is written in, and
  what checks it is in Rust on the other end of its socket.
- Dependencies are the step back. `cargo-deny` checks everything today;
  packages from npm come in deep trees, may run scripts when installed,
  and have been taken over more than once. So the widget library depends
  on nothing but the runtime of Protocol Buffers; packages are installed
  from a lock file with hashes, without their scripts and without the
  network; and each repository's `scripts/check.sh` audits them.
- TypeScript's types are gone at run time. What a display sends is
  untrusted, and the library validates it in one place, for every app.
- Isolation becomes urgent. One compromised package in an app can read
  the files and memory of every other process today. An app with
  packages from others should not run before apps are kept apart; how
  much of [open question 3](open-questions.md#3-how-are-apps-put-in-containers)
  that needs is part of that question.

**Consequences.**

- The launcher's home screen was written with the Rust widgets, which
  go. The launcher is split
  ([decision 15](#15-the-launcher-is-a-service-and-an-app)).

**Measured since.** This was decided before anything was measured. An
[experiment](experiments/typescript-apps.md) has since built a small library and
two apps: a message costs about 0.2 ms on a screen of 1,000 widgets,
which is not slower than the Rust widgets, and the apps run in the
sandbox unchanged. The cost is memory, 8 MiB for each process on Bun
against less than 1 MiB in Rust. One reason above proved weaker than
written: TSX loses the type of an app's messages unless the view names
it, so the library must make the checked way the easy one.

| Alternative | Why not |
|---|---|
| Bind the Rust widgets to Python or TypeScript | The boundary would be where the two languages talk most; see above |
| The Rust widgets compiled to WebAssembly, called from TypeScript | The same boundary, with copying added |
| Python | Too slow for the library itself, no common way to write a UI as a tree, and types that are added on |
| A library in each language | Two widget sets that drift apart, and twice the work for every widget |

## 12. Each app's process starts in a sandbox made by bubblewrap

**Decided:** 2026-12-26

A container for each app, from an image of its own
([decision 7](#7-containers-are-the-preferred-isolation)), is weeks of
work: building images from source, storing them, and a registry that
names them. Apps with packages from others
([decision 11](#11-widgets-and-everything-above-them-are-written-in-typescript))
cannot wait for it, and what they need first is less: that an app cannot
read the files and the memory of other processes.

- The launcher starts each app with
  [bubblewrap](https://github.com/containers/bubblewrap), in namespaces
  of its own for users, processes, the network, and IPC. The app sees a
  read-only file system with its own program and the machine's
  libraries, no other process, no network, and an empty environment
  ([Processes and sandboxes](multiprocess-sandbox.md#the-sandbox)).
- On Linux this is the default, and an app does not start without
  bubblewrap. `WIREOS_SANDBOX=none` turns it off, for development, and
  is the default elsewhere.
- Images, limits, and rules for the network come later, as steps of
  their own ([Security](security.md#the-sandbox-step-by-step)).

**Rationale.**

- Bubblewrap starts the program itself, with the descriptors it was
  given, so the app's standard input is still the socket
  ([decision 4](#4-processes-speak-the-viewwire-protocol-over-a-socket-pair)).
  Nothing changes in the apps or in the stream, which is what
  [Processes and sandboxes](multiprocess-sandbox.md#goals) asks of every
  step toward isolation.
- It needs no daemon and no root: it is one small program that the
  launcher starts as it started the app, and that Flatpak relies on.
- It adds about 5 ms to starting an app.
- An app that does not start without its sandbox cannot run unprotected
  by accident. Turning the sandbox off takes a variable that says so.

| Alternative | Why not |
|---|---|
| Podman or Docker now | They pass standard input on through a program of their own, so the socket would have to be a path mounted into the container, which the stream avoids; and they need the images this step does without |
| Making the namespaces in the launcher | Code between `fork` and `exec`, which is unsafe in Rust, to do what bubblewrap does and has been reviewed for |
| Landlock and seccomp only | They limit files and system calls but leave the app able to see and signal other processes; seccomp is a later step on top |
| A Linux user for each app | Needs root to make users and to change to them, and leaves the network and the list of processes shared |

**Consequences.** Running the system and its tests on Linux needs
bubblewrap, and a kernel that lets the user make user namespaces. An app
that needs the network, or to keep files, cannot run in the sandbox yet.

## 13. All repositories carry the version of the system

**Decided:** 2026-12-26

ViewWire had versions of its own, up to 0.2.3. The other three
repositories had none: their `Cargo.toml` said 0.1.0 and nothing was
tagged.

- **A version is a version of the whole system**: this repository at
  one commit, and the commits of the other repositories that its
  `world.lock` names. Every repository gets that version in its own
  files and the tag `vVERSION`, so the same tag in all of them is a
  system that was built and checked together.
- **A release is an act of its own**, `scripts/release-world.sh VERSION`
  ([Building and running WireOS](building-and-running.md#releases)).
  Moving the lock with `scripts/bump-world.sh` releases nothing.
- **A repository that did not change gets the new version too.**
- **The first such version is 0.3.0**, the next after ViewWire's 0.2.3.
- **This holds for the repositories in `world.lock`.** An app that is
  not built from the lock, such as one that comes as a container image,
  has versions of its own, and has to agree with the system on the
  protocol only
  ([decision 8](#8-one-file-names-the-revision-of-every-other-repository)).
  How two ends agree on the protocol is another matter, left until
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
  until every changelog describes it.

**Rationale.**

- The protocol still changes incompatibly, so everything built from one
  lock must agree anyway (decision 8). Versions for each repository
  would say nothing that the lock does not, and somebody would have to
  keep a table of which went with which.
- The lock already says what one system is made of. A version is a name
  for that, which a commit hash is not: it can be said, compared, and
  written in a changelog.
- The lock moves several times a day. Were each move a version, a
  version would mean nothing.
- One person develops all four repositories.

| Alternative | Why not |
|---|---|
| A version for each repository, by its own changes | Four numbers and a table of which fit together, while only one combination is ever built |
| A version only here, and none in the others | A reader of ViewWire or of an app could not tell which system a commit belongs to |
| A new version with every move of the lock | Too many to mean anything |
| A date as the version | Says nothing about whether a change breaks apps, which will matter once others write them |

## 14. TypeScript apps run on Bun, each built into one executable

**Decided:** 2026-12-26

[Decision 11](#11-widgets-and-everything-above-them-are-written-in-typescript)
left open which JavaScript runtime the system builds and starts its
apps with. An [experiment](experiments/typescript-apps.md) measured Node and
Bun.

- **An app in TypeScript is built with Bun into a single executable**
  (`bun build --compile`), which its `scripts/build.sh` puts in `bin`
  like any other app's program.
- **Apps move to Bun's ahead-of-time compiler, `--aot`, once it is
  mature.** Bun 1.5 calls it experimental.
- **The widget library stays free of any one runtime**, but for a small
  file that reads and writes the socket, so this choice can be changed.

**Rationale.** There is a process for every user and app
([decision 3](#3-one-process-per-user-and-one-per-user-and-app)), so
what one process costs decides how many users a machine serves.

| With 100 processes | Memory of each | Time to start, in the sandbox |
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
- `--aot` would halve the memory again, and has no slow first
  messages, but an experimental compiler under every app is a risk not
  worth taking for it yet.

**Costs.**

- One company, Anthropic, decides Bun's future, where Node has a
  foundation and releases with long-term support. The library not
  depending on Bun is the answer to that.
- An executable is about 160 MB, since each carries the runtime.
- No runtime limits what an app may reach; the sandbox does
  ([decision 12](#12-each-apps-process-starts-in-a-sandbox-made-by-bubblewrap)).

| Alternative | Why not |
|---|---|
| Node | Twice the memory for each process, and a slower start |
| Bun with `--aot` now | Experimental; it warns about a module that an AI provider's SDK uses |
| Bun or Node running the source | More memory and a slower start than one executable, and files for the app to find at run time |
| Deno | Its team joined Cloudflare in October 2026, and the runtime gets only fixes for a year |

## 15. The launcher is a service and an app

**Decided:** 2026-12-26

The launcher is two programs:

- The **launcher service**, in Rust and written with layers. It is the
  one process for each user that is trusted: it starts every app in its
  sandbox, validates what each sends, gives each a slot, and draws what
  no app may draw on, the bar with the Home button.
- The **launcher app**, in TypeScript and written with widgets: the
  home screen, with its icons, its folder, and its particles. The
  service starts it first, in a sandbox like any app, and never closes
  it. Its slot is the whole screen, below every other app's.

**Why.**

- Widgets are written in TypeScript
  ([decision 11](#11-widgets-and-everything-above-them-are-written-in-typescript)),
  and the home screen is made of widgets. What starts and checks apps
  must stay small and in Rust.
- The home screen is the largest part of the launcher and the one that
  changes most. In a sandbox, a mistake in it cannot reach a file, the
  network, or another app's layers.
- The launcher app draws below the other apps only. Nothing an app
  draws may cover another app, and the home screen is not an exception.

**Costs.**

- What crossed no boundary now does: opening an app is one movement of
  the home screen, drawn by the launcher app, and of the app and the
  copy of its icon, drawn by the service. The two are told of each
  other over [the system channel](system-channel.md).
- The particles no longer fly over an opening app. They burst behind
  it.
- The home screen chooses which app starts, so the launcher app still
  has to be trusted not to open what the user did not ask for. It uses
  no packages but ViewWire's library and WireOS's own.

| Alternative | Why not |
|---|---|
| The whole launcher in Rust, with widgets kept in Rust for it alone | Two widget libraries to keep alike, which decision 11 ruled out |
| The whole launcher in TypeScript | The process that starts and validates every app would run on a large runtime |
| The launcher app outside a sandbox, since it is ours | One way to start an app is simpler than two, and the sandbox costs nothing here |
| A layer above the apps for the launcher app, to keep the particles' burst | An app that draws over another |

## 16. An app asks the system through a system channel

**Decided:** 2026-12-26

An app that may ask the system for something has a second connection
to the launcher service, the **system channel**, beside the ViewWire
stream. It carries JSON-RPC 2.0. What an app may ask is in its entry in
the registry, as **permissions**, and an app without any has no system
channel. [The system channel](system-channel.md) has the messages.

The launcher app is the first to use it, to list the apps and to open
one. It is not made for the launcher app: storage, the network, and
calling another app are to come the same way.

**Why.**

- The ViewWire protocol is for drawing and input between an app and
  whatever shows it. Opening an app is neither, and is WireOS's, not
  ViewWire's.
- One place where every request of every app arrives is one place to
  check permissions, and later to show a user what an app asks for.
- Apps are to talk to each other through explicit protocols, with MCP
  first
  ([principle 4](philosophy.md#4-apps-talk-to-each-other-through-explicit-protocols)).
  MCP's messages are JSON-RPC 2.0, so the channel can become MCP
  without changing what carries it.

**Costs.**

- The launcher service parses JSON from apps, so a JSON parser is part
  of what is trusted.
- A second descriptor to pass to a process, and a second stream to keep
  from filling.

| Alternative | Why not |
|---|---|
| Messages in the ViewWire protocol | Puts WireOS's requests into a protocol that has nothing of one system in it |
| The app's standard output, and arguments | One direction only: the service could not tell the app that an app closed |
| Protocol Buffers, as on the ViewWire stream | Typed, and needs no parser, but would be replaced or doubled when MCP comes |
| MCP in full now | A handshake, tools, and schemas for two methods |

