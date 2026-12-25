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
| An app | Nobody | The launcher checks what an app sends before the display sees it, and starts it in a sandbox, where it sees no files and no processes but its own. What the sandbox does not do yet is below |

## What is in place

- **Users are in different processes.** The server starts a launcher
  process for each connection and only passes messages on, so no process
  holds the state of two users
  ([design decision 3](design-decisions.md#3-one-process-per-user-and-one-per-user-and-app)).
- **Apps are in different processes.** An app that crashes or hangs
  takes nothing else down: the launcher returns to the home screen.
- **Each app's process is in a sandbox.** The launcher starts it in
  namespaces of its own, made by bubblewrap
  ([design decision 12](design-decisions.md#12-each-apps-process-starts-in-a-sandbox-made-by-bubblewrap)).
  The app sees a read-only file system that holds its own program and
  the system's libraries, no process but itself, no network, and nothing
  of the launcher's environment. It cannot write a file anywhere, and
  cannot make namespaces of its own. It ends when its launcher does.
  This is the first of [the steps below](#the-sandbox-step-by-step).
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
- **The server and the launchers are not in a sandbox**, and all run as
  the same Linux user. A launcher that is compromised can read what the
  other users' launchers hold
  ([open question 2](open-questions.md#2-which-linux-user-does-each-process-run-as)).
- **Without bubblewrap there is no sandbox.** On systems other than
  Linux, and with `WIREOS_SANDBOX=none`, an app can do whatever the
  launcher can. That is for development only.
- **Nothing limits what a user or an app costs**: the number of
  connections, of processes, their memory, their processor time, or the
  rate of messages. The display's limit of 50,000 layers is shared by
  the launcher and its apps, with no share set aside for each. Step 2
  below.
- **An app has no network at all**, where it should have the hosts it
  was given and no others. Step 4 below.
- **An app can make any system call.** The sandbox takes away what an
  app can name, not what it can ask of the kernel, so a flaw in the
  kernel is within its reach. Step 5 below.
- **An app owns its slot's pixels.** It can draw a copy of the launcher
  or of another app.
- **An app can name any image path** on the server's origin, which the
  display then downloads with the user's cookies.
- **The server speaks plain HTTP.** It must be put behind a reverse proxy
  that terminates TLS; see [Building and running WireOS](building-and-running.md#serving-it-over-https).

## The sandbox, step by step

Each step is added around the apps, without changing them
([Processes and sandboxes](multiprocess-sandbox.md#goals)).

| Step | What it adds | Status |
|---|---|---|
| 1. Namespaces | An app sees only its own program, the system's libraries, and its own processes; it has no network and can write nowhere | In place |
| 2. Limits | The memory, the number of processes, and the processor time of each app and of each user, with cgroups. Needs a cgroup that the server may divide, as systemd gives a service | Planned (P1) |
| 3. An image for each app | The app's file system comes from an image of its own, built from source, instead of the machine's `/usr`: every app brings its libraries and its runtime, and sees no program it did not bring ([design decision 7](design-decisions.md#7-containers-are-the-preferred-isolation), [open question 3](open-questions.md#3-how-are-apps-put-in-containers)) | Planned (P2) |
| 4. Rules for the network | An app reaches the hosts its entry in the registry names, and no others; needs a proxy or a firewall for each app's network namespace. With it, storage that an app may write, for each user | Planned (P2) |
| 5. A filter for system calls | With seccomp, an app can make only the system calls an app needs | Planned (P2) |

Steps 1 and 2 are what an app in TypeScript with packages from others
needs before it runs
([design decision 11](design-decisions.md#11-widgets-and-everything-above-them-are-written-in-typescript)).
Until step 4, an app that needs the network cannot run in the sandbox.

Most of what else is not protected is
[open question 1](open-questions.md#1-where-is-the-security-boundary-around-an-embedded-app)
and the questions after it.
