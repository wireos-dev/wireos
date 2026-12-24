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

## 3. The system stands between every app and the display

A display connects to the system, never to an app. Each app sends its
scene graph to the launcher, which places it in the scene graph the
display sees.

This costs one more hop, and it is the point: only something that sees
every app's UI can put several apps on one screen, check what each one
sends, and, later, let an AI application combine the UIs of several apps
into one.

## 4. Apps talk to each other through explicit protocols

Apps do not share memory or files. When one app uses another, it does so
through a protocol that the system can see, limit, and log. MCP is the
intended one.

## 5. Apps in any language, a small core in Rust

The core of WireOS is written in Rust. Apps should not have to be: new
apps are expected to be written mostly in languages such as Python and
TypeScript, which have the libraries and tools that AI applications use.
The protocols between processes are therefore specified independently of
any language.

## 6. Everything is built from source

An app is known to the system by its repository and a revision, not by a
binary. The long-term goal is that the whole system, with every app, can
be built from source with one command, as FreeBSD's `make world` builds
that system.

## 7. A user's session outlives a connection

A user's apps belong to the user, not to the connection of one device.
The goal is that the same user can connect again, or from several devices
at once, and find the same running apps, shown on every connected display.
Displays differ in size and pixel density, so one of them, the active one,
decides the layout, as in tmux.

This needs users to log in, which WireOS does not have yet. Until then
each connection is treated as a different user
([open question 4](open-questions.md#4-how-do-several-displays-share-one-launcher-process)).
