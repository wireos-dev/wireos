# Processes and sandboxes

This document describes how WireOS is split into processes, how they talk
to each other, and how apps are isolated. The processes are in place,
and so is the first step of the sandbox.

## Goals

- An app that crashes, hangs, or misbehaves affects only itself.
- An app can be written in any language and built in its own repository.
- The system sees every app's UI before the display does.
- Each step toward isolation, such as separate Linux users or containers,
  can be added later without changing the apps.

## The processes

```
 device                 server (one machine)
┌─────────┐ WebSocket ┌────────┐ stream ┌──────────┐ stream ┌──────────────┐
│ display │◄─────────►│ server │◄──────►│ launcher │◄──────►│ launcher app │
└─────────┘           └────────┘        │ service  │◄╌╌╌╌╌╌►│              │
                                        │ (1/user) │ system └──────────────┘
                                        │          │ channel
                                        │          │ stream ┌─────┐
                                        │          │◄──────►│ app │
                                        │          │◄──────►│ app │
                                        │          │        └─────┘
                                        │          │ system ┌─────────┐ HTTPS
                                        │          │◄╌╌╌╌╌╌►│  agent  │◄─────► OpenRouter
                                        │          │channel └─────────┘
                                        │          │        ┌─────────┐ HTTPS
                                        │          │◄╌╌╌╌╌╌►│ fetcher │◄─────► public hosts
                                        └──────────┘        └─────────┘
```

