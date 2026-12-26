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
 device                 server (one machine)
┌─────────┐ WebSocket ┌────────┐ stream ┌──────────┐ stream ┌──────────────┐
│ display │◄─────────►│ server │◄──────►│ launcher │◄──────►│ launcher app │
└─────────┘           └────────┘        │ service  │◄╌╌╌╌╌╌►│              │
                                        │ (1/user) │ system └──────────────┘
                                        │          │ channel
                                        │          │ stream ┌─────┐
                                        │          │◄──────►│ app │
                                        │          │◄──────►│ app │
                                        └──────────┘        └─────┘
```

| Process | How many | What it does |
|---|---|---|
| **server** | One | Serves the web display's files over HTTP, accepts WebSocket connections, and starts a launcher service for each. Passes messages between the WebSocket and the launcher service without looking into them |
| **launcher service** | One per user | Starts and stops the launcher app and the user's apps, each in a sandbox, validates what each sends, and places each one's scene graph in its own. Draws the bar with the Home button, which no app can draw on, and answers what an app asks over its system channel. The program `wireos-launcher`, in Rust, written with layers |
| **launcher app** | One per user | The home screen: the icons, the folder, the particles. An app like any other, in TypeScript, except that the service starts it first, never closes it, and lets it ask for an app to be opened. The program `launcher` |
| **app** | One per user and app | Runs one app for one user |

A launcher service is a child of the server, and the launcher app and
every other app are children of their user's launcher service. Two users
running the same app therefore run two processes with different parents.
Why the launcher is two programs is
[design decision 15](design-decisions.md#15-the-launcher-is-a-service-and-an-app).

There is no login yet, so each WebSocket connection counts as a different
user, and a launcher service lives as long as its connection.

No process serves several users with threads. Threads share memory, so
a bug while serving one user could expose another; users are kept apart
by processes. Within one user's process, threads for blocking I/O are
allowed ([design decision 3](design-decisions.md#3-one-process-per-user-and-one-per-user-and-app)).

## One protocol at every level

Each solid arrow in the picture carries the same
[ViewWire protocol](https://github.com/wireos-dev/viewwire/blob/main/docs/protocol.md).
To its children, a parent is the display:

- The launcher service is an ordinary ViewWire app. It does not know that
  a server and a WebSocket stand between it and the display.
- An app is an ordinary ViewWire app too, and so is the launcher app. It
  builds a scene graph as if it had a whole display the size of its slot,
  and does not know that it is embedded.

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
| Handing the WebSocket itself to the launcher service | Its state after the HTTP upgrade lives in the server's memory. Passing messages on is simpler, and keeps HTTP and TLS concerns out of the launcher service |

### The system channel

The dashed arrow is not ViewWire's. An app whose entry in
[the registry](#the-registry-of-apps) has a permission gets a second
socket, as its descriptor 3: the **system channel**, on which it sends
requests to the launcher service and gets events from it, as JSON-RPC
2.0. Today that is the launcher app alone, with the permission `apps`:
it asks for the list of apps and for one to be opened, and is told when
an app opens, closes, and is gone. An app without a permission has no
descriptor 3. [The system channel](system-channel.md) has the messages,
and [design decision 16](design-decisions.md#16-an-app-asks-the-system-through-a-system-channel)
the reasons.

## What the launcher service does with an app

The launcher service gives each running app a **slot**: one of its own
layers, the size of the app's window. Its screen, from the bottom:

| Layer | Whose |
|---|---|
| The launcher app's slot, the whole viewport | The launcher app draws the home screen in it, and nothing above it |
| The copy of the open app's icon, which grows into the app as it opens and shrinks back as it closes | The service draws it, from the registry's color and face for the app and the rectangle the launcher app said its icon has |
| The open app's slot, below the bar | The app |
| The bar, with the app's name and the Home button | The service |

- **Layers.** An app numbers its layers itself. The service gives every
  layer of an app a new ID of its own choosing, and rewrites each
  operation. An app can therefore only name layers it created; it cannot
  touch the service's layers or another app's. The app's root becomes the
  slot's only child.
- **Validation.** The service checks an app's transaction, with the same
  code the display uses, before passing it on. An invalid transaction is
  dropped, and the app is stopped. Without this, the display would reject
  the app's operations together with the service's own that travel in the
  same transaction.
- **Input.** The display says which layer a pointer is over. The bar and
  the copy of the icon are the service's; the open app gets the pointer
  events inside its slot, in the slot's coordinates; everything else
  goes to the launcher app. A pointer that went down keeps going where
  it went down. Gesture events go to the app whose layer they name, with
  the app's own layer IDs. An app's viewport is its slot's size.
- **Lifetime.** Opening an app starts its process; closing it ends the
  process and removes its layers. If the process exits or its stream
  breaks, the app closes as if the user had pressed Home. The launcher
  app is started with the service and never closed: if it ends, or its
  system channel closes, the service stops it and starts it again, and
  after three times in ten seconds shows a plain message in its place.
  An app that is open keeps running through all of it.

One more process on the path adds a hop to every event. Scrolling and
dragging are unaffected, since the display moves the layers by itself
([direct manipulation](https://github.com/wireos-dev/viewwire/blob/main/docs/direct-manipulation.md)).
Opening an app now includes starting a process, which is to be measured.

## The registry of apps

The launcher service has a list of the apps it can start, compiled into
it. Each entry has:

| Field | What it is |
|---|---|
| Name, color, and face | What the home screen shows for the app, and what the service draws the copy of its icon from. The launcher app gets them with `apps.list` |
| Program | The file name of the app's program, which is also the `id` the launcher app asks for it by |
| Repository | Where the program is built from, in keeping with [building everything from source](philosophy.md#6-everything-is-built-from-source) |
| Folder | The folder the app's icon is kept in on the home screen, if any |
| Permissions | The areas of [the system channel](system-channel.md#permissions) the app may use. None, for every app a user can open |

The launcher app has an entry too, with the permission `apps`. It is not
among the apps a user can open, so `apps.list` does not name it and
`apps.open` refuses it.

`wireos-launcher --list-apps` prints the program and the repository of
each entry, the launcher app's included, and `scripts/make-world.sh`
builds every app in it: the launcher app from this repository, and the
others at the revision of their repository that `world.lock` names
([Building and running WireOS](building-and-running.md#revisions)). The
service starts a program from its own directory, or from
`WIREOS_APPS_DIR`. Changing the list while the system runs is planned.

## The sandbox

Separate processes protect apps from each other's crashes, not from each
other's intent. So the launcher service does not start an app's program
itself, the launcher app's no more than another's:
it starts [bubblewrap](https://github.com/containers/bubblewrap), which
makes namespaces and starts the program in them
([design decision 12](design-decisions.md#12-each-apps-process-starts-in-a-sandbox-made-by-bubblewrap)).

| The app | In the sandbox |
|---|---|
| Files | A read-only root that holds the program, as `/app/NAME`, the machine's `/usr`, `/lib`, `/lib64`, `/bin`, `/sbin`, and `/etc/ld.so.cache`, `/proc`, and a `/dev` with the usual devices. No home directory, no `/tmp`, nothing of other apps or users. Nothing can be written |
| Processes | Its own and its children's. It cannot see, signal, or trace another |
| Network | None: a loopback interface that is down |
| Environment | Empty |
| Users and capabilities | The launcher service's user, with no capabilities, and no way to make another user namespace |
| The stream | Unchanged: bubblewrap passes its standard input on, so the app reads and writes the same socket |
| The system channel | Descriptor 3, passed on the same way, for an app with a permission. No descriptor 3 for an app without, and no other descriptor for either: what the launcher service holds or was started with is closed before bubblewrap starts |
| Lifetime | Stopping bubblewrap stops everything in the sandbox, and so does the end of the launcher service |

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
| Apps as threads or libraries in the launcher service | What ViewWire's `Embedded` does today. A crash takes everything down, every app must be written in Rust and built with the service, and nothing can be isolated further |
| One launcher service for all users | A bug or a compromise in it would expose every user's session to every other |
