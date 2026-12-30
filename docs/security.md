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
| The server and the launcher service | The user, and every app | They are the system. The launcher service sees everything every app draws and all input, and is a user's only process that is not sandboxed |
| The launcher app, the home screen | Nobody, with one exception | It is sandboxed and validated like any app, and draws below the other apps only. But it has the `apps` permission: it may request that the service open an app, so it is trusted not to open what the user did not ask for. It has no dependencies but ViewWire's library and WireOS's own ([design decision 15](design-decisions.md#15-the-launcher-is-a-service-and-an-app)) |
| The orchestrator, the home screen with `WIREOS_HOME=orchestrator` | Nobody | It is sandboxed and validated like any app, and has no permission: it has no system channel, and cannot open an app. `WIREOS_HOME` chooses between it and the launcher app ([design decision 17](design-decisions.md#17-the-home-app-is-replaceable-and-the-orchestrator-is-the-default)) |
| The system UI, which draws the system menu of the app in front | Nobody, with one exception | It is sandboxed and validated like any app, its slot is hidden unless the service shows it, and it never covers the bar. It has the `systemUi` permission: it is sent the system menu of the app in front, and may say which of its items the user picked, so it is trusted not to pick what the user did not. It is also sent the conversation of the prompt field, and sends the user's prompts, so it is trusted not to send what the user did not type; a prompt under an app can only ask, since the app asks the user before a change. A prompt from the home screen's field has the model write an app, which is built and run on the server and spends the key's money, bounded as an AI-generated app's prompt is. The service checks that the item is in that system menu and enabled ([design decision 23](design-decisions.md#23-an-apps-system-menu-is-data-and-the-system-ui-draws-it)) |
| The Settings app, which shows and changes every app's settings | Nobody, with one exception | It is sandboxed and validated like any app. It has the `settingsEditor` permission, which no other app has: it reads every app's settings and sets them, so it is trusted not to change what the user did not ask it to. Every value it sets is checked against the app's declaration, as an app's own are, and it cannot read or change anything but settings ([design decision 31](design-decisions.md#31-every-apps-settings-are-app-key-value-in-one-store-that-the-system-keeps)) |
| The agent, which calls the model | Nobody, with the key | It is a process of the system's, not an app, but runs in a sandbox and a cgroup as an app does, with a network and the files a resolver and TLS read, and nothing else of the machine. It holds the OpenRouter key, the server's or the user's own, which it is given on its standard input, and reads what the model returns, which anyone who can put words in an event can steer. It can call only the tools of the app whose prompt runs, and each change asks the user in that app ([LLM integration](llm-integration.md#security)); for a prompt from the home screen's field, only the service's `generator` tools, which write the app's files, build them, and try the app, each in a sandbox of the service's, within 40 rounds and $2 a prompt ([AI-generated apps](generative-apps.md#security)) |
| An AI-generated app | Nobody, less than an app | Its code was written by a model from a description anyone can type, and is untrusted: it is built offline in a sandbox, runs as an app does, without a JIT, with nothing of the machine's `/usr` but its runtime's libraries, with the permission `net` alone, through which the service lets it fetch only hosts it declared and the user allowed; the fetcher, a process of the system's with a network, reaches public addresses only ([AI-generated apps](generative-apps.md#security), mostly proposals) |
| The fetcher, `wireos-fetcher`, which fetches for the area `net` | Nobody | A process of the system's, started on a connection's first fetch, in a sandbox with a network, as the agent is, and the session's directory of pictures. It sees only URLs that the service already allowed, refuses an address that is not public, and decodes each picture and writes it again as PNG, so that a decoder that is attacked runs in a process with no data ([AI-generated apps](generative-apps.md#the-internet)) |
| The build and the trial of an AI-generated app | Nobody | The service runs `tsc` and `bun build` on what the model wrote in bubblewrap with no network, the kit and the sources read-only, 16 MiB of `/tmp` in memory, an app's cgroup, and 90 s; the trial runs the bundle as the app will run, in its sandbox, where every fetch fails ([AI-generated apps](generative-apps.md#how-an-app-is-made)) |
| An app | Nobody | The launcher service validates what an app sends before the display sees it, and starts it in a sandbox, where it sees no files and no processes but its own. What the sandbox does not do yet is below |

## What is in place

- **Users are in different processes.** The server starts a launcher
  service for each connection and only relays messages, so no process
  holds the state of two users
  ([design decision 3](design-decisions.md#3-one-process-per-user-and-one-per-user-and-app)).
- **Apps are in different processes.** An app that crashes or hangs
  takes nothing else down: the launcher service closes it, and the home
  screen is there again. The home screen is an app too, the
  orchestrator or the launcher app: if it exits, the service restarts it, and an app that is open
  keeps running.
- **Each app's process is sandboxed**, the launcher app's too. The
  launcher service starts it in its own namespaces, created by
  bubblewrap
  ([design decision 12](design-decisions.md#12-each-apps-process-starts-in-a-sandbox-made-by-bubblewrap)).
  The app sees a read-only filesystem with its own binary and the
  system libraries, no process but itself, no network, and none of the
  service's environment variables. It cannot write a file anywhere, and
  cannot create namespaces of its own. It exits when its launcher
  service does. Its host name is `wireos`, not the machine's.
  This is the first of [the steps below](#the-sandbox-step-by-step).
- **Each app has limits of memory, tasks, and CPU time.** The
  launcher service starts it in a cgroup of its own, beneath a cgroup
  delegated to the server
  ([design decision 22](design-decisions.md#22-each-app-runs-in-a-cgroup-of-its-own-with-limits)).
  [Its section](#resource-limits) gives the numbers.
- **An app from a container image sees the image and not the machine.**
  The Terminal is one; [its section](#an-app-from-a-container-image)
  says what its sandbox does and what it does not.
- **Keys go to the app in front only.** The launcher service gives the
  keyboard focus to the open app, or to the home app when none is
  open, and passes a key to no other app. An app that is closing, or
  behind another, gets none
  ([design decision 21](design-decisions.md#21-the-launcher-service-gives-keys-and-the-keyboard-focus-to-the-app-in-front)).
- **An app can only name its own layers.** The launcher service remaps
  every layer ID of an app to one it chooses and rewrites each
  operation, so an app cannot change the service's layers or another
  app's
  ([ViewWire's design decision 24](https://github.com/wireos-dev/viewwire/blob/main/docs/design-decisions.md#24-an-app-in-another-process-is-shown-by-an-app-that-stands-in-for-it)).
- **An app's messages are validated before the display sees them.** The
  launcher service applies each transaction to a scene of its own with
  the display's validation code. An app that sends what the display
  would reject, or a message over the stream's size limit, is
  stopped. Without this, the display would reject the service's own
  changes that travel in the same transaction.
- **No app draws on the bar, or over another app.** The bar with the
  Home button is the service's own layers, above every slot, and a press
  on it is delivered to no app. The launcher app's slot is below every
  other app's.
- **An app that does not read is stopped**, once 4 MiB of messages are
  queued for it.
- **A process inherits only its own file descriptors.** A child's
  stream is one end of a socket pair, passed as its standard input, and
  an app with a permission has its system channel as file descriptor 3.
  A child has file descriptors 0, 1, and 2, with a system channel 3,
  and no other: not its siblings' sockets, and nothing the server or
  the launcher service itself inherited, for example from a shell or a
  service manager that leaks an open file. The server does this for the
  launcher service, and the launcher service for every app, with the
  sandbox and without it: before exec, the child sets close-on-exec on
  every descriptor from 3 up, with `close_range`. That needs Linux
  5.11. The server and the launcher service each probe the kernel for
  it at startup, with a call that changes nothing, and on an older
  kernel print what is missing and exit: nothing is started without it.
  On other systems, which have no sandbox either, only what Rust itself
  opened is closed.
- **No descriptor passes from an app to the service.** A descriptor
  that an app attaches to a message, as `SCM_RIGHTS`, on its stream or
  its system channel, is closed by the kernel as the service reads the
  message, since the service reads with no room for one; the message
  itself is taken. `process::tests::a_descriptor_a_child_sends_is_not_kept`
  and `system_channel::link::tests::a_descriptor_an_app_sends_is_not_kept`
  send one and check that no copy of it is left open.
- **An AI-generated app's lack of a network is tested by trying.**
  `generated_network_tests` runs a probe in the very sandbox such an app
  gets, on the kit's Bun with the JIT off, and asserts that every way
  out fails: `fetch` and `WebSocket` to addresses and names, over IPv4
  and IPv6; TCP with `Bun.connect` and `node:net`; UDP with
  `Bun.udpSocket` and `node:dgram`; `node:dns`; a TCP server on the
  host's loopback, an abstract Unix socket, and a Unix socket file that
  the test listens on; the sockets of D-Bus, systemd, `resolved`,
  Docker, and Podman, none of which is visible; raw, packet, and
  netlink sockets, made through Python, `ip`, and `unshare`, and `curl`,
  `wget`, and Bash's `/dev/tcp`, which find no such program; and `bun:ffi`, which refuses to load
  without the JIT. It also checks that `/proc/net` shows loopback alone,
  that the app's network namespace is not the host's, where the fetcher
  runs, and that the app holds no socket but its own. The same probe,
  run outside the sandbox, must reach the three listeners, so that a
  probe that reaches nothing cannot pass. The tests skip themselves,
  with a note, where the kit is not built. They cannot show the absence
  of a bug in the kernel or in bubblewrap, nor what an app reaches
  through the service's own requests, which the tests of `net.fetch`'s
  policy cover; on a host with no route out, the attempts at the
  internet show less.
- **An AI-generated app sees its runtime's libraries and nothing else
  of `/usr`.** Its sandbox binds Bun's ELF interpreter and the shared
  libraries Bun loads, which the interpreter itself lists on the machine
  that runs the app, one file at a time, with the loader's cache: no
  shell, no other program, no setuid file
  ([design decision 37](design-decisions.md#37-an-ai-generated-app-sees-its-runtimes-libraries-and-nothing-else-of-usr)).
  `generated_files_tests` runs a bundle there that walks the whole file
  system and checks that it sees exactly those files, and that it still
  formats dates in time zones and talks over its socket.
- **An app can make only the requests its permissions allow.** The
  requests an app may make over [the system channel](system-channel.md)
  are set by its registry entry. An app without a permission has no
  system channel at all: its file descriptor 3 is closed. The launcher
  app has one permission, `apps`; the system UI one, `systemUi`; the
  Settings app one, `settingsEditor`; the Terminal two, `menu`,
  which lets it set its system menu and be told what was picked in it,
  and `settings`, which lets it read and set its own font size and
  theme and be told when they change, and nothing else; Calendar and
  Reminders `tools`, which makes them MCP servers for the agent, and
  `settings`; Notes those and `menu`; and an AI-generated app `net`
  alone. An app with
  `settings` reaches only its own settings, by its registry entry,
  never by a name it sends.
- **A port's settings file is written by the service and bound
  read-only.** The adapter of a port's declaration names a file in its
  home and a format of the service's; the service writes the user's
  values there, each escaped for the format, in a directory of its own
  of mode 0700, and binds the file read-only, so the port can neither
  change it nor replace it for its next start
  ([unified settings](unified-settings.md#security)).
- **Every request on the system channel is validated**: that it is one
  JSON-RPC 2.0 request of at most 64 KiB, that the app has the
  permission for its method, and that every parameter is of the right
  type and within its range. A method that does not exist and one that
  is not permitted get the same error, so an app cannot probe for what
  exists. `apps.open` takes only the `id` of an app in the registry
  that a user can open, never a path or a program. A system menu is bounded
  in its items, groups, and the length of its labels and ids, and a
  label may hold no control and no bidirectional formatting character;
  `systemUi.pick` takes only the id of an enabled item of the system menu that
  is open. `net.fetch` takes only an `https` URL on port 443 of a host
  name the app declared and the user allowed, with no user name or
  password, at most 4 at once and 60 a minute for each app
  ([system channel](system-channel.md#the-area-net)). An app that sends a
  message that is too long, or does not read its channel, is stopped.
- **Requests are rate-limited.** The service answers at most 32
  requests each time it polls a system channel, and goes on to the
  other apps and to input. An app that sends more than 1,000 requests
  within one second is stopped; the launcher app is then restarted,
  three times in ten seconds at most. `apps.open` starts at most 30
  apps in ten seconds, and is rejected beyond that. Of an app's
  ViewWire messages, the service reads 64 at a time.
- **The WebSocket's `Origin` is checked** against `Host`, so that another
  website cannot open a session from a user's browser. This matters once
  users authenticate with cookies.
- **Dependencies are audited.** `cargo-deny` fails `./scripts/check.sh`
  on any known vulnerability, and on dependencies from any source but
  crates.io and ViewWire's repository.

## An app from a container image

A port of Linux software, which so far is the Terminal, runs in a
container image of its own
([design decision 19](design-decisions.md#19-a-port-is-built-in-a-container-image-and-run-from-its-root-file-system)).
The launcher service starts it with bubblewrap, as every app, with
these differences:

- **Its `/` is the image's root file system**, bound read-only, and not
  a tmpfs with the machine's `/usr`. It sees no file of the machine.
- **It runs as the UID and GID that the image's manifest names**, 1000
  for the Terminal, which have a passwd entry in the image. A manifest
  that names UID or GID 0 is refused. The UID is one inside a user
  namespace: outside, the process is the launcher service's user.
- **It can write its home directory, and nothing else**: a tmpfs of at
  most 32 MiB, empty at each start and gone when the app is closed. A
  write beyond the limit fails. Its pages count against the app's
  memory limit, since a tmpfs page is charged to the cgroup of the
  process that writes it, which a test verifies.
- **It has no network**, no capabilities, no user namespaces of its
  own, and none of the service's environment, like every app. A setuid
  bit means nothing in it, and the image is exported without any.
- **It cannot be started without the sandbox**: with
  `WIREOS_SANDBOX=none` the launcher service refuses, and says why.
- **The manifest is read strictly.** It is written by the build, on the
  same machine and by the same user as the launcher service, and is
  trusted as `out/bin` is; a manifest with a line that is not `key = "value"`,
  a key given twice, another image's name, a relative path, or a path
  with `..` is still refused, and so is one that is a symbolic link, so
  that a mistake in the build stops the app and does not start
  something else.

The Terminal runs a shell, so its user can run any program of the
image, and so can whoever reaches the server, since there is no
authentication. The [resource limits](#resource-limits) keep a shell
from exhausting the machine: a fork bomb stops at 128 tasks, a program
that allocates without end gets the Terminal killed and closed, and
one core is all it can keep busy. Known gaps, all of which apply to
every app and matter more for a shell:

1. **There are no limits for a user**, only for each app, and no limit
   on the number of connections: whoever reaches the server can open
   as many sessions as it lets them, each with a Terminal.
2. **`/proc` shows the machine.** It is a new `/proc` for the app's
   PID namespace, so it lists only the app's processes, but
   `/proc/cpuinfo`, `/proc/meminfo`, `/proc/loadavg`, `/proc/uptime`,
   `/proc/version`, and the like are the machine's: its hardware, its
   kernel, and how busy it is.
3. **`/proc/self/mountinfo` shows the path of the image on the
   machine**, which names the user who runs the launcher service and
   the directory WireOS is in. `/proc/1/cmdline` is bubblewrap's
   command line, with the same path.
4. **Standard output and standard error are the launcher service's**,
   which are the server's: what an app, or a program run in the shell
   that finds those descriptors, writes there is in the server's log,
   without limit and without a mark of which app wrote it.
5. **No seccomp filter.** Every system call can be made; step 5 below.

**The Terminal should not be offered to users who are not trusted until
users authenticate and the first of these is fixed.** A public demo
with the Terminal in it lets any visitor open sessions until their
limits add up to the machine's.

More on what a shell in this sandbox can and cannot reach, as it was
tried, is in
[st's README](https://github.com/wireos-dev/linux-ports/blob/main/ports/st/README.md#what-a-user-of-the-terminal-can-and-cannot-reach).
The Terminal is now the port of Ghostty's core, `linux-ports/ghostty`,
in the same sandbox, from an image of the same base and packages, so
the same holds; its image tests try the home, the files that cannot
be written, and the names of the user and the host again.

## Resource limits

Each app runs in a cgroup v2 of its own, which the launcher service
makes before it starts the app and removes when the app is closed. The
numbers are in `crates/wireos-launcher/src/limits.rs`, each with how it
was chosen:

| Limit | Value | Measured |
|---|---|---|
| Memory, `memory.max` | 256 MiB, its home directory in memory included | The TypeScript apps peaked at 14 to 42 MiB of `memory.peak` while they were used; the Terminal running bash, htop, and vim at 6 MiB, and its home directory adds at most 32 MiB |
| Swap, `memory.swap.max` | None | |
| Tasks, `pids.max` | 128 processes and threads | The TypeScript apps had at most 10, bubblewrap's two included; the Terminal 6 |
| CPU time, `cpu.max` | One core | |
| Core files, `RLIMIT_CORE` | None | |
| Open files, `RLIMIT_NOFILE` | 1024, soft and hard | The apps have 4 to 6 open; the server may have been given 524,288 |

- **An app that exceeds its memory is killed whole**, with
  `memory.oom.group`, not one of its processes, and the launcher
  service closes it as it closes any app that exits: the home screen is
  there again. The out-of-memory killer looks within the app's cgroup
  only, so it never chooses the server, a launcher service, or another
  app. The service's log says that the app ran out of memory.
- **A fork bomb stops at the limit of tasks**: a fork beyond it fails
  with `EAGAIN` in the app, and the rest of the machine is not
  affected. `RLIMIT_NPROC` is not used, since it counts every process
  of the server's Linux user, the other users' apps included.
- **Closing an app kills everything in its cgroup**, with
  `cgroup.kill`, whether its sandbox would have ended it or not: a
  process that an app left in the background, in a session of its own,
  is gone when the app is. When a launcher service ends, the server
  kills everything in that service's cgroup, its apps included.
- **The service's log says what each app used** when it stopped: its
  peak memory and peak tasks, and whether it reached a limit.

The cgroups are arranged as the server takes them: the server is
started in a cgroup delegated to it, moves itself into a child
`server`, and makes `launcher-N` for each connection, in which the
launcher service moves itself into `service` and makes `app-N` for
each app. The server and the launcher services are not limited; they
are trusted, and their memory is that of the system.

Without a delegated cgroup, as with cgroup v1, no user manager of
systemd, or a container that does not delegate one, the server and the
launcher service refuse to start, and say why, unless
`WIREOS_LIMITS=none` says to run apps without limits; the server then
prints a warning. That is for development, like `WIREOS_SANDBOX=none`,
and is the default on systems other than Linux. The rlimits are set
either way.

## The installed service

Installed with `scripts/install-world.sh`, the server runs as a systemd
service, as the system user `wireos`
([design decision 29](design-decisions.md#29-an-installation-is-files-under-optwireos-and-commands-that-register-them)).
Its unit, [`system/wireos.service`](../system/wireos.service), confines
the server, and with it every launcher service and every app, since a
child inherits all of it, beneath the sandbox of each app:

| Directive | What it takes away |
|---|---|
| `CapabilityBoundingSet=`, `AmbientCapabilities=`, `NoNewPrivileges=yes` | Every capability, and any way to gain one, set-user-ID programs included |
| `PrivateUsers=yes` | Every user but root and `wireos`, whose files appear as nobody's |
| `ProtectSystem=strict`, `ProtectHome=yes` | Writing anywhere but the delegated cgroups; `/home`, `/root`, and `/run/user` |
| `PrivateTmp=yes`, `PrivateDevices=yes`, `PrivateIPC=yes` | The machine's `/tmp`, its devices but the pseudo-devices, its System V IPC |
| `ProtectKernelModules=yes`, `ProtectClock=yes`, `ProtectProc=invisible` | Loading modules, setting the clock, seeing other users' processes |
| `RestrictAddressFamilies=`, `RestrictNamespaces=` | Sockets other than IP, Unix, and netlink; the time namespace |
| `SystemCallFilter=@system-service @mount` and bubblewrap's calls | Every system call outside them, with `EPERM` |

`/opt/wireos` is root's and read-only to `wireos`, and the service
writes only to its private `/tmp`: the settings files of ports, the
sources and bundles of AI-generated apps, and the pictures fetched for
a connection, each in a directory of mode 700 that is removed when the
connection ends. Directives that would break bubblewrap or the
delegated cgroups are left out, and the unit says what each breaks:
`ProtectControlGroups`, `ProtectKernelTunables`, `ProtectKernelLogs`,
`ProcSubset=pid`, `ProtectHostname`, and `RestrictSUIDSGID`.
`MemoryDenyWriteExecute` is left out, and is to stay out: Bun's JIT
needs memory that is both writable and executable, and with the
directive an app in TypeScript runs without its JIT. When the unit was
written, a loop measured 7 times slower so; which loop was not
recorded. An AI-generated app runs without a JIT by choice, with
`BUN_JSC_useJIT=0`, and there another hot loop took 436 ms instead of
202 ms, 2.2 times slower
([AI-generated apps](generative-apps.md#decided-no-jit)). The two are
different loops, not one measured twice: how much slower code is
without a JIT depends on the code. The owner judged the penalty too
high for every app. So a flaw in an app, or in the server, can write code
into memory and run it; the sandbox, the system call filter, and the
missing capabilities still bound what that code can do. Turning it on
for the apps that are not in TypeScript alone would need the sandbox to
set it for each app, not the unit for all.

## What is not protected yet

- **There is no authentication.** Anyone who can reach the server gets
  a launcher service. Each connection counts as a different user.
- **The server and the launcher services are not sandboxed**, and
  all run as the same Linux user. Installed as a service, they are
  confined by its unit ([above](#the-installed-service)), but not from
  one another. A compromised launcher service can read the other
  users' data
  ([open question 2](open-questions.md#2-which-linux-user-does-each-process-run-as)).
- **Without bubblewrap there is no sandbox.** On systems other than
  Linux, and with `WIREOS_SANDBOX=none`, an app runs with the launcher
  service's privileges. That is for development only.
- **The launcher app can open any app, at any time.** The service
  cannot tell a request that follows a tap from one that does not, and
  the user is not prompted. It can also report any position on the
  screen for an app's icon, which is where the service then draws the
  copy of the icon; the copy has the registry's color and glyphs, and
  is under the bar and the open app.
- **The service parses JSON from an app**, so its JSON parser is part
  of the trusted computing base
  ([design decision 16](design-decisions.md#16-an-app-asks-the-system-through-a-system-channel)).
- **The rate limits are coarse.** Up to 1,000 requests a second
  are answered, each with a list of the apps if the launcher app asks
  for one, and the launcher app can be made to exit and be restarted
  three times every ten seconds. A user who presses the copy of a
  closing app's icon starts the app without a request, and without a
  limit. An app's ViewWire messages are not rate-limited.
- **There are no resource limits for a user**, only for each app
  ([above](#resource-limits)): none on the number of connections, on
  what all of a user's apps take together, or on the message rate. The
  launcher services and the server have no limits either. The
  display's limit of 50,000 layers is shared by the launcher service,
  the launcher app, and the apps, with no quota for each. Step 2 below.
- **Disk I/O is not limited.** An app can write only to memory, but
  can read its files as fast as the disk allows.
- **An app has no network access of its own.** An AI-generated app
  fetches through the area `net`, from hosts it declared and the user
  allowed; no other app has that permission, and a port or an app that
  needs a network of its own cannot have one. Step 4 below.
- **An app can make any syscall** that a service can. The installed
  service's filter ([above](#the-installed-service)) leaves out the
  calls of debuggers, of modules, of the clock, and the like, and
  applies to every app, but there is no filter for each app. The
  sandbox restricts what an app can name, not the kernel's attack
  surface, so a kernel vulnerability is within its reach. Step 5
  below.
- **An app owns its slot's pixels.** It can spoof the home screen or
  another app, but cannot draw over the bar.
- **The system UI draws an app's text.** A system menu's labels are the app's,
  so an app can write a label that reads as the system's. The panel
  says whose system menu it is, with the registry's name and color, and a
  label cannot reorder the text with bidirectional characters, but the
  user is not otherwise warned. The system UI can pick any enabled
  item of the system menu that is open without a tap, which the service
  cannot tell from one that follows a tap.
- **The user's own OpenRouter API key is in the launcher service's
  memory** for the connection: it is never written to the settings
  store, a file, or the log, and never sent to an app or the display;
  only the Settings app, with `settingsEditor`, can give it or take it
  back, and nothing says it back
  ([LLM integration](llm-integration.md#the-users-own-key)). The display
  has it as it is typed, in a text field with no secret kind, though
  the Settings app shows marks in its place. An app that escaped its
  sandbox could read the service's memory, as it could the server's
  key.
- **The agent reaches the whole internet**, where it should reach
  OpenRouter alone, and a public demo with a key spends it for every
  visitor, on GPT-6 Luna and DeepSeek V4.1 Flash alone, the cheapest
  choices, with no limit on
  rate or spending but 8 rounds with the model for a prompt under an
  app, and 40 rounds and $2 for one that writes an app, and 12
  AI-generated apps a connection. The model's words, shown in the system UI's
  conversation area, are the model's, and can say anything
  ([open question 12](open-questions.md#12-what-of-the-llm-integration-is-not-decided)).
- **An app can name any image path** on the server's origin, which the
  display then fetches with the user's cookies.
- **The server speaks plain HTTP.** It must be put behind a reverse proxy
  that terminates TLS; see [Building and running WireOS](building-and-running.md#serving-it-over-https).

## The sandbox, step by step

Each step is added around the apps, without changing them
([Processes and sandboxes](multiprocess-sandbox.md#goals)).

| Step | What it adds | Status |
|---|---|---|
| 1. Namespaces | An app sees only its own binary, the system libraries, and its own processes; it has no network and no writable filesystem | In place |
| 2. Limits | Memory, process count, and CPU time of each app and of each user, with cgroups. Needs a delegated cgroup, as systemd gives a service | In place for each app ([above](#resource-limits)). Planned (P2) for each user |
| 3. An image for each app | The app's rootfs comes from an image of its own, built from source, instead of the host's `/usr`: every app brings its libraries and its runtime, and sees no binary it did not bring ([design decision 7](design-decisions.md#7-containers-are-the-preferred-isolation), [open question 3](open-questions.md#3-how-are-apps-put-in-containers)) | In place for a port, the Terminal, whose image is Debian's packages and not built from source ([above](#an-app-from-a-container-image)). Planned (P2) for the other apps |
| 4. Rules for the network | An app reaches the hosts listed in its registry entry, and no others; needs a proxy or a firewall for each app's network namespace. With it, per-user storage that an app may write | In place, differently, for AI-generated apps: no network namespace of their own with a route out, and fetches that the service allows and the fetcher makes, through the area `net` ([design decision 35](design-decisions.md#35-a-model-writes-an-app-from-a-description-which-is-built-offline-and-runs-as-an-untrusted-app-without-a-jit)). Planned (P2) for the other apps, and per-user storage |
| 5. A filter for system calls | With seccomp, an app can make only the syscalls an app needs | Planned (P2) |

Steps 1 and 2 are what an app in TypeScript with third-party
dependencies needs before it runs
([design decision 11](design-decisions.md#11-widgets-and-everything-above-them-are-written-in-typescript)).
Until step 4, an app that needs the network cannot run in the sandbox,
unless what it needs is what the area `net` gives.

Most of what else is not protected is
[open question 1](open-questions.md#1-where-is-the-security-boundary-around-an-embedded-app)
and the questions after it.
