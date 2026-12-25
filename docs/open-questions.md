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

## 7. Which JavaScript runtime do apps run on?

**Raised:** 2026-12-26

Apps are to be written in TypeScript
([design decision 11](design-decisions.md#11-widgets-and-everything-above-them-are-written-in-typescript)),
and the widget library is to run on any runtime. The system still has to
choose one to build and start its own apps with. As of December 2026:

| Runtime | For | Against |
|---|---|---|
| Node | Everything runs on it, OpenClaw included; releases with long-term support, from a foundation with several companies behind it | The most memory for each process and the slowest start; several files at run time, unless built as a single executable |
| Bun | Less memory and a faster start, to be measured; builds an app into one file, which fits `scripts/build.sh`; follows Node's API closely | One company, Anthropic, decides its future; nothing limits what a program may reach |
| Deno | Flags that limit which files and hosts a program may reach | Its team joined Cloudflare in October 2026, and the runtime gets only fixes for a year, then none. Not a choice any more |

No runtime left limits what an app may reach in a way meant to hold
against the app's own code: Node's `--permission` is documented as not
doing so. That has to come from outside the process
([question 3](#3-how-are-apps-put-in-containers)).

The experiments in [TODO](../TODO.md#typescript-apps) measure Node and
Bun. This also answers most of
[question 6](#6-what-does-an-app-that-is-not-one-file-put-in-the-system).

## 8. What is the launcher's home screen written in?

**Raised:** 2026-12-26

The launcher draws its home screen with the Rust widgets, which are to
be removed
([design decision 11](design-decisions.md#11-widgets-and-everything-above-them-are-written-in-typescript)).

1. **Split the launcher.** What starts apps, validates what they send,
   and composes it stays in Rust, written with layers. The home screen
   becomes an app in TypeScript. The trusted part gets smaller, but the
   home screen still decides which app starts and could show a false
   screen, so it must use no packages from others, and what it may ask of
   the Rust part must be narrow: start an app from the registry, and no
   more.
2. **Keep it in Rust, written with layers.** Nothing trusted runs
   JavaScript, but the home screen is written without widgets, or keeps a
   few of its own.
3. **Keep the Rust widgets for the launcher only.** Two widget sets,
   which decision 11 set out to avoid.
