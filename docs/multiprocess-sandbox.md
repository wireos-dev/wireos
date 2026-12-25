# Processes and sandboxes

This document describes how WireOS is split into processes, how they talk
to each other, and how apps are isolated. The processes are in place,
and so is the first step of the sandbox.

## Goals

- An app that crashes, hangs, or misbehaves affects only itself.
- An app can be written in any language and built in its own repository.
- The system sees every app's UI before the display does
  ([philosophy, principle 3](philosophy.md#3-the-system-stands-between-every-app-and-the-display)).
- Each step toward isolation, such as separate Linux users or containers,
  can be added later without changing the apps.

## The processes

```
 device                     server (one machine)
┌─────────┐  WebSocket  ┌────────┐ stream ┌──────────┐ stream ┌─────┐
│ display │◄───────────►│ server │◄──────►│ launcher │◄──────►│ app │
└─────────┘             └────────┘        │ (1/user) │◄──────►│ app │
                                          └──────────┘        └─────┘
```

| Process | How many | What it does |
|---|---|---|
| **server** | One | Serves the web display's files over HTTP, accepts WebSocket connections, and starts a launcher for each. Passes messages between the WebSocket and the launcher without looking into them |
| **launcher** | One per user | Draws the home screen, starts and stops the user's apps, and places each app's scene graph in its own |
| **app** | One per user and app | Runs one app for one user |

A launcher is a child of the server, and an app is a child of its user's
launcher. Two users running the same app therefore run two processes with
different parents.

There is no login yet, so each WebSocket connection counts as a different
user, and a launcher lives as long as its connection.

No process serves several users with threads. Threads share memory, so
a bug while serving one user could expose another; users are kept apart
by processes. Within one user's process, threads for blocking I/O are
allowed ([design decision 3](design-decisions.md#3-one-process-per-user-and-one-per-user-and-app)).

## One protocol at every level

Each arrow in the picture carries the same
[ViewWire protocol](https://github.com/wireos-dev/viewwire/blob/main/docs/protocol.md).
To its children, a parent is the display:

- The launcher is an ordinary ViewWire app. It does not know that a server
  and a WebSocket stand between it and the display.
- An app is an ordinary ViewWire app too. It builds a scene graph as if it
  had a whole display the size of its slot, and does not know that it is
  embedded.

So the same app binary could be shown by anything that speaks the
protocol, and nothing in the protocol is special to WireOS.

### The stream

Between two processes on the server, messages travel over a Unix domain
socket. Each message is one protocol envelope (`AppToDisplay` or
`DisplayToApp`), preceded by its length in bytes as a 32-bit little-endian
integer. A length over 16 MiB ends the connection.

The parent makes a connected pair of sockets and starts the child with
one end as its standard input. A socket works in both directions, so the
child reads and writes on that one descriptor. Its standard output and
standard error stay free for logs.

| Alternative | Why not |
|---|---|
| A socket with a path that the child connects to | Any process that can reach the path can connect, so the parent would have to check who did. A pair has exactly two ends. It may be needed for containers, though ([open question 3](open-questions.md#3-how-are-apps-put-in-containers)) |
| Standard input and output as two pipes | A stray `print` in an app would corrupt the stream |
| Passing the descriptor at another number | Needs code that runs between `fork` and `exec`, which is unsafe in Rust; standard input needs none |
| Handing the WebSocket itself to the launcher | Its state after the HTTP upgrade lives in the server's memory. Passing messages on is simpler, and keeps HTTP and TLS concerns out of the launcher |

## What the launcher does with an app

The launcher gives each running app a **slot**: one of its own layers,
the size of the app's window.

- **Layers.** An app numbers its layers itself. The launcher gives every
  layer of an app a new ID of its own choosing, and rewrites each
  operation. An app can therefore only name layers it created; it cannot
  touch the launcher's layers or another app's. The app's root becomes the
  slot's only child.
- **Validation.** The launcher checks an app's transaction, with the same
  code the display uses, before passing it on. An invalid transaction is
  dropped, and the app is stopped. Without this, the display would reject
  the app's operations together with the launcher's own that travel in the
  same transaction.
- **Input.** The launcher passes on the pointer events inside the slot,
  in the slot's coordinates, and the gesture events of the app's layers,
  with the app's own layer IDs. The app's viewport is the slot's size.
- **Lifetime.** Opening an app starts its process; closing it ends the
  process and removes its layers. If the process exits or its stream
  breaks, the launcher removes its layers and returns to the home screen.

One more process on the path adds a hop to every event. Scrolling and
dragging are unaffected, since the display moves the layers by itself
([direct manipulation](https://github.com/wireos-dev/viewwire/blob/main/docs/direct-manipulation.md)).
Opening an app now includes starting a process, which is to be measured.

## The registry of apps

The launcher has a list of the apps it can start, compiled into it. Each
entry has the app's name and icon, the file name of its program, and the
repository the program is built from, in keeping with
[building everything from source](philosophy.md#6-everything-is-built-from-source).
`wireos-launcher --list-apps` prints the list, and
`scripts/make-world.sh` builds every app in it at the revision of its
repository that `world.lock` names ([Building and running WireOS](building-and-running.md#revisions)). The launcher starts a program from its
own directory, or from `WIREOS_APPS_DIR`. Changing the list while the
system runs is planned.

## The sandbox

Separate processes protect apps from each other's crashes, not from each
other's intent. So the launcher does not start an app's program itself:
it starts [bubblewrap](https://github.com/containers/bubblewrap), which
makes namespaces and starts the program in them
([design decision 12](design-decisions.md#12-each-apps-process-starts-in-a-sandbox-made-by-bubblewrap)).

| The app | In the sandbox |
|---|---|
| Files | A read-only root that holds the program, as `/app/NAME`, the machine's `/usr`, `/lib`, `/lib64`, `/bin`, `/sbin`, and `/etc/ld.so.cache`, `/proc`, and a `/dev` with the usual devices. No home directory, no `/tmp`, nothing of other apps or users. Nothing can be written |
| Processes | Its own and its children's. It cannot see, signal, or trace another |
| Network | None: a loopback interface that is down |
| Environment | Empty |
| Users and capabilities | The launcher's user, with no capabilities, and no way to make another user namespace |
| The stream | Unchanged: bubblewrap passes its standard input on, so the app reads and writes the same socket |
| Lifetime | Stopping bubblewrap stops everything in the sandbox, and so does the end of the launcher |

Starting an app this way takes about 5 ms longer than starting its
program directly.

`WIREOS_SANDBOX=none` starts apps without a sandbox, which is also what
happens on systems other than Linux, where there is no bubblewrap. That
is for development: such an app can read the files and the memory of
every other process.

What the sandbox does not do yet, such as limits on memory and an image
for each app, is listed in [Security](security.md#the-sandbox-step-by-step),
in the order it is planned. See also the
[open questions](open-questions.md).

## Alternatives

| Alternative | Why not |
|---|---|
| The display connects to each app directly | The display would have to compose several scene graphs and decide which app gets which input, which is application logic on the device. The system could no longer check or combine what apps draw, which AI applications that merge several apps' UIs will need. Every app would also need its own authenticated connection |
| Apps as threads or libraries in the launcher | What ViewWire's `Embedded` does today. A crash takes everything down, every app must be written in Rust and built with the launcher, and nothing can be isolated further |
| One launcher process for all users | A bug or a compromise in the launcher would expose every user's session to every other |
