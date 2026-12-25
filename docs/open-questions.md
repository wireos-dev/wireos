# WireOS Open Questions

This document lists design questions that have been raised but not decided.
When a question is settled, record the outcome in the design document it
belongs to and remove the question from this file.

Each question is numbered and dated with the day it was raised.

## 1. Where is the security boundary around an embedded app?

**Raised:** 2026-12-25

The launcher shows each app inside one of its own layers and passes the
app's scene graph on to the display
([Processes and sandboxes](multiprocess-sandbox.md)). The app is a
separate process, but the launcher and the display must still be
protected from what it sends:

- An invalid transaction from an app must not make the display reject the
  launcher's own changes that travel with it.
- The display's limits, such as 50,000 layers, are for the whole scene
  graph. How much of each does one app get, and what happens when it asks
  for more?
- An app can draw anything in its slot, including a copy of the launcher
  or of another app. Does the launcher need a part of the screen that no
  app can draw on?
- An app's image paths are downloaded by the display from the server's
  origin, with the user's cookies. Which paths may an app name?
- An app can send messages as fast as it likes. Who limits their size and
  rate?

## 2. Which Linux user does each process run as?

**Raised:** 2026-12-25

Today the server, every launcher, and every app run as the same Linux
user, so the kernel does not keep them apart: any of them can read the
others' files and memory. Separate users per WireOS user, per app, or
both would let the kernel do it. Containers (question 3) may make part of
this unnecessary.

## 3. How are apps put in containers?

**Raised:** 2026-12-25

The long-term preference is a container per app, each from an image of
its own, so that every app brings the libraries it needs and no two apps
fight over the version of a shared one. The costs are known and accepted
in principle: disk space, which is plentiful, and memory, since apps in
different images cannot share the pages of a library that both load.
Runtimes such as Node make this more pronounced.

Not decided: which container runtime; whether the launcher starts the
containers or a separate daemon does; how the Unix domain socket to the
launcher gets into the container; and what an image is built from, given
the goal of building everything from source.

Apps are kept apart without images already: each starts in namespaces
of its own, made by bubblewrap, and sees the machine's `/usr`
([design decision 12](design-decisions.md#12-each-apps-process-starts-in-a-sandbox-made-by-bubblewrap)).
An image would replace that `/usr`. Bubblewrap can start a program in
any directory as its root, so an image may need no other runtime, only
something that builds it and unpacks it. The steps after this one are in
[Security](security.md#the-sandbox-step-by-step).

## 4. How do several displays share one launcher process?

**Raised:** 2026-12-25

A user who connects from a second device should reach the same launcher
process and see the same apps, on both devices at once. The displays may
differ in size and pixel density, and a layout fits only one size. One
answer is what tmux does: the active display decides the layout, and the
others show it as well as they can. This needs users to log in first, so
that the server knows two connections are the same user.

## 5. How does a process wait for its children and its display?

**Raised:** 2026-12-25

A launcher waits for messages from its display and from each of its apps
at once. Today ViewWire's `RemoteApp` looks for an app's messages every
8 ms, with a timer, so what an app draws appears up to 8 ms late, and an
idle launcher still wakes 125 times a second.

A socket that becomes readable should wake the process instead. Two ways
are allowed by
[design decision 3](design-decisions.md#3-one-process-per-user-and-one-per-user-and-app):
asynchronous I/O on one thread, or a thread per socket doing blocking
I/O. Either needs a way to tell a ViewWire app that something outside
changed, which the SDK does not have yet.

## 6. What does an app that is not one file put in the system?

**Raised:** 2026-12-25

An app's `scripts/build.sh` puts one program in `bin`, and the launcher
starts that file
([design decision 10](design-decisions.md#10-every-repository-is-built-and-checked-through-three-scripts)).
That fits an app compiled to one file. An app in Node needs its packages
at run time, and one in Python its modules and an interpreter of the
right version. Options: a directory for each app with a program in it to
start; a small program in `bin` that starts the real one from elsewhere;
or no files at all but a container image, which
[open question 3](#3-how-are-apps-put-in-containers) is about. To be
decided with the first app that needs it, not before.

An app in TypeScript is built into one executable
([design decision 14](design-decisions.md#14-typescript-apps-run-on-bun-each-built-into-one-executable)),
so it needs none of this. The question stays for apps that cannot be.

## 8. How do the launcher service and the launcher app talk?

**Raised:** 2026-12-26

The launcher is to be split in two, since the Rust widgets it is
written with go
([design decision 11](design-decisions.md#11-widgets-and-everything-above-them-are-written-in-typescript)):

- The **launcher service**, in Rust, written with layers: it starts
  apps in their sandboxes, validates what they send, gives each a slot,
  and draws the bar with the Home button, a part of the screen that no
  app can draw on.
- The **launcher app**, in TypeScript: the home screen, with its icons,
  its folder, and its particles. It is an app like any other, in a slot
  of its own, but the one the service starts first and never closes.

That the launcher is split this way is decided. The split costs the
trusted part its widgets and gains a home screen that cannot touch
other apps. The home screen still chooses which app starts, so it uses
no packages from others.

Not decided is how the two talk. Opening an app is one movement on
both sides: the app grows out of its icon, which the app knows the
place of, while the home screen zooms and its particles burst, and all
of it runs backward when the app closes. So messages go both ways:

| From | Message |
|---|---|
| Launcher app | Open app `n` of the registry, out of this rectangle of this color |
| Launcher service | The registry: each app's name and icon |
| Launcher service | App `n` is closing, into its icon; app `n` has closed, or ended by itself |

Options for carrying them:

1. **A second socket**, passed to the launcher app as descriptor 3,
   with a few messages of its own in Protocol Buffers. Clear, and
   nothing else can reach it. Rust's `Command` passes no descriptor but
   the standard three without code between `fork` and `exec`, though
   bubblewrap could be told to.
2. **Standard output and a second process argument.** The launcher app
   writes its requests as lines on its standard output, which is free;
   the registry comes as an argument when it starts. Needs nothing new
   to start it, but the service cannot tell the app that an app closed,
   so closing would have to be animated by the service alone.
3. **MCP**, which apps are meant to talk to each other with
   ([principle 4](philosophy.md#4-apps-talk-to-each-other-through-explicit-protocols)).
   The right shape in the long run, when the system can see and limit
   such calls; nothing of it exists yet.
4. **Messages in the ViewWire protocol**, meant for a host and the app
   it shows. Keeps one channel, but puts something of WireOS's into a
   protocol that has nothing special to it.

The split also crosses what is drawn, which the messages do not
settle. Today one scene graph holds all of it, in this order: the
particles, the home screen, the folder, the copy of the icon that grows
with the app, the app, and the bar; and when an app opens, the
particles move above it and fly off. With the home screen in a slot of
its own, either:

- the launcher app is one slot below the app, and the particles'
  burst is seen only around the growing app, not over it, while the
  service draws the copy of the icon from the rectangle and the color
  it was told; or
- the launcher app has a second layer above the app's slot, which only
  it among apps is given, and keeps drawing the burst and the copy
  itself. Closer to what is seen today, but an app that draws over
  another is what the split is meant to rule out.

Whatever carries them, the service must take requests from the launcher
app only, and treat them as untrusted: an index outside the registry
or a rectangle outside the screen is refused.

