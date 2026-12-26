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
| The display, on the device | Nobody | A modified display can send any message. The server and the launcher service treat what it sends as untrusted input |
| The server and the launcher service | The user, and every app | They are the system. The launcher service sees everything every app draws and all input, and is the one process of a user that is not in a sandbox |
| The launcher app, the home screen | Nobody, but for one thing | It is in a sandbox and is checked like any app, and draws below the other apps only. But it has the permission `apps`: it may ask the service to open an app, so it is trusted not to open what the user did not ask for. It uses no packages but ViewWire's library and WireOS's own ([design decision 15](design-decisions.md#15-the-launcher-is-a-service-and-an-app)) |
| An app | Nobody | The launcher service checks what an app sends before the display sees it, and starts it in a sandbox, where it sees no files and no processes but its own. What the sandbox does not do yet is below |

## What is in place

- **Users are in different processes.** The server starts a launcher
  service for each connection and only passes messages on, so no process
  holds the state of two users
  ([design decision 3](design-decisions.md#3-one-process-per-user-and-one-per-user-and-app)).
- **Apps are in different processes.** An app that crashes or hangs
  takes nothing else down: the launcher service closes it, and the home
  screen is there again. The home screen is an app too, the launcher
  app: if it ends, the service starts it again, and an app that is open
  keeps running.
- **Each app's process is in a sandbox**, the launcher app's too. The
  launcher service starts it in namespaces of its own, made by
  bubblewrap
  ([design decision 12](design-decisions.md#12-each-apps-process-starts-in-a-sandbox-made-by-bubblewrap)).
  The app sees a read-only file system that holds its own program and
  the system's libraries, no process but itself, no network, and nothing
  of the service's environment. It cannot write a file anywhere, and
  cannot make namespaces of its own. It ends when its launcher service
  does.
  This is the first of [the steps below](#the-sandbox-step-by-step).
- **An app can only name its own layers.** The launcher service gives
  every layer of an app an ID of its own choosing and rewrites each
  operation, so an app cannot change the service's layers or another
  app's
  ([ViewWire's design decision 24](https://github.com/wireos-dev/viewwire/blob/main/docs/design-decisions.md#24-an-app-in-another-process-is-shown-by-an-app-that-stands-in-for-it)).
- **An app's messages are validated before the display sees them.** The
  launcher service applies each transaction to a scene of its own with
  the display's validation code. An app that sends what the display
  would reject, or more than the stream allows in one message, is
  stopped. Without this, the display would reject the service's own
  changes that travel in the same transaction.
- **No app draws on the bar, or over another app.** The bar with the
  Home button is the service's own layers, above every slot, and a press
  on it goes to no app. The launcher app's slot is below every other
  app's.
- **An app that does not read is stopped**, once 4 MiB of messages wait
  for it.
- **A process gets only its own descriptors.** A child's stream is one
  end of a socket pair, passed as its standard input, and an app with a
  permission has its system channel as descriptor 3. A child has the
  descriptors 0, 1, and 2, with a system channel 3, and no other: not
  its siblings' sockets, and nothing the server or the launcher service
  was itself started with, as by a shell or a service manager that
  leaves a file open. The server does this for the launcher service,
  and the launcher service for every app, in the sandbox and without
  it: the new process marks every descriptor from 3 up, with
  `close_range`, to close as it becomes the program. That needs Linux
  5.11. The server and the launcher service each ask the kernel for it
  as they start, with a call that marks nothing, and on an older kernel
  print what is missing and exit: nothing is started without it. On
  other systems, which
  have no sandbox either, only what Rust itself opened is closed.
- **An app asks the system only for what its permissions name.** What an
  app may ask, over [the system channel](system-channel.md), is in its
  entry in the registry. An app without a permission, which is every
  app a user can open, has no system channel at all: its descriptor 3
  is closed. The launcher app has one permission, `apps`.
- **Every request on the system channel is checked**: that it is one
  JSON-RPC 2.0 request of at most 64 KiB, that the app has the
  permission for its method, and that every parameter is of the right
  type and within its range. A method that does not exist and one that
  is not permitted are refused alike, so an app cannot learn what
  exists. `apps.open` takes only the `id` of an app in the registry
  that a user can open, never a path or a program. An app that sends a
  message that is too long, or does not read its channel, is stopped.
- **How often an app asks is limited.** The service answers at most 32
  requests each time it looks at a system channel, and goes on to the
  other apps and to input. An app that sends more than 1,000 requests
  within one second is stopped; the launcher app is then started again,
  three times in ten seconds at most. `apps.open` starts at most 30
  apps in ten seconds, and is refused beyond that. Of an app's ViewWire
  messages, the service takes 64 at a time.
- **The WebSocket's `Origin` is checked** against `Host`, so that another
  website cannot open a session from a user's browser. This matters once
  users log in with cookies.
- **Dependencies are checked.** `cargo-deny` fails `./scripts/check.sh`
  on any known vulnerability, and on dependencies from anywhere but
  crates.io and ViewWire's repository.

## What is not protected yet

- **There is no login.** Anyone who can reach the server gets a launcher
  service. Each connection counts as a different user.
- **The server and the launcher services are not in a sandbox**, and
  all run as the same Linux user. A launcher service that is
  compromised can read what the other users' hold
  ([open question 2](open-questions.md#2-which-linux-user-does-each-process-run-as)).
- **Without bubblewrap there is no sandbox.** On systems other than
  Linux, and with `WIREOS_SANDBOX=none`, an app can do whatever the
  launcher service can. That is for development only.
- **The launcher app can open any app, at any time.** The service
  cannot tell a request that follows a tap from one that does not, and
  the user is not asked. It can also say that an app's icon is anywhere
  on the screen, which is where the service then draws the copy of the
  icon; the copy has the registry's color and glyphs, and is under the
  bar and the open app.
- **The service parses JSON from an app**, so its JSON parser is part
  of what is trusted
  ([design decision 16](design-decisions.md#16-an-app-asks-the-system-through-a-system-channel)).
- **The limits on requests are coarse.** Up to 1,000 requests a second
  are answered, each with a list of the apps if the launcher app asks
  for one, and the launcher app can be made to end and be started again
  three times every ten seconds. A user who presses the copy of a
  closing app's icon starts the app without a request, and without a
  limit. An app's ViewWire messages are not counted.
- **Nothing limits what a user or an app costs**: the number of
  connections, of processes, their memory, their processor time, or the
  rate of messages. The display's limit of 50,000 layers is shared by
  the launcher service, the launcher app, and the apps, with no share
  set aside for each. Step 2
  below.
- **An app has no network at all**, where it should have the hosts it
  was given and no others. Step 4 below.
- **An app can make any system call.** The sandbox takes away what an
  app can name, not what it can ask of the kernel, so a flaw in the
  kernel is within its reach. Step 5 below.
- **An app owns its slot's pixels.** It can draw a copy of the home
  screen or of another app, but not over the bar.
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
