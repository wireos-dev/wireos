# WireOS

[![CI](https://github.com/wireos-dev/wireos/actions/workflows/ci.yml/badge.svg)](https://github.com/wireos-dev/wireos/actions/workflows/ci.yml)

[繁體中文](docs/translations/zh-TW/README.md) · [简体中文](docs/translations/zh-CN/README.md)

**The whole OS and its integrated AI agent are open source, and you
have full control of them.** The agent's prompts, the tools it may
call, the sandbox it acts in, and the harness that writes apps are all
in these repositories, under the MIT license. Run them on your own
server, and choose the model: any model on OpenRouter today, or a
self-hosted open-weight LLM soon.

**Try the demo: <https://demo.wireos.dev>**. An AI agent works in it
in two ways. Under Calendar, Reminders, and Notes, native WireOS apps,
is a prompt field: say what to do, such as "Lunch with Amy on Friday
at noon", and the agent does it with that app's tools. On the home
screen, describe an app you want in one line, and the agent writes it,
builds it, and runs it in a sandbox.

[![A tour of the agent in WireOS: an app written from one line on the home screen, tomorrow's meetings moved an hour later in Calendar, reminders for a trip after the agent asks what is needed, and a note typed in Notes](https://raw.githubusercontent.com/wireos-dev/media/main/ai-tour-small-v0_9_0.webp)](https://demo.wireos.dev)

> [!WARNING]
> **WireOS is at an early stage, and it has bugs.** Expect things to
> break, in the demo and in the code; please report what you find. You
> are welcome to fix it yourself, too. See [Building and
> running](docs/building-and-running.md) on how to build and test a
> change.
>
> [Report a Bug](https://github.com/wireos-dev/wireos/discussions/new?category=bugs) · [Suggest a Feature](https://github.com/wireos-dev/wireos/discussions/new?category=ideas) · [Give Feedback](https://github.com/wireos-dev/wireos/discussions/new?category=general)

WireOS is a research project for fast experiments in the UX of AI
integration with the OS. Every app runs on a server in the cloud, and
the browser in a phone, a tablet, or a computer works as a remote
display.

It is inspired by:

1. **X11**, a window system for the network. Apps run on a server; a
   display on your device draws them and sends your input back. X11 got
   this right in 1987. WireOS is that idea again, rebuilt with what has
   been learned in the 40 years since; the table below compares the two.
2. **`make build` of 4.3BSD (1986)**, which FreeBSD calls
   `make world`, **and FreeBSD's ports (1994)**: the core of the system
   and its apps are built from source, by as simple a means as possible.
   Ports are how WireOS is to run Linux command-line programs, Node.js
   apps, and Android apps. A small research OS is
   usually limited to toy applications in its early stages; with its
   design of ports, WireOS can experiment with full-fledged apps from
   the start. Linux command-line programs are supported now, in the
   Terminal; porting the other kinds of apps is a work in progress.
3. **Compositors**: NeXTSTEP (1989), the Quartz Compositor of Mac OS X
   (2001), Core Animation on the iPhone (2007), and Wayland (2008).
4. **The Elm Architecture (2015)**: the native apps of WireOS follow
   the Model-View-Update pattern.
5. **Apps in sandboxes**: we use [Bubblewrap](https://github.com/containers/bubblewrap),
   which has many historical roots that can be traced back to `chroot`
   in Version 7 Unix (1979).
6. **A defaults database**: SunView's, in SunOS 3.0 (1986), and
   NeXTSTEP's defaults (1989) kept every program's settings in one
   store, as (application, key) → value. WireOS keeps every app's
   settings so, and adapts them to each port's own settings file: the
   Terminal's font size and theme are set in the Settings app like any
   other ([unified settings](docs/unified-settings.md)).
7. **Generative UI research**: user interfaces generated at runtime in
   response to the user. See a [survey paper](https://arxiv.org/abs/2612.10732).
8. **Computer-use agents and [OpenClaw](https://github.com/openclaw/openclaw)
   (2025)**: see [MCPWorld](https://arxiv.org/abs/2506.07672), a benchmark
   of API, GUI, and hybrid computer-use agents.

| | X11 (1987) | WireOS |
|---|---|---|
| On the wire | Drawing commands | A scene graph of layers, carried by [ViewWire](https://github.com/wireos-dev/viewwire). A change costs a few bytes |
| Rendering | Rendered by the X server, mostly in software | Composited on the GPU with WebGPU: 3D transforms, blur, glass, HDR |
| Animation | The app draws every frame | The app declares an animation once. The display plays it on its own clock, so it stays smooth on a slow network |
| Language | C | Rust for the core. Widgets and apps are in TypeScript, and apps in other languages can be ported too: the Terminal is Ghostty, ported in C |
| Writing an app | Callbacks that change widgets | As in Elm and React: `update` changes the state, and `view` describes the widgets for that state. Each new description is reconciled with the widgets on screen, so only the layers that changed are sent |
| Isolation | Any app can read another app's windows and input | Each app runs as its own process in a sandbox, and the system validates every message it sends |
| The display | An X server installed on the device | A web page: a WebAssembly module and its JavaScript glue, about 170 KB compressed, the same for every app |

It is not remote desktop. VNC and RDP capture the screen of an existing
desktop and send it as compressed images or video, so text blurs on a
poor connection and every animation costs bandwidth. Latency has a
physical floor, too: light in fiber covers about 200 km in a
millisecond, and a round trip from the east coast of the US to the west
takes 55 to 80 ms. Every frame of a remote desktop's animation, and
every response to a drag, crosses that distance, and arrives late and
unevenly. WireOS sends layers, not pixels: your device renders them at
its native resolution, and nothing is blurred. An animation is sent
once and played by the display on its own clock, and a drag or a scroll
moves layers on the device without waiting for the server.

WireOS is at an early stage. See the [documentation](docs/overview.md) for
what it is meant to become.

## Why do this?

Large language models (LLMs) keep getting more capable, and many
people are asking how AI should be built into an operating system.
Nobody has the answer yet. Finding it takes experiments, and today's
desktop and mobile systems are hard to experiment on: tens to hundreds
of millions of lines of code, decades of design rules, and
compatibility to keep. AOSP, the Android Open Source Project, can be
used to experiment with an AI OS, but a deep change to it is a
daunting task: Android 17 has more than 180 million lines of code in
over 1,000 Git repositories.

WireOS is a research project made to try things quickly. Its code base
is small, under 100,000 lines. And because every app runs on a server,
experiments are not held back by the resource constraints of the
device.

**AI integration.** Calendar, Reminders, and Notes are also Model
Context Protocol (MCP) servers. Under each is a prompt field: say what
to do, such as "Lunch with Amy on Friday at noon", and a model, through
OpenRouter, does it with that app's tools, and the app asks you before
each change ([LLM integration](docs/llm-integration.md)). On a phone,
each app would need an MCP server of its own in the cloud, or would
have to be installed on the device before an assistant could call it.
In WireOS the apps already run side by side on the server, where a
model can reach them. And a UI described as data is one a model can
write: in the home screen's field, "Create an app for me…", a model
writes an app in TypeScript, builds it offline in a sandbox, tries it,
and puts it on the home screen, where it runs as untrusted code,
without a JIT ([AI-generated apps](docs/generative-apps.md)). Each
AI-generated app runs in a sandbox of its own with no network at all,
not even a socket: it reaches the internet only through the system,
which fetches over HTTPS from the hosts the app declared and the user
allowed. A cloud OS can confine code a model wrote this tightly because
the server is Linux, with namespaces, seccomp, and cgroups. To do the
same directly on iOS or Android would likely take changes deep in the
operating system: iOS lets an app neither start another process nor
run native code it downloaded, and Android gives an app no sandbox of
its own with limits on memory and CPU time
([Running the server on the device](docs/server-on-device.md)).

**Security.** Why not build on the web, which has become the go-to
platform for cross-platform apps? Because an AI assistant written as
one giant, monolithic JavaScript program would leave no isolation
between its parts.

Still, there is much to learn from the web's architecture. Chrome
keeps untrusted pages in sandboxed renderer processes and validates
every IPC message they send; a system with AI in it needs at least
that, and then has a harder problem, because what crosses those
boundaries is text that a model reads, and a prompt injection passes
through any process boundary. Moving apps to the cloud does not solve
this. But it makes it more approachable:

- The system and every app are updated at once, in one place, instead
  of on billions of devices, many of which will never be updated again.
- What apps and models do can be monitored on the server, where the
  AI's work happens, prompt injection included, without relying on
  device-side logs.
- Fine-grained permissions can be tried with no backward compatibility
  to keep: I might allow an assistant to read the papers in my Zotero
  library, but not my notebook.
- There is no cross-site scripting (XSS). WireOS apps, AI-generated
  apps included, are native programs on the server: they send a scene
  graph as data, never HTML or JavaScript, so none of their code runs
  in the browser. The display is Rust compiled to WebAssembly, under a
  strict Content Security Policy with Trusted Types, and builds the
  page only from the layers' validated values. Even its rich text
  editor, the one place it uses the browser's HTML editing, makes its
  elements only from parsed Markdown, and takes pasted text as plain
  text.

**The same session everywhere.** I work in tmux on a cloud machine, and
attach to the same session from a phone, a tablet, or a laptop. WireOS
wants that for people who do not live in a terminal. It is what MIT's
Project Athena, where X11 came from, wanted for a campus: the same
computing environment from any seat.

The longer argument is in
[the philosophy](docs/philosophy.md#why-do-this).

## How apps are kept apart

A display connects to the server, never to an app. Each user has a
launcher service, that user's only trusted process. The home screen is
an app, the launcher app or the orchestrator, an experiment that
opens no app yet, and each app the user opens is a
process of its own; the service starts every one of them in a sandbox and
validates every message it sends before the display sees it. An app
makes requests to the system over a second connection, the system
channel, and only the requests its permissions allow: the launcher app
may request that an app be opened; Calendar, Reminders, and Notes
offer their tools, which the agent calls for a prompt; an AI-generated
app may fetch from the hosts the user allowed; and an app without a
permission has no such connection at all. The agent, which holds the
model's key, and the fetcher, which fetches for AI-generated apps, are
processes of the system's, each in a sandbox with a network. A native app runs on the server's own `/usr`, read
only; a port, such as the Terminal, runs on its own container image, the
root file system that its recipe built, and sees nothing of the
server's.

```mermaid
flowchart LR
    display("Display<br/>on the user's device")

    subgraph machine["Server (one machine)"]
        direction LR
        server("wireos-server")
        service("Launcher service<br/>one for each user")

        subgraph sandbox0["Sandbox"]
            home("Launcher app<br/>the home screen")
        end
        subgraph sandbox1["Sandbox"]
            app1("Native app")
        end
        subgraph sandbox2["Sandbox, on the port's container image"]
            app2("Ported app<br/>such as the Terminal")
        end
        subgraph sandbox3["Sandbox, with a network"]
            agent("Agent<br/>holds the model's key")
            fetcher("Fetcher<br/>for AI-generated apps")
        end

    end

    planned("To be added:<br/>limits for each user,<br/>an image for each native app,<br/>rules for the network,<br/>a filter for system calls,<br/>login")

    display <-- "WebSocket" --> server
    server <-- "socket" --> service
    service <-- "ViewWire stream,<br/>every message checked" --> home
    service <-. "system channel,<br/>limited by permissions" .-> home
    service <-- "ViewWire stream,<br/>every message checked" --> app1
    service <-- "ViewWire stream,<br/>every message checked" --> app2
    sandbox0 -.- planned
    sandbox1 -.- planned
    sandbox2 -.- planned
    service <-- "MCP, the open app's tools" --> agent
    service <-- "allowed fetches" --> fetcher
    agent <-- "HTTPS" --> internet("OpenRouter, and<br/>public hosts")
    fetcher <-- "HTTPS" --> internet

    linkStyle 3 stroke:#db2777,stroke-width:3px,stroke-dasharray:3 5
    style machine fill:#f8fafc,stroke:#94a3b8,stroke-width:2px,color:#111827
    style display fill:#fee2e2,stroke:#dc2626,stroke-width:3px,color:#111827
    style server fill:#dbeafe,stroke:#2563eb,stroke-width:3px,color:#111827
    style service fill:#d1fae5,stroke:#059669,stroke-width:3px,color:#111827
    style sandbox0 fill:#fef3c7,stroke:#d97706,stroke-width:3px,color:#111827
    style sandbox1 fill:#fef3c7,stroke:#d97706,stroke-width:3px,color:#111827
    style sandbox2 fill:#fef3c7,stroke:#d97706,stroke-width:3px,color:#111827
    style home fill:#fce7f3,stroke:#db2777,stroke-width:3px,color:#111827
    style app1 fill:#cffafe,stroke:#0891b2,stroke-width:3px,color:#111827
    style app2 fill:#cffafe,stroke:#0891b2,stroke-width:3px,color:#111827
    style sandbox3 fill:#fef3c7,stroke:#d97706,stroke-width:3px,color:#111827
    style agent fill:#e0e7ff,stroke:#4f46e5,stroke-width:3px,color:#111827
    style fetcher fill:#e0e7ff,stroke:#4f46e5,stroke-width:3px,color:#111827
    style internet fill:#f1f5f9,stroke:#64748b,stroke-width:2px,color:#111827
    style planned fill:#f3e8ff,stroke:#9333ea,stroke-width:3px,stroke-dasharray:6 4,color:#111827
```

In its sandbox an app sees its own binary and the system libraries,
mounted read-only, and nothing else: no files of other apps or users, no
other process, and no network. An AI-generated app has no network
either, and fetches through the system, from the hosts it declared and
the user allowed. An app that is a port of Linux
software, which so far is the Terminal, sees the container image it
was built in, in place of the system libraries, and can write its home
directory, which is empty each time it starts. Each app has limits of
memory, tasks, and CPU time. More hardening is planned, and some
things are not protected yet; [Security](docs/security.md) lists what is
in place, what is not, and
[what comes next](docs/security.md#the-sandbox-step-by-step).

### An AI-generated app

An app that a model wrote is untrusted code that nobody has read. The
diagram shows the layers around it, from the systemd unit outside to
its sandbox inside, and every path it has out of them.

```mermaid
%%{init: {"flowchart": {"wrappingWidth": 420}}}%%
flowchart TB
    model("Model, through OpenRouter")

    subgraph unit["systemd unit: no capability, NoNewPrivileges, read-only system, a filter for system calls"]
        direction TB
        subgraph making["Making the app"]
            direction LR
            agent("Agent<br/>holds the model's key")
            tools("Generator's tools<br/>write_file, edit_file, build_and_try, finish<br/>source only: 12 files in src/ at most")
            build("Build sandbox<br/>tsc, then bun build<br/>no network, the kit read-only,<br/>writes only the bundle")
        end

        service("Launcher service<br/>checks every message;<br/>answers only the permission net")

        subgraph cgroup["cgroup: limits of memory, tasks, and CPU time"]
            subgraph sandbox["bubblewrap sandbox"]
                direction LR
                app("AI-generated app<br/>Bun with its JIT off:<br/>no writable and executable memory")
                walls("Namespaces of its own: only loopback,<br/>no other process, host name wireos<br/>Bun, its libraries, and the bundle, read-only:<br/>no /usr, no shell, no setuid file<br/>no_new_privs, no capability")
                seccomp("A seccomp filter of its own:<br/>fewer system calls, and no memory<br/>made writable and executable<br/>(coming soon)")
            end
        end

        fetcher("Fetcher<br/>GET over HTTPS, public addresses only,<br/>each redirect checked,<br/>pictures re-encoded as PNG")
    end

    display("Display in the browser<br/>draws a scene graph, data:<br/>none of the app's code runs there")
    internet("Public hosts")
    stopped("Stopped: sockets, DNS, and UDP;<br/>other hosts and the machine's sockets;<br/>shells, sudo, and FFI")

    model <-- "tool calls" --> agent
    agent -- "source" --> tools
    tools --> build
    build -- "one bundle" --> app
    app <-- "ViewWire stream and<br/>system channel: one socket" --> service
    service -- "validated layers" --> display
    service -- "net.fetch: https, port 443,<br/>a host the app declared<br/>and the user allowed,<br/>4 at once, 60 a minute" --> fetcher
    fetcher <-- "HTTPS" --> internet
    fetcher -. "pictures, by a random token" .-> display
    app -. "anything else" .-x stopped

    linkStyle 9 stroke:#dc2626,stroke-width:3px
    style unit fill:#f8fafc,stroke:#94a3b8,stroke-width:2px,color:#111827
    style making fill:#f1f5f9,stroke:#64748b,stroke-width:2px,color:#111827
    style cgroup fill:#ffedd5,stroke:#ea580c,stroke-width:3px,color:#111827
    style sandbox fill:#fef3c7,stroke:#d97706,stroke-width:3px,color:#111827
    style model fill:#e0e7ff,stroke:#4f46e5,stroke-width:3px,color:#111827
    style agent fill:#e0e7ff,stroke:#4f46e5,stroke-width:3px,color:#111827
    style tools fill:#d1fae5,stroke:#059669,stroke-width:3px,color:#111827
    style build fill:#fef3c7,stroke:#d97706,stroke-width:3px,color:#111827
    style service fill:#d1fae5,stroke:#059669,stroke-width:3px,color:#111827
    style app fill:#cffafe,stroke:#0891b2,stroke-width:3px,color:#111827
    style walls fill:#fffbeb,stroke:#d97706,stroke-width:1px,color:#111827
    style seccomp fill:#ffffff,stroke:#6b7280,stroke-width:2px,stroke-dasharray:6 4,color:#6b7280
    style fetcher fill:#e0e7ff,stroke:#4f46e5,stroke-width:3px,color:#111827
    style display fill:#fee2e2,stroke:#dc2626,stroke-width:3px,color:#111827
    style internet fill:#f1f5f9,stroke:#64748b,stroke-width:2px,color:#111827
    style stopped fill:#fecaca,stroke:#dc2626,stroke-width:3px,stroke-dasharray:6 4,color:#111827
```

The model writes only source, in TypeScript, through the generator's
tools, and the build runs in a sandbox with no network. The
app then runs in a sandbox of its own, which holds Bun, the libraries
Bun loads, and the bundle, read-only, and nothing else of the machine
([design decision 37](docs/design-decisions.md#37-an-ai-generated-app-sees-its-runtimes-libraries-and-nothing-else-of-usr)):
no shell, no setuid program, and with the JIT off, no memory that is
both writable and executable
([design decision 35](docs/design-decisions.md#35-a-model-writes-an-app-from-a-description-which-is-built-offline-and-runs-as-an-untrusted-app-without-a-jit)).
It has no network interface but loopback, so `fetch`, a socket, and a DNS
lookup all fail. Its one channel is the socket
to the launcher service, which checks every message: the display gets a
scene graph as data, never HTML or JavaScript, and the one request
answered is `net.fetch`, which the fetcher makes for it from the hosts
it declared and the user allowed.

The tests try each of those ways out from inside the sandbox, and each
must fail; [Security](docs/security.md#an-ai-generated-app) lists them,
and [AI-generated apps](docs/generative-apps.md#security) gives the
design. A seccomp filter for each app is not in place yet: only the
systemd unit's filter, beneath every app, limits system calls.

> [!CAUTION]
> **The Terminal is the weakest point of WireOS's security today.** It
> runs a shell, so whoever reaches the server can run any program in the
> Terminal's image. Every system call is open to it until each app has a
> seccomp filter, and nothing yet limits a user, who need not even sign
> in. We keep the Terminal anyway, for now, as the place to experiment
> with agents that need a shell and the tools of a Linux system, such as
> OpenClaw or Hermes Agent, which WireOS is to integrate. Do not offer it
> to users you do not trust: `make-world.sh --without-ports` builds the
> system without it, and [Security](docs/security.md#an-app-from-a-container-image)
> lists its gaps.

## Building and running

The system is five repositories. This one holds the server, the
launcher service, the launcher app, the system UI, the Settings app,
the agent, and the fetcher, and its scripts clone the other
four, ViewWire, the two of apps, and the ports of Linux software, into
`world/` and build everything into `out/`.

### Linux

On Debian or Ubuntu, install `git`, a C compiler, `bubblewrap`, which
sandboxes the apps, `podman`, which builds the container image of the
Terminal, and Rust with its WebAssembly target:

```sh
sudo apt install git curl build-essential bubblewrap podman
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

When `rustup` asks, choose the standard installation, 1. Rust's commands
are found only in a shell that has loaded `~/.cargo/env`; if your
shell's startup file, such as `~/.bashrc`, does not load it, add:

```sh
if [ -d "$HOME/.cargo" ]; then
  . "$HOME/.cargo/env"
fi
```

Then, in a new shell, add Rust's WebAssembly target:

```sh
rustup target add wasm32-unknown-unknown
```

ViewWire's web display also needs the `wasm-bindgen` CLI, in exactly
the version it requires. The build fails if another version is
installed, and prints the command that installs the right one. Today
that is:

```sh
cargo install --locked wasm-bindgen-cli --version 0.2.130
```

Then build and run:

```sh
git clone https://github.com/wireos-dev/wireos
cd wireos
./scripts/make-world.sh
./scripts/start-world.sh
```

and open <http://localhost:8080/>. The prompt fields need an
[OpenRouter](https://openrouter.ai/) API key: put it in
`.config/openrouter.toml` before starting the server, as
[.config/README.md](.config/README.md) says, or give your own in
Settings › System. Without one the fields are shown grayed out, and
say that the key is missing. `start-world.sh` starts the server
in a cgroup of its own, given by `systemd-run`, in which it limits each
app
([Building and running](docs/building-and-running.md#resource-limits)).
The first build downloads a Debian base image and packages for the
images of the ports, the apps that are existing Linux software, such
as the Terminal, a port of Ghostty. Without `podman`,
`./scripts/make-world.sh --without-ports` builds everything but the
ports.

### Installing as a service

On Linux with `systemd`, the system that `make-world.sh` built can be
installed as a service, which starts at boot, in three steps:

1. **Install** what `make-world.sh` built into `/opt/wireos`, and start
   it, on 127.0.0.1:8080, for a reverse proxy, as the system user
   `wireos`, which it makes the first time. Run again, it upgrades:
   each installation is a version of its own, and the last 3 are kept,
   so that `--rollback` can go back to the one before:

   ```sh
   sudo ./scripts/install-world.sh
   sudo ./scripts/install-world.sh --rollback   # back to the version before
   ./scripts/install-world.sh --versions        # list the versions kept
   sudo ./scripts/install-world.sh --rollback v0.8.0   # to one of them
   ```

2. **Give it a model's key**, for the prompt field under an app and for
   generating apps, if they are wanted: put an
   [OpenRouter](https://openrouter.ai/) key in
   `/opt/wireos/etc/openrouter.toml`, which the installation made
   empty, root's and mode 600, and restart the service. It is read only
   when the service starts. Without one, the system runs without a
   model. Upgrades and rollbacks keep it, and the installation never
   copies the checkout's key:

   ```sh
   sudoedit /opt/wireos/etc/openrouter.toml    # api_key = "sk-or-v1-..."
   sudo systemctl restart wireos
   ```

3. **Run it** with `systemctl`, and read its log with `journalctl`:

   ```sh
   sudo systemctl stop wireos                 # stops the server and every app
   sudo systemctl start wireos
   sudo systemctl disable --now wireos        # stops it, and at boot too
   sudo systemctl enable --now /opt/wireos/system/wireos.service
   journalctl -u wireos -f                    # the log of the server and the apps
   ```

The service is confined by a hardened `systemd` unit.
`./scripts/install-world.sh --print` shows every command it would run,
without running them. `sudo ./scripts/uninstall-world.sh` removes the
service and `/opt/wireos`, and leaves nothing behind but the user,
which `sudo userdel wireos` removes.

[Building and running WireOS](docs/building-and-running.md#installing)
has the details.

The service's log is the journal: the server, each launcher service,
and each app, with when each app started and stopped, how it is
sandboxed, why it stopped, and what it used.

```sh
journalctl -u wireos -f                    # as it is written
journalctl -u wireos -b                    # since the machine booted
journalctl -u wireos --since "1 hour ago"  # of the last hour
journalctl -u wireos | grep 'app Terminal' # of one app
```

### Opening it from another machine

The server listens on `127.0.0.1:8080`, so only the machine it runs on
reaches it. From another machine, the simplest way is an SSH tunnel,
which forwards a local port to the server's:

```sh
ssh -N -L 8080:localhost:8080 user@host
```

and open <http://localhost:8080/> there, while `ssh` runs.

To serve it on a name of its own over HTTPS, put
[Caddy](https://caddyserver.com/) in front of it, which obtains and
renews the certificate by itself. Point a DNS name, such as
`wireos.example.com`, at the machine, allow ports 80 and 443 in its
firewall, and then:

```sh
sudo apt install caddy
sudo tee /etc/caddy/Caddyfile <<'END'
{
    # The admin API on a Unix socket only the user caddy reaches, not on
    # 127.0.0.1:2019, which every process of the machine reaches.
    admin unix//var/lib/caddy/admin.sock
}

wireos.example.com {
    encode zstd gzip {
        # Caddy's default types, plus WebAssembly.
        match {
            header Content-Type text/*
            header Content-Type application/javascript*
            header Content-Type application/json*
            header Content-Type application/xml*
            header Content-Type image/svg+xml*
            header Content-Type application/wasm*
        }
    }
    reverse_proxy 127.0.0.1:8080
}
END
sudo systemctl restart caddy
```

`https://wireos.example.com/` then opens the launcher. There is no login
yet: anyone who can open the page runs apps on the machine, each in its
sandbox. `encode` compresses what is served, the display's WebAssembly
too, to about a quarter of its size;
[Serving it over HTTPS](docs/building-and-running.md#serving-it-over-https)
explains each line. The first block moves Caddy's admin API, which
takes a new configuration from anyone who reaches it, off the machine's
loopback; `restart` is needed the first time, since `reload` already
uses the socket, and `reload` works after. On a Caddy that already
serves something, add the block and load it once with
`sudo -u caddy caddy reload --config /etc/caddy/Caddyfile --address 127.0.0.1:2019`.

### macOS (Outdated)

These steps have not been tried for a while. They follow what the
scripts do today, but may miss something.

Install the Xcode command line tools, which include `git` and a C
compiler, in place of the `apt` packages; `bubblewrap` and `podman` are not
needed, and do not run there. Then install Rust with its WebAssembly
target and the `wasm-bindgen` CLI, as on Linux:

```sh
xcode-select --install
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version 0.2.130
```

Install Rust with `rustup`, and not with `brew install rust`: Homebrew's
Rust comes without `rustup`, so it cannot add the WebAssembly target, and
the web display does not build. `make-world.sh` downloads the Bun for
macOS by itself.

Build without the ports, and start the server without limits, since
macOS has no cgroups and no `systemd` to give one:

```sh
git clone https://github.com/wireos-dev/wireos
cd wireos
./scripts/make-world.sh --without-ports
WIREOS_LIMITS=none ./scripts/start-world.sh
```

There is no `bubblewrap` for macOS either, so the launcher service starts
apps there without a sandbox and without limits. That is fine for
development, and not for production. The ports, such as the Terminal,
are Linux software in container images and need the sandbox to start,
so they are not built there and do not open.

### Commands

| Command | What it does |
|---|---|
| `./scripts/make-world.sh` | Builds the system pinned in `world.lock` into `out/`. Stops if a checkout under `world/` differs from the lock |
| `./scripts/make-world.sh --local` | Builds the checkouts under `world/` as they are, with your changes |
| `./scripts/make-world.sh --force` | Resets the checkouts to the pinned revisions, after asking, and builds |
| `./scripts/make-world.sh --without-ports` | Builds without the ports, on a machine without `podman`. The ports, such as the Terminal, then do not open |
| `./scripts/make-ports.sh linux-ports/ghostty` | Builds one port, here the Terminal, and nothing else. `--list` shows every port and whether its image is up to date |
| `./scripts/start-world.sh` | Starts the server built in `out/` on `127.0.0.1:8080`, in a cgroup of its own, until it is stopped. `--listen ADDRESS` chooses the address, `--demo` runs it as the public demo does, and `WIREOS_LIMITS=none` starts it without limits where there is no `systemd` |
| `./scripts/status-world.sh` | Shows the status of every repository: branch, commit, whether it matches the lock, and changed files. `--fetch` fetches from GitHub first |
| `./scripts/check-world.sh` | Runs the checks of every repository. Needs `cargo install --locked cargo-deny` |
| `./scripts/bump-world.sh` | Updates `world.lock` to the latest commits on GitHub, runs the checks, and commits |
| `./scripts/release-world.sh 0.3.0` | Sets that version in every repository and tags them `v0.3.0`, after running the checks, and pushes |
| `./scripts/make-clean.sh` | Removes `out/`, all build artifacts, unless a server is running from it or a port's source there has unsaved work |
| `./scripts/make-distclean.sh` | Removes `world/` too, unless work there would be lost |
| `sudo ./scripts/install-world.sh` | Installs what is in `out/` into `/opt/wireos` as the service `wireos`, or upgrades it. `--listen ADDRESS` chooses the address, and `--demo` runs it as the public demo does |
| `sudo ./scripts/uninstall-world.sh` | Removes the service and `/opt/wireos`, and leaves the user `wireos` |

To change ViewWire or an app, work in its checkout under `world/`, test
the change with `make-world.sh --local`, and push from there.
[Building and running WireOS](docs/building-and-running.md) has the
details, and how to serve the system over HTTPS.

## License

[MIT](LICENSE)
