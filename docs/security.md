# Security

This document describes what WireOS protects, between the processes on
the server, and what it does not protect yet. What the display guarantees
on the user's device, whatever an app sends, is described in
[ViewWire's security document](https://github.com/wireos-dev/viewwire/blob/main/docs/security.md); read it first. The
principle behind both is
[security through placement](https://github.com/wireos-dev/viewwire/blob/main/docs/philosophy.md#6-security-through-placement).

## Trust model

| Part | Trusted by | Why |
|---|---|---|
| The display, on the device | Nobody | A modified display can send any message. The server and the launcher treat what it sends as untrusted input |
| The server and the launcher | The user, and every app | They are the system. The launcher sees everything every app draws and all input |
| An app | Nobody, as far as it is built | The launcher checks what an app sends before the display sees it. An app is not kept from the rest of the machine yet; see below |

## What is in place

- **Users are in different processes.** The server starts a launcher
  process for each connection and only passes messages on, so no process
  holds the state of two users
  ([design decision 3](design-decisions.md#3-one-process-per-user-and-one-per-user-and-app)).
- **Apps are in different processes.** An app that crashes or hangs
  takes nothing else down: the launcher returns to the home screen.
- **An app can only name its own layers.** The launcher gives every layer
  of an app an ID of its own choosing and rewrites each operation, so an
  app cannot change the launcher's layers or another app's
  ([ViewWire's design decision 24](https://github.com/wireos-dev/viewwire/blob/main/docs/design-decisions.md#24-an-app-in-another-process-is-shown-by-an-app-that-stands-in-for-it)).
- **An app's messages are validated before the display sees them.** The
  launcher applies each transaction to a scene of its own with the
  display's validation code. An app that sends what the display would
  reject, or more than the stream allows in one message, is stopped.
  Without this, the display would reject the launcher's own changes that
  travel in the same transaction.
- **An app that does not read is stopped**, once 4 MiB of messages wait
  for it.
- **A process gets only its own socket.** A child's channel is one end of
  a socket pair, passed as its standard input; the other sockets are
  closed when the child starts.
- **The WebSocket's `Origin` is checked** against `Host`, so that another
  website cannot open a session from a user's browser. This matters once
  users log in with cookies.
- **Dependencies are checked.** `cargo-deny` fails `./scripts/check.sh`
  on any known vulnerability, and on dependencies from anywhere but
  crates.io and ViewWire's repository.

## What is not protected yet

- **There is no login.** Anyone who can reach the server gets a launcher.
  Each connection counts as a different user.
- **Every process runs as the same Linux user**, in the same file system
  and network. Separate processes protect against crashes, not against
  intent: an app that means harm can read the files and memory of the
  others. Containers are the plan
  ([design decision 7](design-decisions.md#7-containers-are-the-preferred-isolation)).
- **Nothing limits what a user or an app costs**: the number of
  connections, of processes, their memory, or the rate of messages. The
  display's limit of 50,000 layers is shared by the launcher and its
  apps, with no share set aside for each.
- **An app owns its slot's pixels.** It can draw a copy of the launcher
  or of another app.
- **An app can name any image path** on the server's origin, which the
  display then downloads with the user's cookies.
- **The server speaks plain HTTP.** It must be put behind a reverse proxy
  that terminates TLS; see [Building and running WireOS](building-and-running.md#serving-it-over-https).

Most of these are
[open question 1](open-questions.md#1-where-is-the-security-boundary-around-an-embedded-app)
and the questions after it.
