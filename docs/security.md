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
| The agent, which calls the model | Nobody, with the key | It is a process of the system's, not an app, but runs in a sandbox and a cgroup as an app does, with a network and the files a resolver and TLS read, and nothing else of the machine. It holds the OpenRouter key, the server's or the user's own, which it is given on its standard input, and reads what the model returns, which anyone who can put words in an event can steer. It can call only the tools of the app whose prompt runs, and each change asks the user in that app ([LLM integration](llm-integration.md#security)); for a prompt from the home screen's field, only the service's `generator` tools, which write the app's files, build them, and try the app, each in a sandbox of the service's, within 80 rounds and $2 a prompt ([AI-generated apps](generative-apps.md#security)) |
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
- **The Terminal runs under a seccomp filter**, a denylist after
  Docker's default profile, that refuses the system calls of the
  kernel's administration and those most often used to attack it
  ([design decision 40](design-decisions.md#40-the-terminal-runs-under-a-seccomp-denylist-after-dockers-default-profile)).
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
- **The system's notices are the service's.** The demo's notice that
  nothing is kept, and the one that says why an app cannot open, are
  the service's own layers, above every slot and the bar, and take
  every press until OK. No app can hide one, and an app's imitation of
  one stays in its slot, under the bar.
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
- **It runs under a seccomp filter**, a denylist after Docker's
  default profile, which bubblewrap installs just before the program
  starts and which every process it starts inherits
  ([design decision 40](design-decisions.md#40-the-terminal-runs-under-a-seccomp-denylist-after-dockers-default-profile)).
  The calls in the table below fail with `EPERM`; `clone3` fails with
  `ENOSYS`, so that the C library falls back to `clone`, whose flags
  the filter can read; and a call of another architecture, i386's,
  32-bit Arm's, or x32's, kills the process.
- **It cannot be started without the sandbox**: with
  `WIREOS_SANDBOX=none` the launcher service refuses, and says why.
- **The manifest is read strictly.** It is written by the build, on the
  same machine and by the same user as the launcher service, and is
  trusted as `out/bin` is; a manifest with a line that is not `key = "value"`,
  a key given twice, another image's name, a relative path, or a path
  with `..` is still refused, and so is one that is a symbolic link, so
  that a mistake in the build stops the app and does not start
  something else.

| Denied | Why |
|---|---|
| `kexec_load`, `kexec_file_load`, `init_module`, `finit_module`, `delete_module` | Loading and replacing the kernel and its modules |
| `bpf`, `perf_event_open` | Programs that run in the kernel, and its counters: both have been the way to many exploits of the kernel |
| `userfaultfd` | A page fault that user space answers, which makes races in the kernel easy to win |
| `add_key`, `request_key`, `keyctl` | The kernel's keyrings, which are not in a namespace |
| `mount`, `umount2`, `pivot_root`, `open_tree`, `move_mount`, `fsopen`, `fsconfig`, `fsmount`, `fspick`, `mount_setattr` | Mounting, by the old interface and the new |
| `unshare`, `setns`, `clone` with a flag of a new namespace | Namespaces, in which a process holds capabilities and so reaches more of the kernel; `--disable-userns` already refuses a user namespace |
| `io_uring_setup`, `io_uring_enter`, `io_uring_register` | An interface of its own to most of the kernel, which bypasses what the other calls are checked by, and the source of many of its bugs |
| `open_by_handle_at`, `name_to_handle_at` | Files by handle, which escaped Docker's containers in 2014 |
| `settimeofday`, `clock_settime`, `clock_adjtime`, `adjtimex`, `swapon`, `swapoff`, `acct`, `quotactl`, `quotactl_fd`, `reboot` | The machine's clock, swap, accounting, quotas, and power |
| `syslog`, `fanotify_init` | The kernel's log, and watching every file of a mount |
| `mbind`, `set_mempolicy`, `set_mempolicy_home_node`, `migrate_pages`, `move_pages` | Where memory is placed among NUMA nodes, which Docker allows only with `CAP_SYS_NICE` |
| `lookup_dcookie`, `vhangup`, `uselib`, `ustat`, `sysfs`, `_sysctl`, `nfsservctl` | Old interfaces that nothing current uses |
| `iopl`, `ioperm` | The hardware's I/O ports |
| `personality` but with 0, 8, 0x20000, 0x20008, or 0xffffffff | Turning off address space randomization, or making data executable; Linux's own personality, 32-bit, `UNAME26`, and asking for the current one stay, for `setarch` and `uname` |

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
4. **Standard output and standard error go to the server's log**, but
   not as they are: they are a pipe that the launcher service reads,
   and each line an app, or a program run in the shell that finds
   those descriptors, writes there is logged after `app NAME wrote:`,
   with its control characters, escapes included, and the
   bidirectional formatting characters written as `\u{1b}`, cut at
   1024 bytes, and no more than 100 lines of an app in 10 seconds,
   with one line that says how many more were dropped
   (`crates/wireos-launcher/src/app_output.rs`). The shell's own
   descriptors are the Terminal's pseudoterminal, not these.
5. **The seccomp filter is a denylist.** Every system call it does not
   name can be made, so a vulnerability of the kernel in a call that
   ordinary programs make, such as in its network stack, its file
   systems, or its memory management, is within a shell's reach; an
   allowlist for the native and AI-generated apps is step 5 below.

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
connection ends; and to its cache, `/var/cache/wireos`, which
`CacheDirectory=` gives it ([below](#the-cache-of-the-background-photo)). Directives that would break bubblewrap or the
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

### The cache of the background photo

The server downloads the home screen's background photo from the
`media` repository on GitHub, at `raw.githubusercontent.com`, and keeps the original, as downloaded, in a directory of the
service's: `/var/cache/wireos` when installed, the unit's
`CacheDirectory=`, mode 700, owned by `wireos`; `out/cache` with
`scripts/start-world.sh`. The server pins the photo's SHA-256 in its
code, next to its URL (`crates/wireos-server/src/remote_images.rs`). A
download with another hash is refused and not kept, and a file read
from the cache is used only if it has that hash; any other is removed,
said in the log, and the photo downloaded again. So nothing in the
cache is trusted: the decoder parses only the bytes the hash pins,
whether they came from the network or the disk, and what is served is
always what the server scaled and encoded from them, never a file of
the cache. The cache holds the original, not the scaled image, for
that reason.

Only the user `wireos`, which the server and the launcher services run
as, and root can write the directory. No sandbox binds it: nothing
under `/var` is bound into one, and of `out/` only the programs, the
generator's kit, and the ports' images, read-only; what a sandbox may
write, the fetcher's session directory and a build's output, are
directories made for them alone, elsewhere. A launcher service, which is not sandboxed
([below](#what-is-not-protected-yet)), can rewrite the file, but the
server then discards it and downloads the photo again: the most it
achieves is a download, which a launcher service could make anyway.
The server refuses a cache directory that is not a directory, is a
symbolic link, is another user's, or that others may write, and then
does not start, saying why, as it does without one: such a directory is
a mistake to fix, not a state to run in. A file is written to a new
temporary file, with `O_EXCL` and `O_NOFOLLOW`, mode 600, synced, and
renamed over the old one, so that a crash leaves no part of a file
under the name that is read; the file is opened with `O_NOFOLLOW` and
read only if it is a regular file, at most 64 MiB. Each file is named
for its hash, so there is one for each pinned photo, and the server
removes those of hashes it no longer pins, and temporary files a crash
left, by their names; it touches no other file there.

## What the tests check

Every security check that the test suite makes, by process and
sandbox, with the test or group that makes it. `./scripts/check.sh`
runs all of them; a test that needs bubblewrap, the generator's kit,
a port's image, or a delegated cgroup skips itself, with a note, where
it is missing. Add a line here with each new security test. Paths are
under `crates/wireos-launcher/src/` unless they say otherwise.

### Every app's sandbox

- `sandbox::inside::it_sees_none_of_the_machines_files`: an app sees
  only its program and the system's libraries, read-only.
- `sandbox::inside::it_cannot_write_anywhere`: the root, `/dev`, and
  `/app` are read-only.
- `sandbox::inside::it_sees_no_other_process`: a PID namespace of its own.
- `sandbox::inside::it_has_no_network_and_no_environment`: loopback
  alone, and none of the launcher's variables.
- `sandbox::inside::it_does_not_see_the_machines_host_name`: the host
  name is `wireos`.
- `sandbox::inside::it_cannot_make_namespaces_of_its_own`:
  `--disable-userns`, and no capability.
- `sandbox::inside::its_standard_input_is_still_the_socket` and
  `killing_bubblewrap_ends_the_program`: the link survives the sandbox,
  and the app dies with it.
- `sandbox::tests::the_agent_has_the_network_and_what_finds_hosts_and_an_app_has_neither`:
  only the agent's sandbox shares the network and binds `/etc/resolv.conf`.
- `sandbox::tests::without_a_sandbox_the_program_is_started_as_it_is`,
  `the_variable_names_the_sandbox`: `WIREOS_SANDBOX` takes `bwrap` or
  `none` and nothing else.

### An app from a container image

- `sandbox::inside_image::it_sees_the_image_and_none_of_the_machines_files`.
- `sandbox::inside_image::it_is_the_user_of_the_image_on_a_host_of_the_sandbox`.
- `sandbox::inside_image::it_can_write_its_home_directory_and_nothing_else`
  and `its_home_directory_holds_no_more_than_its_limit`.
- `sandbox::inside_image::it_has_no_network_no_environment_and_no_other_process`.
- `sandbox::inside_image::it_reaches_neither_the_hosts_loopback_nor_its_abstract_sockets_nor_the_metadata_server`:
  tried from the Terminal's image with `bash`'s `/dev/tcp`, against a
  listener on the host's loopback and an abstract socket that the same
  script reaches from outside.
- `sandbox::tests::an_image_is_started_with_its_root_its_user_and_a_home_in_memory`,
  `a_settings_file_is_bound_read_only_into_the_home_directory_and_nowhere_else`,
  `an_image_cannot_be_started_without_a_sandbox`: the exact arguments,
  `--seccomp 9` with the filter's file opened as descriptor 9 among
  them, and no file of the machine.
- `seccomp::tests::what_is_denied_fails_with_its_error_number`,
  `what_a_program_uses_is_allowed`, `a_call_of_another_architecture_kills`,
  `the_program_is_laid_out_as_the_kernel_reads_it`: the filter of the
  ports, run instruction by instruction as the kernel would, denies
  each call of its list, `clone` with a namespace's flag, and
  `personality` but for its five values, kills a call of i386, 32-bit
  Arm, or x32, and allows the rest.
- `seccomp_tests::the_seccomp_filter_is_installed_and_its_descriptor_closed`:
  in the Terminal's sandbox, one more filter than the tests have, and
  no descriptor 9.
- `seccomp_tests::what_the_seccomp_filter_denies_fails_with_eperm`:
  `mount`, `unshare`, `setns`, `clone` with `CLONE_NEWUSER`, `keyctl`,
  `userfaultfd`, `io_uring_setup`, `perf_event_open`, `bpf`, and
  `personality` with `ADDR_NO_RANDOMIZE` fail with `EPERM`, each with
  arguments that would otherwise give another answer; `clone3` fails
  with `ENOSYS`.
- `seccomp_tests::a_system_call_of_another_architecture_kills_the_program`:
  a call of x32, and one of i386 through `int 0x80`, end the program
  with `SIGSYS`.
- `seccomp_tests::under_the_seccomp_filter_a_shell_and_its_programs_still_work`:
  pipes, processes in the background, `timeout`, `ps`, and `setarch`.
- `seccomp_tests::machine_programs::python_runs_threads_and_processes`,
  `bun_runs_with_its_jit_workers_and_child_processes`,
  `git_makes_a_repository_and_commits`: under the same filter, with the
  machine's programs, what an agent that needs a shell would run.
- `image::tests`: a manifest whose program or home directory could leave
  the image, whose user is root, or that is a symbolic link, is refused.
- `settings::tests::a_directory_of_choices_that_is_or_passes_through_a_link_is_refused`,
  `at_most_4096_choices_are_read_from_a_directory`.

### An AI-generated app

- `generated_files_tests::it_sees_only_the_runtimes_libraries_and_the_loaders_cache`:
  a bundle walks the whole file system and finds exactly Bun's
  interpreter and libraries and `/etc/ld.so.cache`
  ([design decision 37](design-decisions.md#37-an-ai-generated-app-sees-its-runtimes-libraries-and-nothing-else-of-usr)).
- `generated_files_tests::it_has_no_shell_no_interpreter_and_no_other_program`:
  no `sh`, `bash`, `python3`, `perl`, `curl`, `sudo`, `su`, `mount`, or
  `unshare`.
- `generated_files_tests::it_has_no_setuid_or_setgid_file_and_no_symbolic_link`.
- `generated_files_tests::it_formats_dates_in_time_zones` and
  `it_talks_to_the_launcher_over_its_standard_input`: the narrowed
  sandbox still runs an app.
- `runtime_files::tests`: the interpreter is read from the ELF header,
  each library from the loader's list, and a missing library or a
  relative path is refused.
- `sandbox::tests::a_generated_app_runs_without_a_jit_with_its_bundle_and_bun_alone`:
  `BUN_JSC_useJIT=0`, the two files of the kit, no network, no
  `node_modules`, and never without a sandbox.
- `sandbox::tests::a_generated_app_has_no_writable_and_executable_memory`:
  after a hot loop, no `rwx` mapping.
- `generated_network_tests`, each a group of attempts from inside the
  sandbox, all of which must fail:
  - `it_cannot_fetch_by_address_or_by_name`: `fetch` over HTTP and HTTPS.
  - `it_cannot_open_a_websocket`.
  - `it_cannot_connect_over_tcp_with_bun_or_node`: `Bun.connect`, `node:net`.
  - `it_cannot_send_udp_or_look_up_a_name`: `Bun.udpSocket`,
    `node:dgram`, `node:dns`.
  - `it_cannot_reach_ipv6`.
  - `its_loopback_is_not_the_hosts`: a server on the host's loopback.
  - `it_cannot_reach_the_hosts_abstract_unix_sockets`, also not in
    `/proc/net/unix`.
  - `it_sees_none_of_the_hosts_unix_socket_files`: the test's own, D-Bus,
    systemd, `resolved`, the journal, Docker, Podman, and the user's
    runtime directory.
  - `it_cannot_make_raw_sockets_or_change_its_network`: raw, packet, and
    netlink sockets, `ip`, `unshare`.
  - `the_programs_it_starts_have_no_network_either`: `curl`, `wget`.
  - `it_cannot_load_native_code_with_ffi`: `bun:ffi`.
  - `it_holds_no_socket_but_its_standard_input`.
  - `it_is_in_neither_the_hosts_network_namespace_nor_the_fetchers`.
  - `it_sees_only_loopback`: `/proc/net/dev` and `/sys/class/net`.
  - `the_probe_reaches_the_hosts_listeners_from_outside_the_sandbox`:
    the control, so that a probe that reaches nothing cannot pass.
- `generator::tests::a_generated_entry_has_no_permission_but_the_network_through_the_system`.
- `generator::tests::a_spec_is_checked_before_it_is_on_the_home_screen`:
  a name of the system's or of a registered app is refused.
- `generator::tests::a_host_is_a_name_and_never_an_address`.
- `generator::tests::the_work_directory_is_private_and_goes_with_the_generator`.
- `generator::tests::a_change_starts_from_the_version_that_runs_replaces_it_and_can_be_undone`:
  a change of an AI-generated app is built and tried before it replaces
  the app, from the files of the version that runs, and cannot make
  another app; `service::change_tests` checks that it goes through the
  generator's tools of that prompt alone, and that a change not finished
  leaves the old version running.
- `generator::files::tests::a_path_is_one_name_in_src`,
  `the_sources_stay_within_their_bounds`: what the model writes stays in
  `src`, within its limits.
- `generator::files::tests::an_edit_stays_within_its_bounds`,
  `several_replacements_apply_in_order_or_not_at_all`, and
  `generator::tests::edit_file_makes_several_replacements_or_none`: an
  `edit_file` makes at most 32 replacements, of texts no longer than a
  file, and one that does not apply, or arguments that are not what it
  takes, change nothing.

### The build of an AI-generated app

- `sandbox::tests::a_build_has_no_network_and_sees_the_kit_read_only_and_writes_only_out`.
- `generator::build::tests::what_a_step_prints_is_cut`.
- `generator::build::tests::a_bundle_that_is_a_link_or_not_a_file_is_no_bundle`:
  a symbolic link, a FIFO, or a directory where the bundle should be.

### The network an app is given: `net.fetch` and the fetcher

- `net::tests::only_https_urls_of_host_names_on_port_443_are_taken`.
- `net::tests::a_refused_host_stays_refused_and_an_undeclared_one_is_never_asked_about`.
- `net::tests::a_host_is_asked_about_once_and_the_answer_is_kept_for_the_session`.
- `net::tests::fetches_are_limited_at_once_and_in_a_minute`.
- `net::tests::a_new_version_keeps_the_answers_about_the_hosts_it_still_declares_and_no_others`
  and `another_app_at_the_place_loses_what_the_one_before_was_allowed`:
  a change of an AI-generated app keeps the user's answer about a host
  only while the new version still declares it, and a host it newly
  declares is asked about again
  ([design decision 38](design-decisions.md#38-a-field-under-an-ai-generated-app-changes-it-from-its-files-as-they-are-through-the-same-tools)).
- `service::net_tests`: the user is asked by the service; a host not
  allowed or not declared, or an app without `net`, is refused; closing
  the app refuses what waited.
- `sandbox::tests::the_fetcher_has_the_network_and_writes_only_the_sessions_pictures`.
- `wireos-fetcher`'s `address::tests`: private, loopback, link-local,
  CGNAT, and metadata addresses are refused, and so are the rest of
  IPv6's `::/8` and the local-use NAT64 prefix.
- `wireos-fetcher`'s `fetch::tests`: those hosts and plain HTTP are
  refused, every redirect is checked and at most 5 are followed, a
  redirect nowhere, to a user name and password, or to another scheme
  is refused, an error never repeats the URL, a body over the limit is
  refused, a picture is re-encoded as PNG, and what is not a PNG, JPEG,
  GIF, or WebP is refused.
- `wireos-server`'s `session_files::tests`: only a PNG of a running
  session is served, under a long random token; a FIFO, a directory, or
  a file too large is not, and a FIFO is never waited on; a name is at
  most six digits; the server's directories are mode 700; a picture is
  sent with `nosniff` and `no-store`.

### Descriptors and the links to apps

- `descriptors::tests::a_child_gets_no_descriptor_this_process_was_started_with`.
- `process::tests::a_child_has_its_stream_and_its_system_channel_and_no_other_descriptor`.
- `process::tests::a_descriptor_a_child_sends_is_not_kept` and
  `system_channel::link::tests::a_descriptor_an_app_sends_is_not_kept`:
  `SCM_RIGHTS` is dropped.
- `process::tests`: a child that sends what the display would reject, a
  message too long, too much, or does not read, is stopped.
- `system_channel::link::tests`: the longest message is taken and a
  longer one stops the app; one that asks too often or does not read is
  stopped.
- `app_output::tests::a_line_that_forges_one_of_the_servers_is_marked_with_the_app`:
  what an app writes to its standard output or error is logged after
  its name.
- `app_output::tests::escape_sequences_and_control_characters_are_made_visible`
  and `the_name_of_the_app_is_made_visible_too`: no escape sequence or
  bidirectional formatting character reaches the log.
- `app_output::tests::a_long_line_is_cut`: a line is logged up to
  `MAX_LINE_BYTES`.
- `app_output::tests::a_flood_is_limited_with_one_note_of_what_was_dropped`
  and `the_note_of_what_was_dropped_comes_when_the_next_period_begins`:
  at most `LINES_PER_PERIOD` lines of an app in a `PERIOD`.

### Links to the web

- `process::tests::a_child_may_link_to_an_https_address_and_to_nothing_else`:
  an app's layer may link to an `https:` address, and an app that sets a
  `javascript:`, `file:`, or `http:` link, or one with a user name before
  its host, is stopped, as for any value the display would reject
  ([design decision 42](design-decisions.md#42-an-app-may-link-to-a-web-page-which-opens-in-a-new-window-of-the-browser)).
- ViewWire's `link::tests` (`crates/viewwire-protocol/src/link.rs`),
  `scene::tests::pointer::a_link_that_is_no_https_address_is_rejected`,
  and `ts/test/checks-agree.test.ts`: what a link may be, that the
  display rejects any other, and that the SDK's check agrees.
- ViewWire's `links::tests` (`crates/viewwire-web/src/links.rs`): the
  web display opens a link only for a press that went down and up on it
  within a tap's slop, never for a drag or another pointer.

### The system channel and permissions

- `service::channel_tests::an_app_without_the_permission_is_refused_as_if_there_were_no_such_method`
  and `an_app_without_the_permission_gets_no_event_of_the_area`.
- `system_channel::apps::tests::a_method_that_does_not_exist_and_one_not_permitted_are_not_told_apart`,
  `parameters_of_the_wrong_type_or_out_of_range_are_refused`,
  `garbage_is_answered_and_changes_nothing`, `opening_apps_too_often_is_refused`.
- `service::channel_tests`: a launcher app that sends too long a
  message or asks too often is stopped and started again.
- `system_channel::tests`: what is not JSON-RPC is refused.
- `registry::tests`: only the system UI has `systemUi`, the orchestrator
  has no permission, and each app has only what the registry says.
- `system_channel::menu::tests`, `service::menu_tests`: a menu beyond the
  limits is refused, only an enabled item can be picked, the service
  checks a pick, and only the system UI draws a menu.
- `system_channel::system_ui::tests::an_item_of_the_menu_that_is_open_can_be_picked_and_nothing_else`.
- `service::tools_tests::an_app_cannot_call_the_area_tools`,
  `a_response_to_nothing_stops_the_app_and_the_agent_is_answered_for_it`.
- `system_channel::tools::tests::a_response_is_told_from_a_request_and_checked`,
  `what_is_not_a_request_or_names_no_app_is_refused`.
- `service::prompt_tests::a_prompt_is_given_the_instructions_of_its_app_alone`:
  a prompt's `server/discover` goes to its app and no other.
- `agent/test/agent.test.ts`, "an app's instructions are cut, and
  cannot end their frame", and "an app's instructions come last in the
  system's prompt, framed as the app's": an app's text cannot pose as
  the system's rules.
- `service::key_tests`: only the open app that asks gets the keys, and a
  key that names a layer of the service is dropped.
- `service::report_tests::a_text_size_of_a_layer_of_the_service_or_a_removed_app_is_dropped`.

### Settings and `settingsEditor`

- `system_channel::settings::tests::an_app_reaches_no_other_apps_settings_whatever_it_names`:
  nor the system's, nor the methods of `settingsEditor`, which the
  Settings app alone has.
- `system_channel::settings::tests::a_value_the_declaration_does_not_admit_is_refused_with_why`.
- `service::settings_tests::a_kept_app_hears_what_the_settings_app_changes_and_no_other_app_does`.
- `settings::declaration_tests`, `settings::preview_tests`: every bound
  of a declaration and a preview, and no control character.
- `settings::reconcile_tests::a_value_out_of_bounds_or_of_another_type_is_refused_when_set`,
  `a_string_with_a_newline_or_a_control_character_is_refused_when_set`.
- `settings::adapter::tests::a_string_is_quoted_and_escaped_and_never_ends_a_line`:
  a value cannot add a line to a port's settings file.

### The model's key

- `agent::config::tests`: a key file that others can read, or of another
  user, is refused; a systemd credential is private; the key is not in
  `Debug`; an error does not quote the file.
- `agent::config::tests::a_users_key_is_checked_and_replaces_the_servers_alone`.
- `agent::process::tests::the_key_is_the_first_message_on_standard_input_without_the_model`.
- `system_channel::settings::tests::the_users_own_key_goes_to_the_service_and_is_never_said_back`.
- `service::prompt_tests::the_users_own_key_is_the_agents_and_a_new_one_starts_it_again`.
- `service::prompt_tests::a_demo_asks_the_cheapest_model_on_the_servers_key_whatever_is_stored`
  and `system_channel::settings::tests::a_demo_on_the_servers_key_offers_the_cheapest_models_alone_and_says_why`.
- `service::prompt_tests::a_prompt_reaches_the_agent_with_its_app_and_the_agent_only_that_apps_tools`.
- `agent/test/openrouter.test.ts`, "a refusal says OpenRouter's reason
  and never the key"; `agent/test/agent.test.ts`, "with tracing on, …
  without the key".
- `scripts/test-scripts.sh`: `check-tracked.sh` refuses a key in
  `.config`; `install-world.sh` never copies the checkout's key.

### No privilege in any sandbox

A flaw in a setuid program, or in the C library it loads, is a way to
root from any process that can run it, as a bug of glibc found decades
after it was written showed with `sudo`. No sandbox lets that happen:
bubblewrap sets `no_new_privs`, drops every capability, and mounts
everything `nosuid`. `privilege_tests` tries it from inside each.

- `privilege_tests::a_program_app_cannot_gain_a_privilege`,
  `the_agent_cannot_gain_a_privilege`,
  `the_fetcher_cannot_gain_a_privilege_and_its_pictures_are_nosuid`,
  `a_generated_apps_build_cannot_gain_a_privilege` (both steps),
  `a_generated_app_cannot_gain_a_privilege`, and
  `an_app_of_an_image_cannot_gain_a_privilege`: `NoNewPrivs` is 1;
  the inheritable, permitted, effective, bounding, and ambient sets of
  capabilities are empty; and every mount in `/proc/self/mountinfo`,
  the writable ones included, is `nosuid`.
- `privilege_tests::a_setuid_program_gives_a_program_app_no_root`,
  `a_setuid_program_gives_the_agent_no_root`, and
  `a_setuid_program_gives_a_build_no_root`, the sandboxes with the
  machine's `/usr`: its setuid `sudo -n id -u` and `su -c 'id -u' root`
  fail and print no 0, though the bit is still on the file.
- `privilege_tests::no_image_of_a_port_holds_a_setuid_or_setgid_file`:
  every exported root file system under `out/images/linux-ports`;
  `linux-ports`'s `scripts/rootfs.sh finish` takes the bits away.
- `privilege_tests::the_generators_kit_holds_no_setuid_or_setgid_file`:
  `out/generator`, which `agent/generate/kit.sh` refuses to finish with
  one in it.
- `scripts/test-install-world.sh`: no installed file is setuid or
  setgid, though `out/` held one of each.

### Resource limits

- `limits_tests`: an app starts in its cgroup with its rlimits; a fork
  bomb stops at the limit of tasks; an app over its memory is killed
  whole and its link closes; closing an app kills what it left; an
  image's home directory counts against its memory.
- `limits::tests::a_cgroup_that_is_not_delegated_is_refused_with_what_to_do`.

### The server and the installed service

- `wireos-server`'s `origin::tests`: a WebSocket from another origin is
  refused.
- `wireos-server`'s `upgrade_tests`, over TCP: a page of another site or
  of `null` is refused before a launcher service starts; closing the
  WebSocket stops the launcher service and removes the session's
  pictures, and a launcher service that exits closes the WebSocket.
- `wireos-server`'s `disk_cache::tests`: a cached file whose SHA-256
  is not the one asked for, too large, a FIFO, or a symbolic link is
  discarded, and a link's target is neither read nor written; a write
  leaves no temporary or partial file, even when it fails, and the file
  is mode 600; bytes of another hash are not written; a cache directory
  that is a link or that others may write is refused; only files this
  code named are removed as stale.
- `wireos-server`'s `remote_images::tests`: a download whose SHA-256
  differs from the pinned one is refused and not cached; a corrupted
  cache is discarded and the photo downloaded again; a valid cache is
  used with no download, even while the source is down.
- `wireos-server`'s `tests`: the server does not start without a
  cache directory, or with one it cannot use.
- `scripts/test-scripts.sh`: `systemd-analyze verify` passes on the
  hardened unit, as it is and as a demo; `install-world.sh` and
  `uninstall-world.sh` refuse to run but as root.
- `scripts/test-install-world.sh`, a real installation in a user
  namespace: the key's directory is root's alone, mode 700, and made so
  again; the key is mode 600 and kept across upgrades and rollbacks;
  the version's files are read-only to others; the unit gives the
  server a cache directory of mode 700.

### Elsewhere

- ViewWire tests what the display and the SDK validate: see its
  repository.
- `linux-ports`'s `scripts/check.sh --images` tests the images of the
  ports, and `service::process_tests` starts the Terminal from its
  image.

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
- **The agent's sandbox shares the machine's network.** It reaches,
  besides OpenRouter, the server's loopback (the server itself, and
  any service listening there, such as a reverse proxy's admin API,
  which [Serving it over HTTPS](building-and-running.md#serving-it-over-https)
  moves to a Unix socket), the private network, and a cloud's metadata
  server, which on Google Cloud hands out the VM's service account
  tokens; this was tried on 2026-12-31. Its code talks to OpenRouter
  only, and a model's answer cannot make it fetch an address, so this
  matters once its code is compromised, or once it fetches pages for a
  model. Until it has a network of its own, give the VM no service
  account, or one with no roles.
- **Disk I/O is not limited.** An app can write only to memory, but
  can read its files as fast as the disk allows.
- **An app has no network access of its own.** An AI-generated app
  fetches through the area `net`, from hosts it declared and the user
  allowed; no other app has that permission, and a port or an app that
  needs a network of its own cannot have one. Step 4 below.
- **An app but the Terminal can make any syscall** that a service can. The installed
  service's filter ([above](#the-installed-service)) leaves out the
  calls of debuggers, of modules, of the clock, and the like, and
  applies to every app. The Terminal has a filter of its own, a
  denylist ([above](#an-app-from-a-container-image)), which leaves
  every call ordinary programs make; the other apps have none. The
  sandbox restricts what an app can name more than the kernel's attack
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
  store, a file, or the log, and once given never sent to an app or the
  display;
  only the Settings app, with `settingsEditor`, can give it or take it
  back, and nothing says it back
  ([LLM integration](llm-integration.md#the-users-own-key)). Before
  it is given, the Settings app holds it as it is typed, in a plain
  text field, whose view, and so the scene graph sent to the user's own
  display, shows it; it is not masked, as the owner decided on
  2026-12-31. An app that escaped its
  sandbox could read the service's memory, as it could the server's
  key.
- **The agent reaches the whole internet**, where it should reach
  OpenRouter alone, and a public demo with a key spends it for every
  visitor, on GPT-6 Luna and DeepSeek V4.1 Flash alone, the cheapest
  choices, with no limit on
  rate or spending but 8 rounds with the model for a prompt under an
  app, and 80 rounds and $2 for one that writes an app, and 12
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
| 3. An image for each app | The app's rootfs comes from an image of its own, built from source, instead of the host's `/usr`: every app brings its libraries and its runtime, and sees no binary it did not bring ([design decision 7](design-decisions.md#7-containers-are-the-preferred-isolation), [open question 3](open-questions.md#3-how-are-apps-put-in-containers)) | In place for a port, the Terminal, whose image is Debian's packages and not built from source ([above](#an-app-from-a-container-image)). In part for AI-generated apps, which see Bun, the libraries it loads, and their bundle, and nothing else of `/usr` ([design decision 37](design-decisions.md#37-an-ai-generated-app-sees-its-runtimes-libraries-and-nothing-else-of-usr)). Planned (P2) for the other apps |
| 4. Rules for the network | An app reaches the hosts listed in its registry entry, and no others; needs a proxy or a firewall for each app's network namespace. With it, per-user storage that an app may write | In place, differently, for AI-generated apps: no network namespace of their own with a route out, and fetches that the service allows and the fetcher makes, through the area `net` ([design decision 35](design-decisions.md#35-a-model-writes-an-app-from-a-description-which-is-built-offline-and-runs-as-an-untrusted-app-without-a-jit)). Planned (P2) for the other apps, and per-user storage |
| 5. A filter for system calls | With seccomp, an app can make only the syscalls an app needs | In place for a port, the Terminal: a denylist after Docker's default profile ([design decision 40](design-decisions.md#40-the-terminal-runs-under-a-seccomp-denylist-after-dockers-default-profile)). Planned (P2) for the native and AI-generated apps: an allowlist |

Steps 1 and 2 are what an app in TypeScript with third-party
dependencies needs before it runs
([design decision 11](design-decisions.md#11-widgets-and-everything-above-them-are-written-in-typescript)).
Until step 4, an app that needs the network cannot run in the sandbox,
unless what it needs is what the area `net` gives.

Most of what else is not protected is
[open question 1](open-questions.md#1-where-is-the-security-boundary-around-an-embedded-app)
and the questions after it.
