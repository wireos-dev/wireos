# WireOS Design Philosophy

> This is a first draft. It records the ideas agreed so far and will be
> rewritten.

WireOS is a system for running apps in the cloud and using them from
any device. An app draws its UI with
[ViewWire](https://github.com/wireos-dev/viewwire): it sends a scene
graph to a display on the user's device, which renders it. WireOS
orchestrates the apps: it starts them, keeps them apart, shows them
together on one screen, and lets them work with each other.

WireOS inherits
[ViewWire's philosophy](https://github.com/wireos-dev/viewwire/blob/main/docs/philosophy.md)
and uses its terms: **app**, **display**, **server**, **scene graph**, and
**screen**. Read that document first.

## Why do this?

Language models keep getting more capable, and many people are asking
whether, and how, one can be built into an operating system. There is
no clear answer yet, and presumably many experiments are under way.

Today's desktop and mobile operating systems are very hard to
experiment on. Even an engineer at one of the companies that make
them, with the full source of Windows, iOS, or Android, has tens of
millions of lines to build and run before changing anything, and a
deep change must fit design rules and compatibility that go back
decades. So the natural first step is a prototype: the smallest system
that still has practical value, made to be changed quickly.

WireOS is such an experiment. It tries a kind of computing unlike the
mainstream one: every app and all of its data run in the cloud, and the
device only shows output and takes input.

In one sentence, WireOS is the client and server of the mainframe
years, with today's microservices behind it. A mainframe with many
terminals put the work of updating, maintaining, and securing software
in one place. Forty years ago X11 did the same for graphics. Here the
terminal is a web page: a browser downloads less than 200 KB,
compressed, and is a display.

### Security

**A monolithic program cannot be kept safe by care.** The quick way to
build a system with AI all through it is a monolithic JavaScript
program that holds everything. Nothing in it is isolated from anything else:
there are no processes to separate and nothing to put in a sandbox.
Keeping its parts apart by logic alone is more than a person can hold
in mind. So, at the risk of being called over-engineered, WireOS takes
microservices as necessary: each app a process of its own, in a
sandbox, and later in a container or on another machine.

**Isolation is necessary and not enough.** Take Chrome for
example. Chrome is split into a browser process, a GPU process, and a
renderer process for each tab. Whatever comes from a renderer is
untrusted, each platform's sandbox keeps the renderer in a jail, and
it talks to the browser process only through carefully designed
IPC. That works when the IPC messages are structured data. When what
crosses the boundary is text for a language model to read, it is
harder: a prompt injection passes through any process boundary, and
any machine boundary. WireOS does not solve this. It is a place to
work on it.

**Devices cannot all be updated.** Desktop and mobile platforms stay
safe as long as their users keep devices on, connected, and updated.
With AI-assisted hacking, a flaw is exploited sooner after it is
found, and updating or locking down billions of devices in that time
is very hard.

- Hundreds of millions of PCs and Android phones cannot run the newest
  system at all. Apple's devices do better, and still stop being
  updated after some years.
- Updating an old phone is more work than it looks. The Linux kernel
  must be upgraded, every in-house driver that never went upstream
  must be rebased onto it, the manufacturer's customizations must be rebased
  to the new Android, and all of it tested on a device seven or eight
  years old.
- Embedded devices are worse. Take a cheap tablet on a treadmill as
  an example. Its chip may be end-of-life. It runs a Linux distro put
  together by the chip's vendor ten years ago, on a kernel even older,
  and driver source code may be missing. Its OpenSSL, curl, SQLite,
  and busybox may also be ten years old. Sometimes the company is
  gone, and so are the required cables and the tooling to update it.

If many more small devices are to come into our lives, each should
hold as little as possible, and be locked down as far as possible.

**Modern operating systems are too complicated to be locked down.**
Newer macOS and Windows support verified boot, but for reasons of history they cannot
keep applications apart cleanly: much of the system's settings and
services can still be overridden, and stay so after a reboot. Running
an AI assistant there means granting access to files, screen, and
input through settings that even experts cannot follow easily.

ChromeOS shows the other direction. It has fully verified boot and a
read-only rootfs: replacing the system takes physical tampering with
the device, and it's very hard for malware to make a change that would
survive a reboot. For someone who knows nothing about computers it is
about as safe as a computer gets. Unfortunately, security was not what
people prioritized, so this was never valued as it deserved. As a
result, ChromeOS lacks native apps: it is mostly a terminal for the
web.

**Doing things in the cloud makes the problems easier.** Moving
computation, app logic, and authentication onto the cloud does not
automatically solve security. But it makes it more approachable:

- Updating the system and every app at once.
- Monitoring what apps and models do where it happens, prompt injection
  included, without relying on device-side logs.
- Moving to fine-grained permissions for AI agents. For example, I
  may want an AI assistant to read the papers in
  my Zotero library, but not read my notebook.

### AI across apps

The direction is making AI work across apps. The first steps are
built: Calendar, Reminders, and Notes are Model Context Protocol (MCP)
servers, and a model reaches the open app's tools from a prompt field
under it ([LLM integration](llm-integration.md)); and a model writes an
app from a description typed on the home screen
([AI-generated apps](generative-apps.md)). An assistant that reaches
every app is not built yet.

Suppose every app is also an MCP server, so
that an assistant can interact with it. On a phone, two apps for
booking hotels are two separate programs from two companies: each
needs a server of its own in the cloud, or must be installed before an
assistant can call it. Either way is a great deal to ask. In WireOS
the apps already run side by side on the server, each one a process
the system can reach
([principle 2](#2-app-sandboxing-and-isolation)).

And an app's screen is described as data, widgets for a state, which is
what a model can generate: an AI-generated app is such widgets, in
TypeScript, that a model wrote.

### The same session everywhere

One more thing comes with it. A session in a terminal on a cloud
machine can be picked up from a phone, a tablet, a laptop, or a desktop,
exactly where it was left, by anyone who works with a shell and an
editor. WireOS wants that for everyone else
([principle 5](#5-a-users-session-outlives-a-connection)). This is the
vision of MIT's Project Athena, where X11 was made:
the same computing services from anywhere on campus.

## Design Principles

### 1. Everything an app does happens in the cloud

All of an app's logic, data, and credentials stay on the server. The
device only renders and forwards input, so a compromised device exposes
what its user could already see and do, nothing more. This is ViewWire's
[security through placement](https://github.com/wireos-dev/viewwire/blob/main/docs/philosophy.md#6-security-through-placement),
applied to a whole system of apps instead of one.

It also puts every app next to what AI applications need: models, tools,
and each other.

### 2. App sandboxing and isolation

One user running one app is one process. Two users running the same app
are two processes. An app that crashes, hangs, or is compromised takes
nothing else down.

Each app already starts in a sandbox of its own, made by
[Bubblewrap](https://github.com/containers/bubblewrap), in a cgroup
with limits of memory, tasks, and CPU time
([design decisions 12](design-decisions.md#12-each-apps-process-starts-in-a-sandbox-made-by-bubblewrap)
and [22](design-decisions.md#22-each-app-runs-in-a-cgroup-of-its-own-with-limits));
a port runs from its own container image. The long-term goal is a
container from an image of its own for every app, so that an app can
access only the allowed system resources
([security](security.md#the-sandbox-step-by-step)).

Apps do not share memory or files. When one app uses another, it does
so through a protocol that the system can see, limit, and log. MCP is
that protocol: an app with tools is an MCP server on its system channel,
and the agent reaches it only through the launcher service
([design decision 30](design-decisions.md#30-mcp-travels-on-the-system-channel-and-the-launcher-service-merges-the-apps-tools)).
One app calling another's tools is not built yet.

### 3. Everything is built from source

An app is known to the system by its repository, not by a binary. The
goal is that the whole system, with every app, is built from source
with one command, the way 4.3BSD and FreeBSD are. The tradition is as
old as 4.3BSD on the VAX, in 1986: `make build` at the top of
`/usr/src` compiled the libraries, the compiler, and then everything
else. FreeBSD calls it `make world`, and so does WireOS:
`scripts/make-world.sh`.

Most Linux distributions go the other way and install packages that
somebody else built. WireOS prefers the source for security and
customizability.

Software written elsewhere is brought over the way FreeBSD does it, as
ports: a port fetches the upstream source at a named commit, patches it
for the system, and builds it
([linux-ports](https://github.com/wireos-dev/linux-ports)). Whether
there should be ports of Android apps is open
([open question 8](open-questions.md#8-does-wireos-need-ports-and-ports-of-android-apps)).

> **Exception: the container image of a Linux app.** A port of Linux
> software is built and run in a container image of its own, which
> holds the libraries it depends on. The base of that image is Debian's
> binary packages, pinned by digest, not built from source. The image is
> the system image an app uses, not part of WireOS itself: the port's
> own source, and everything in WireOS, is still built from source.

> **Exception: an AI-generated app.** It has no repository: a model
> writes its source during a session, and the launcher service builds
> it from that source, in a sandbox with no network, with the kit that
> `make-world.sh` built. It is known to the system by that session's
> registry, not by a repository, and is gone when the session ends
> ([design decision 35](design-decisions.md#35-a-model-writes-an-app-from-a-description-which-is-built-offline-and-runs-as-an-untrusted-app-without-a-jit)).

### 4. Apps from any platform, a small core in Rust (TBD)

The core of WireOS is written in Rust. Apps need not be: the protocols
between processes are specified independently of any language, and an
app is any program that speaks them.

What an app is written for is a platform, not only a language: the
toolkit it draws with, the libraries it links, and the runtime it runs
on. WireOS is to run apps of several platforms, each in a process of its
own:

- **Native.** An app written for WireOS is written in TypeScript, on
  ViewWire's widgets, and runs on Node.js's APIs; it is built today
  with Bun, which provides them.
- **Linux.** Existing software written for X11 or GTK, brought over as
  ports: the upstream source at a named commit, with patches that make
  it send a scene graph. The ports are in the
  [linux-ports](https://github.com/wireos-dev/linux-ports) repository,
  whose port of Ghostty's terminal core is the Terminal.
- **Android.** Apps in Kotlin and Java. Not started
  ([open question 8](open-questions.md#8-does-wireos-need-ports-and-ports-of-android-apps)).

### 5. A user's session outlives a connection

A user's apps belong to the user, not to the connection of one device.
The goal is that the same user can reconnect, or connect from several
devices at once, and find the same running apps, shown on every
connected display. Displays differ in size and pixel density, so one of
them, the active one, decides the layout, as in `tmux`.

This needs authentication, which WireOS does not have yet; it and
sessions that outlive the connection are goals of v1.0
([TODO](../TODO.md)). Until then each connection is treated as a
different user
([open question 4](open-questions.md#4-how-do-several-displays-share-one-launcher-process)).