| Process | How many | What it does |
|---|---|---|
| **server** | One | Serves the web display's files over HTTP, accepts WebSocket connections, and starts a launcher service for each. Relays messages between the WebSocket and the launcher service without parsing them |
| **launcher service** | One per user | Starts and stops the launcher app and the user's apps, each in a sandbox, validates what each sends, and embeds each one's scene graph in its own. Draws the bar with the Home button, which no app can draw on, and answers an app's requests over its system channel. The `wireos-launcher` binary, in Rust, written with layers |
| **launcher app** | One per user | The home screen: the photo behind it, the icons, the folder. An app like any other, in TypeScript, except that the service starts it first, never closes it, and lets it request that an app be opened. The `launcher` binary |
| **orchestrator** | One per user, in place of the launcher app | The home screen that `WIREOS_HOME=orchestrator` starts: cards of fake data, one maximized and the others minimized at the left. It is started first and never closed, as the launcher app is, but has no system channel and opens no app. The `orchestrator` binary |
| **system UI** | One per user | Draws the system menu of the app in front, over the app and below the bar, when the user taps the bar's menu button; the prompt field under an app with tools, with its conversation; and the home screen's field that writes AI-generated apps. An app in TypeScript, made of widgets, started with the home app and never closed; its slot is shown while it has a field or a system menu to show, lets presses through where it draws nothing, and it never talks to another app. The `system-ui` binary ([design decisions 23](design-decisions.md#23-an-apps-system-menu-is-data-and-the-system-ui-draws-it) and [34](design-decisions.md#34-a-model-is-reached-by-an-agent-process-of-the-systems-and-acts-only-through-the-launcher-services-tools)) |
| **app** | One per user and app | Runs one app for one user. An AI-generated app is one too, whose bundle runs on the generator's Bun |
| **agent** | One per user, from the first prompt | Holds the OpenRouter key, asks the model, and calls the open app's tools, or the generator's, through the launcher service. No app: it draws nothing, and its standard input is a system channel. The `agent` binary, in TypeScript ([LLM integration](llm-integration.md)) |
| **fetcher** | One per user, from the first fetch | Fetches for apps with the permission `net`, from public addresses only, and writes pictures again as PNG. The `wireos-fetcher` binary, in Rust ([AI-generated apps](generative-apps.md#the-internet)) |
| **build and trial** | While an AI-generated app is written | `tsc` and `bun build`, run by the launcher service on what the model wrote, and the bundle started in a scene nobody sees, for the model to try ([AI-generated apps](generative-apps.md#how-an-app-is-made)) |

The launcher app and the orchestrator are the **home apps**. A
launcher service starts one of them, the one that the environment
variable `WIREOS_HOME` names when the service starts: `launcher`,
the default, or `orchestrator`
([design decisions 17](design-decisions.md#17-the-home-app-is-replaceable-and-the-orchestrator-is-the-default)
and [26](design-decisions.md#26-the-launcher-app-is-the-default-home-app-again)).
The diagram and the rest of this document show the launcher app. With
the orchestrator, the box at the right has no dashed arrow, and no app
is opened. The diagram leaves out the system UI, which is one more
child of the launcher service, with a stream and a system channel, and
the build and the trial of an AI-generated app. The agent and the
fetcher are children of the launcher service too, with a network in
their sandbox, which no app has.

A launcher service is a child of the server, and the launcher app and
every other app are children of their user's launcher service. Two users
running the same app therefore run two processes with different parents.
Why the launcher is two binaries is
[design decision 15](design-decisions.md#15-the-launcher-is-a-service-and-an-app).

There is no authentication yet, so each WebSocket connection counts as
a different user, and a launcher service lives as long as its
connection.

No process serves several users with threads. Threads share memory, so
a bug while serving one user could expose another; users are isolated
by processes. Within one user's process, threads for blocking I/O are
allowed ([design decision 3](design-decisions.md#3-one-process-per-user-and-one-per-user-and-app)).

## One protocol at every level

Each solid arrow in the picture carries the same
[ViewWire protocol](https://github.com/wireos-dev/viewwire/blob/main/docs/protocol.md).
To its children, a parent is the display:

- The launcher service is an ordinary ViewWire app. It does not know that
  a server and a WebSocket sit between it and the display.
- An app is an ordinary ViewWire app too, and so is the launcher app. It
  builds a scene graph as if it had a whole display the size of its slot,
  and does not know that it is embedded.

So the same app binary could be shown by anything that speaks the
protocol, and nothing in the protocol is special to WireOS.

### The stream

Between two processes on the server, messages travel over a Unix domain
socket. Each message is one protocol envelope (`AppToDisplay` or
`DisplayToApp`), preceded by its length in bytes as a 32-bit little-endian
integer. A length over 16 MiB closes the connection.

The parent creates a socket pair and starts the child with one end as
its standard input. A socket is bidirectional, so the child reads and
writes on that one file descriptor. Its standard output and standard
error stay free for logs.

| Alternative | Why not |
|---|---|
| A socket with a path that the child connects to | Any process that can reach the path can connect, so the parent would have to authenticate the peer. A pair has exactly two ends. It may be needed for containers, though ([open question 3](open-questions.md#3-how-are-apps-put-in-containers)) |
| Standard input and output as two pipes | A stray `print` in an app would corrupt the stream |
| Passing the file descriptor at another number | Needs code that runs between `fork` and `exec`, which is unsafe in Rust; standard input needs none |
| Handing the WebSocket itself to the launcher service | Its state after the HTTP upgrade lives in the server's memory. Relaying messages is simpler, and keeps HTTP and TLS concerns out of the launcher service |

### The system channel

The dashed arrow is not ViewWire's. An app whose entry in
[the registry](#the-registry-of-apps) has a permission gets a second
socket, as its file descriptor 3: the **system channel**, on which it
sends requests to the launcher service and receives events from it, as
JSON-RPC 2.0. The launcher app has the `apps` permission: it requests
the list of apps and that one be opened, and is notified when an app
opens, closes, and is gone. The Terminal and Notes have `menu`: each sets its system menu,
and is told which item the user picked. The system UI has `systemUi`:
it is sent the system menu to draw, and says what was picked, and the
prompt fields' conversations, and sends what the user typed. Calendar,
Reminders, and Notes have `tools`: they are MCP servers, whose tools the
agent calls through the service. Apps with settings have `settings`, and
the Settings app `settingsEditor`. An AI-generated app has `net` alone:
it fetches through the system. An app without
a permission has no file descriptor 3. [The system channel](system-channel.md) has the messages,
and [design decision 16](design-decisions.md#16-an-app-asks-the-system-through-a-system-channel)
the reasons.

## What the launcher service does with an app

The launcher service gives each running app a **slot**: one of its own
layers, the size of the app's window. Its screen, from the bottom:

| Layer | Whose |
|---|---|
| The launcher app's slot, the whole viewport | The launcher app draws the home screen in it, and nothing above it |
| The copy of the open app's icon, which grows into the app as it opens and shrinks back as it closes | The service draws it, from the registry's color and face for the app and the icon's rectangle as the launcher app reported it |
| The open app's slot, below the bar | The app |
| The bar, with the app's name, the Home button, and the menu button while the open app has a system menu | The service |
| The system UI's slot, beneath the bar on the screen, hidden while it has no field and no system menu to show | The system UI, which draws the open app's system menu in it, the prompt field under the open app, and the home screen's field |
| A notice, the demo's or why an app cannot open, while it shows | The service |
| The question whether an app may reach a host, while it shows | The service |

- **Layers.** An app numbers its layers itself. The service remaps
  every layer ID of an app to one it chooses, and rewrites each
  operation. An app can therefore only name layers it created; it cannot
  touch the service's layers or another app's. The app's root becomes the
  slot's only child.
- **Validation.** The service validates an app's transaction, with the
  same code the display uses, before forwarding it. An invalid transaction is
  dropped, and the app is stopped. Without this, the display would reject
  the app's operations together with the service's own that travel in the
  same transaction.
- **Input.** The display does the hit testing: it reports which layer
  a pointer is over. The bar and the copy of the icon are the
  service's; while a system menu is open, the system UI gets the pointer
  events below the bar; the open app gets those inside its slot, in
  the slot's coordinates; everything else goes to the launcher app. A
  pointer stays captured by whatever it went down on. Gesture events go to the app whose layer they name, with
  the app's own layer IDs. An app's viewport is its slot's size.
- **Keys.** The app in front has the keyboard: the open app, from the
  moment it is opened until Home is pressed, and the home app while no
  app is open, and the system UI while a system menu is open, which gives the
  keys back when it closes. An app asks for the keyboard focus on one
  of its layers;
  the service asks the display for the focus of the app in front and
  of no other, and passes each key to that app alone. An app that is
  closing gets no key, though it is still drawn
  ([design decision 21](design-decisions.md#21-the-launcher-service-gives-keys-and-the-keyboard-focus-to-the-app-in-front)).
- **Capabilities and text sizes.** Every app is sent the display's
  capabilities, its features, density, and font metrics, right after
  its viewport when it starts, and again whenever the display sends new
  ones. A report of a text's size goes to the app whose layer it names,
  with the app's own layer ID, and to no other, as a gesture event does
  ([ViewWire's design decisions 26 and 28](https://github.com/wireos-dev/viewwire/blob/main/docs/design-decisions.md#26-the-display-sends-what-it-has-unasked-and-names-its-features)).
- **Lifetime.** Opening an app starts its process; closing it kills the
  process and removes its layers, unless the app's registry entry keeps
  it running: then it is hidden, gets no key or pointer event, and the
  same process is shown again when it is opened, until the service
  ends ([design decision 27](design-decisions.md#27-an-app-that-keeps-data-in-memory-runs-until-the-launcher-service-ends)).
  If the process exits or its stream
  breaks, the app closes as if the user had pressed Home. The launcher
  app is started with the service and never closed: if it exits, or its
  system channel closes, the service restarts it, and after three
  restarts in ten seconds shows a plain message in its place. The
  system UI is restarted the same way, without the message; a system menu
  that was open closes. An app that is open keeps running through all
  of it. An app that closes takes its system menu with it.

### No process is left behind

Every process that the server or a launcher service starts is stopped
and collected when what started it is done with it, so that neither a
process nor a zombie is left, however the service ends:

| How it ends | What stops the apps |
|---|---|
| An app is closed, ends, or is stopped for what it did | Its process is killed and waited for, so that it is reaped, and everything left in its cgroup is killed with `cgroup.kill` |
| The display goes | The server closes its socket to the launcher service, which then ends by itself: it drops every app it holds, the open one, the kept ones, the home app, and the system UI, and each is stopped as above. The server waits up to two seconds for it, kills it if it has not ended, reaps it, and kills everything left in its cgroup |
| The launcher service is killed, and drops nothing | Each app's bubblewrap is started with `--die-with-parent`, so the kernel kills it with the service, and with it the app's PID namespace; and the server reaps the service and kills everything left in its cgroup |
| The server ends | Each launcher service reads its display's end of the stream, which closes, and ends as above; a server that is killed leaves them to the same `--die-with-parent` and to the cgroup it was given, which systemd stops with the unit or the scope |

The tests see that a kept app is stopped with the service, and that a
process link reaps the process it stops.

One more process on the path adds a hop to every event. Scrolling and
dragging are unaffected, since the display moves the layers locally
([direct manipulation](https://github.com/wireos-dev/viewwire/blob/main/docs/direct-manipulation.md)).
Opening an app now includes starting a process, which is yet to be
benchmarked.

## The registry of apps

The launcher service has a list of the apps it can start, compiled into
it. Each entry has:

| Field | What it is |
|---|---|
| Name, color, and face | What the home screen shows for the app, and what the service draws the copy of its icon from. The launcher app gets them with `apps.list` |
| Program | The file name of the app's binary, which is also the `id` the launcher app requests it by |
| Kind | How the app is started: as a program, the binary of that name beside the service's own; from a container image, that of the port the entry names, such as `linux-ports/ghostty` for the Terminal ([below](#an-app-from-a-container-image)); or, for an AI-generated app, `Generated`, as its bundle on the generator's Bun |
| Repository | Where the binary or the port is built from, in keeping with [building everything from source](philosophy.md#3-everything-is-built-from-source) |
| Folder | The folder the app's icon is kept in on the home screen, if any |
| Permissions | The areas of [the system channel](system-channel.md#permissions) the app may use: `apps`, `menu`, `systemUi`, `tools`, `settings`, `settingsEditor`, and `net`. Of the apps a user can open, the Calculator and the demos have none |

The home apps have entries too: the launcher app's, with the `apps`
permission, and the orchestrator's, with none. They are not among the
apps a user can open, so `apps.list` does not list them and `apps.open`
rejects them.

`wireos-launcher --list-apps` prints a line for each entry, the home
apps' included: the program, the repository, and the kind, `program`
or `image` with the port.

```
calculator https://github.com/wireos-dev/builtin-apps program
ghostty https://github.com/wireos-dev/linux-ports image linux-ports/ghostty
```

`scripts/make-world.sh` builds every app in it: the home apps from this
repository, and the others at the revision of their repository pinned
in `world.lock`
([Building and running WireOS](building-and-running.md#revisions)). The
service starts a binary from its own directory, or from
`WIREOS_APPS_DIR`, and an image from `images` beside that directory,
`out/images`, or from `WIREOS_IMAGES_DIR`. The list grows at runtime
by AI-generated apps alone: each launcher service keeps a copy, to
which an app that a model finished is added, or in which it is
replaced, for that connection, and the launcher app is told with
`apps.changed`.

## The sandbox

Separate processes protect apps from each other's crashes, not from a
malicious app. So the launcher service does not exec an app's binary
itself, a home app's included:
it starts [bubblewrap](https://github.com/containers/bubblewrap), which
creates namespaces and starts the binary in them
([design decision 12](design-decisions.md#12-each-apps-process-starts-in-a-sandbox-made-by-bubblewrap)).

| The app | In the sandbox |
|---|---|
| Files | A read-only rootfs that holds the binary, as `/app/NAME`, the host's `/usr`, `/lib`, `/lib64`, `/bin`, `/sbin`, and `/etc/ld.so.cache`, `/proc`, and a `/dev` with the usual devices. No home directory, no `/tmp`, nothing of other apps or users. Nothing is writable |
| Processes | Its own and its children's. It cannot see, signal, or trace another |
| Network | None: a loopback interface that is down |
| Environment | Empty |
| Users and capabilities | The launcher service's user, with no capabilities, and no way to create another user namespace |
| The stream | Unchanged: the app inherits bubblewrap's standard input, so it reads and writes the same socket |
| The system channel | File descriptor 3, inherited the same way, for an app with a permission. No descriptor 3 for an app without, and no other descriptor for either: what the launcher service holds or inherited is closed before bubblewrap starts |
| Lifetime | Killing bubblewrap kills everything in the sandbox, and so does the exit of the launcher service. Closing the app also kills everything in its cgroup |
| Resources | A cgroup of its own, with at most 256 MiB of memory and no swap, 128 tasks, and one core of CPU time; no core file, and at most 1024 open files |

The processes of the system's that are not apps, and an AI-generated
app, are started in the same sandbox, with these differences:

| Process | Differs in |
|---|---|
| An AI-generated app | Its files are its bundle, as `/app/app.js`, and the generator's Bun, as `/app/bun`, both read-only, and nothing else of the kit; of the machine's `/usr`, `/lib`, and `/bin`, only Bun's ELF interpreter and the libraries it loads, bound one by one, which `runtime_files.rs` asks the interpreter for: no shell, no other program, no setuid file ([design decision 37](design-decisions.md#37-an-ai-generated-app-sees-its-runtimes-libraries-and-nothing-else-of-usr)); its environment has `BUN_JSC_useJIT=0`, so it runs without a JIT ([design decision 35](design-decisions.md#35-a-model-writes-an-app-from-a-description-which-is-built-offline-and-runs-as-an-untrusted-app-without-a-jit)) |
| The agent | The machine's network, and of `/etc` only what a resolver and TLS read: `resolv.conf`, `hosts`, `nsswitch.conf`, and the like, and the certificate authorities; its key comes on its standard input |
| The fetcher | The same network and files as the agent, and the session's directory of pictures, writable, at `/images` |
| The build | The kit, read-only at `/kit`, the sources, read-only, the bundle's directory, writable, and 16 MiB of `/tmp` in memory; no network; at most 90 s |

Starting an app this way takes about 5 ms longer than starting its
binary directly. Its cgroup adds no measurable time: making it,
writing its limits, and moving the child into it before exec are
writes to the cgroup file system, which took 1 ms together, against
10 ms for `systemd-run --user --scope` for each app.

### The cgroups

The limits are set with cgroup v2, beneath a cgroup that is delegated
to the server, which the server and the launcher services arrange
themselves
([design decision 22](design-decisions.md#22-each-app-runs-in-a-cgroup-of-its-own-with-limits)):

```
DELEGATED/          the cgroup the server was started in
├── server          the server
└── launcher-N      for each connection
    ├── service     its launcher service
    └── app-N       for each app, with its limits
```

A process cannot be in a cgroup whose controllers are enabled for its
children, so the server and each launcher service move themselves into
a child of the cgroup they were started in, `server` and `service`,
before they make others beside it. The child that is started moves
itself into its cgroup between fork and exec, so that nothing it starts
is ever outside it. Everything in an app's cgroup is killed with
`cgroup.kill` when the app is closed, and everything in a launcher
service's when the service ends; then the cgroups are removed.

The server gets its delegated cgroup from whoever starts it: from the
user's systemd manager with `systemd-run --user --scope -p
Delegate=yes`, from a unit with `Delegate=yes`, or from a container
that gives it a cgroup namespace it may write. The launcher service
started by itself needs one in the same way. Without it, both refuse
to start, unless `WIREOS_LIMITS=none`. What the limits are, and what
they do not cover, is in [Security](security.md#resource-limits).

### An app from a container image

A port, such as the Terminal, is not a binary that runs on the
machine's libraries. It is a container image, exported to
`out/images/REPOSITORY/NAME` as a root file system and a manifest
([design decision 19](design-decisions.md#19-a-port-is-built-in-a-container-image-and-run-from-its-root-file-system)).
bubblewrap starts it too, with the same namespaces, and these
differences:

| The app | In the sandbox of an image |
|---|---|
| Files | The image's `rootfs` as `/`, read-only: the port's program, its libraries, a shell and its tools. Nothing of the machine's `/usr`. The home directory that the manifest names is a tmpfs of at most 32 MiB, empty at each start, and the only place that is writable |
| Users | The UID and GID that the manifest names, which the image has a passwd entry for, in a user namespace of its own. Never 0 |
| Program | The path that the manifest names, inside the image |
| Environment | Empty, as for every app. The port sets what its children need |

The stream, the processes, the network, the capabilities, and the
lifetime are as in the table above. The Terminal's shell and whatever
runs in it are processes of that one sandbox, and are killed with it
when the app is closed. What this sandbox leaves open is listed in
[Security](security.md#an-app-from-a-container-image).

`WIREOS_SANDBOX=none` starts apps without a sandbox, which is also what
happens on systems other than Linux, where there is no bubblewrap. That
is for development: such an app can read the files and the memory of
every other process. An app from an image is not started that way:
opening it fails, with a message in the service's log. `WIREOS_HOME` chooses which home app is started
and nothing else: an app's sandbox, and its empty environment, are the
same with either.

What the sandbox does not do yet, such as limits for each user and an
image for each app, is listed in [Security](security.md#the-sandbox-step-by-step),
in the order it is planned. See also the
[open questions](open-questions.md).

## Alternatives

| Alternative | Why not |
|---|---|
| The display connects to each app directly | The display would have to composite several scene graphs and route input to the right app, which is application logic on the device. The system could no longer validate or combine what apps draw, which AI applications that merge several apps' UIs will need. Every app would also need its own authenticated connection |
| Apps as threads or libraries in the launcher service | What ViewWire's `Embedded` does today. A crash takes everything down, every app must be written in Rust and built with the service, and nothing can be isolated further |
| One launcher service for all users | A bug or a compromise in it would expose every user's session to every other |
