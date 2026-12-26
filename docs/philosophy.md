# WireOS Design Philosophy

> This is a first draft. It records the ideas agreed so far and will be
> rewritten.

WireOS is a system for running apps in the cloud and using them from any
device. An app draws its UI with
[ViewWire](https://github.com/wireos-dev/viewwire): it sends a scene graph
to a display on the user's device, which renders it. WireOS is what runs
around the apps: it starts them, keeps them apart, shows them together on
one screen, and lets them work with each other.

WireOS inherits
[ViewWire's philosophy](https://github.com/wireos-dev/viewwire/blob/main/docs/philosophy.md)
and uses its terms: **app**, **display**, **server**, **scene graph**, and
**screen**. Read that document first.

## Why do this?

Language models keep getting more capable, and many people are asking
whether, and how, one can be built into an operating system. There is
no answer yet, only experiments, and surely many of them under way.

Today's desktop and mobile operating systems are very hard to
experiment on. Even an engineer at one of the companies that make them,
with the full source of Windows, iOS, or Android, has tens of millions
of lines to build and run before changing anything, and a deep change
must fit design rules and compatibility that go back decades. So the
natural first step is a prototype: the smallest system that can still
do enough, made to be changed quickly.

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

**One large program cannot be kept safe by care.** The quick way to
build a system with AI all through it is one large JavaScript program
that holds everything. Nothing in it is isolated from anything else:
there are no processes to separate and nothing to put in a sandbox.
Keeping its parts apart by logic alone is more than a person can hold
in mind. So, at the risk of being called over-engineered, WireOS takes
separate services as necessary: each app a process of its own, in a
sandbox, and later in a container or on another machine.

**Isolation is necessary and not enough.** A browser is the model.
Chrome is split into a browser process, a GPU process, and a renderer
process for each tab. Whatever comes from a renderer is untrusted, each
platform's sandbox keeps the renderer in a jail, and it talks to the
browser process only through carefully designed messages. That works
when the messages are structured data. When what crosses the boundary
is text for a language model to read, it is harder: a prompt injection
passes through any process boundary, and any machine boundary. WireOS
does not solve this. It is a place to work on it.

**Devices cannot all be updated.** Desktop and mobile platforms stay
safe as long as their users keep devices on, connected, and updated.
With AI helping attackers, a flaw is exploited sooner after it is
found, and updating or locking down billions of devices in that time is
very hard.

- Hundreds of millions of PCs and Android phones cannot run the newest
  system at all. Apple's devices do better, and still stop being
  updated after some years.
- Updating an old phone is more work than it looks. The Linux kernel
  must move forward, every driver that never went upstream must be
  rebased onto it, the manufacturer's own changes must be carried to
  the new Android, and all of it tested on a device seven or eight
  years old.
- Embedded devices are worse. Take a cheap tablet on a treadmill. Its
  chip is no longer made. It runs a Linux put together by the chip's
  vendor ten years ago, on a kernel of that age, with drivers nobody has
  in full. Its OpenSSL, curl, SQLite, and nginx are ten years old. The
  company is gone, and so are the cable and the program that could
  update it.

If many more small devices are to come into our lives, each should
hold as little as possible, and be locked down as far as possible.

**A device that does little can be locked down.** macOS and Windows now
verify what they boot, but for reasons of history they cannot keep
applications apart cleanly: much of the system's settings and services
can still be written, and what was written runs again after a restart.
Running an AI assistant there means granting access to files and to the
screen through settings that even experts cannot fully follow.

ChromeOS shows the other way. It verifies what it boots and keeps its
system read-only: replacing the system takes physical tampering with
the device, and there is next to nothing for malware to change that
would survive a restart. For someone who knows nothing about computers
it is about as safe as a computer gets. Security was not what people
chose computers by, so this was never valued as it deserved. Its price
is that it has few apps of its own: it is mostly a terminal for the
web.

**In the cloud the problems become approachable.** Moving computation,
app logic, and logins to the cloud solves none of this by itself. It
makes these possible:

- Updating the system and every app at once.
- Keeping logins and credentials physically apart from the rest.
- Monitoring what apps and models do where it happens, prompt injection
  included, without relying on logs from a device.
- Trying fine-grained permissions with no history to honor: an
  assistant may read the papers in my Zotero library, and may not read
  my notebook.

### AI across apps

These are first thoughts. The direction is AI that works across apps.

Suppose every app is to be a Model Context Protocol server, so that an
assistant can use it. On a phone, two apps for booking hotels are two
separate programs from two companies: each needs a server of its own in
the cloud, or must be installed before an assistant can call it. Either
way is a great deal to ask. In WireOS the apps already run side by side
on the server, each one a process the system can reach
([principle 4](#4-apps-talk-to-each-other-through-explicit-protocols)).

And an app's screen is described as data, widgets for a state, which is
what a model can generate.

### The same session everywhere

One more thing comes with it. A session in a terminal on a cloud
machine can be picked up from a phone, a tablet, a laptop, or a desktop,
exactly where it was left, by anyone who works with a shell and an
editor. WireOS wants that for everyone else
([principle 6](#6-a-users-session-outlives-a-connection)). This is the
vision of MIT's Project Athena, where the X Window System was made:
the same computing services from anywhere on campus.

### What is not known

Whether this is the right path is not known. Trying it costs little:
a subscription to an AI assistant, about a hundred dollars a month, and
a cloud machine for a few tens more.

## 1. Everything an app does happens in the cloud

All of an app's logic, data, and credentials stay on the server. The
device only draws and forwards input, so a compromised device exposes what
its user could already see and do, nothing more. This is ViewWire's
[security through placement](https://github.com/wireos-dev/viewwire/blob/main/docs/philosophy.md#6-security-through-placement),
applied to a whole system of apps instead of one.

It also puts every app next to what AI applications need: models, tools,
and each other.

## 2. Every app is a process of its own

One user running one app is one process. Two users running the same app
are two processes. An app that crashes, hangs, or is compromised takes
nothing else with it.

Processes are the unit to isolate further. The long-term goal is a sandbox
around each app, most likely a container from an image of the app's own,
so that an app can reach only what it was given.

## 3. Everything is built from source

An app is known to the system by its repository and a revision, not by a
binary. The goal is that the whole system, with every app, is built from
source with one command, the way 4.3BSD and FreeBSD are. The tradition is
as old as 4.3BSD on the VAX, in 1986: `make build` at the top of
`/usr/src` compiled the libraries, the compiler, and then everything
else. FreeBSD calls it `make world`, and so does WireOS:
`scripts/make-world.sh`.

Most Linux distributions go the other way and install packages that
somebody else built. WireOS prefers the source. A system in which
everything can be rebuilt is one in which anything can be changed, read,
and checked against what runs, and changing things quickly is what WireOS
is for.

It also raises a question: whether WireOS needs something like BSD's
ports, which fetch software written elsewhere, patch it for the system,
and build it, and whether there should be ports of Android apps
([open question 8](open-questions.md#8-does-wireos-need-ports-and-ports-of-android-apps)).

## 4. Apps talk to each other through explicit protocols

Apps do not share memory or files. When one app uses another, it does so
through a protocol that the system can see, limit, and log. MCP is the
intended one.

## 5. Apps in any language, a small core in Rust

The core of WireOS is written in Rust. Apps need not be: the protocols
between processes are specified independently of any language, and an
app is any program that speaks them.

For now there is one language to write an app in, TypeScript, since that
is what ViewWire's widgets are written in. Others may follow. Kotlin and
Java would be the ones if Android apps are brought over
([open question 8](open-questions.md#8-does-wireos-need-ports-and-ports-of-android-apps)).

## 6. A user's session outlives a connection

A user's apps belong to the user, not to the connection of one device.
The goal is that the same user can connect again, or from several devices
at once, and find the same running apps, shown on every connected display.
Displays differ in size and pixel density, so one of them, the active one,
decides the layout, as in tmux.

This needs users to log in, which WireOS does not have yet. Until then
each connection is treated as a different user
([open question 4](open-questions.md#4-how-do-several-displays-share-one-launcher-process)).
