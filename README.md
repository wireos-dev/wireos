# WireOS

WireOS is a window system for the network, as the X Window System was:
apps run on a server, and a display on the user's device draws them and
sends input back. It is built from what has been learned since:

| | X Window System | WireOS |
|---|---|---|
| What travels | Drawing requests | A scene graph of layers, through [ViewWire](https://github.com/wireos-dev/viewwire); a change is a few bytes |
| Drawing | By the display's CPU, at first | Composited on the GPU, with WebGPU: 3D transforms, blur, glass, HDR |
| Animation | The app sends every frame | The app declares it once, and the display plays it on its own clock, smooth on any network |
| Language | C | Rust for the core. TypeScript for widgets and apps is decided and not built yet; today they are in Rust too |
| How an app is written | Callbacks that change widgets | As in Elm: `update` changes the state, `view` describes the widgets for it |
| Apps and each other | Any app can read another's windows and input | Each app is a process in a sandbox, and the system checks every message it sends |
| The display | An X server, installed on the device | A web page, about 145 KB, the same for every app |

Demo: <https://demo.wireos.dev>

WireOS is at an early stage. See the [documentation](docs/overview.md) for
what it is meant to become.

## How apps are kept apart

A display connects to the server, never to an app. Each user has a
launcher process, and each app the user opens is a process of its own,
which the launcher starts in a sandbox and whose every message it checks
before the display sees it.

```mermaid
flowchart LR
    display("Display<br/>on the user's device")

    subgraph machine["Server (one machine)"]
        direction LR
        server("wireos-server")
        launcher("Launcher<br/>one for each user")

        subgraph sandbox1["Sandbox"]
            app1("App")
        end
        subgraph sandbox2["Sandbox"]
            app2("App")
        end

    end

    planned("To be added:<br/>limits on memory,<br/>an image for each app,<br/>rules for the network,<br/>a filter for system calls,<br/>login")

    display <-- "WebSocket" --> server
    server <-- "socket" --> launcher
    launcher <-- "socket,<br/>every message checked" --> app1
    launcher <-- "socket,<br/>every message checked" --> app2
    sandbox1 -.- planned
    sandbox2 -.- planned

    style machine fill:#f8fafc,stroke:#94a3b8,stroke-width:2px,color:#111827
    style display fill:#fee2e2,stroke:#dc2626,stroke-width:3px,color:#111827
    style server fill:#dbeafe,stroke:#2563eb,stroke-width:3px,color:#111827
    style launcher fill:#d1fae5,stroke:#059669,stroke-width:3px,color:#111827
    style sandbox1 fill:#fef3c7,stroke:#d97706,stroke-width:3px,color:#111827
    style sandbox2 fill:#fef3c7,stroke:#d97706,stroke-width:3px,color:#111827
    style app1 fill:#cffafe,stroke:#0891b2,stroke-width:3px,color:#111827
    style app2 fill:#cffafe,stroke:#0891b2,stroke-width:3px,color:#111827
    style planned fill:#f3e8ff,stroke:#9333ea,stroke-width:3px,stroke-dasharray:6 4,color:#111827
```

In its sandbox an app sees its own program and the system's libraries,
read-only, and nothing else: no files of other apps or users, no other
process, and no network. More is to be added around it, and some things
are not protected yet; [Security](docs/security.md) says what is in
place, what is not, and
[what comes next](docs/security.md#the-sandbox-step-by-step).

## Building and running

The system is four repositories. This one holds the server and the
launcher, and its scripts fetch the other three, ViewWire and the apps,
into `world/` and build everything into `out/`.

### Linux

On Debian or Ubuntu, install git, a C compiler, bubblewrap, which apps
are started in, and Rust with its WebAssembly target:

```sh
sudo apt install git curl build-essential bubblewrap
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup target add wasm32-unknown-unknown
```

ViewWire's web display also needs the `wasm-bindgen` CLI, in exactly the
version it was written for. If this one is no longer it, the build stops
and prints the command with the right version:

```sh
cargo install --locked wasm-bindgen-cli --version 0.2.130
```

Then build and run:

```sh
git clone https://github.com/wireos-dev/wireos
cd wireos
./scripts/make-world.sh
out/bin/wireos-server --listen 127.0.0.1:8080 --web-dir out/web
```

and open <http://localhost:8080/>.

### macOS

Install the Xcode command line tools, which bring git and a C compiler,
in place of the `apt` packages:

```sh
xcode-select --install
```

The other commands are the same as on Linux: install Rust, its
WebAssembly target, and the `wasm-bindgen` CLI, then build and run.
Install Rust with rustup, as there, and not with `brew install rust`:
Homebrew's Rust comes without rustup, so it cannot add the WebAssembly
target, and the web display does not build.

There is no bubblewrap for macOS, so apps run there without a sandbox.
That is fine for development, and not for serving other people.

### Commands

| Command | What it does |
|---|---|
| `./scripts/make-world.sh` | Builds the system that `world.lock` names into `out/`. Stops if a checkout under `world/` differs from the lock |
| `./scripts/make-world.sh --local` | Builds the checkouts under `world/` as they are, with your changes |
| `./scripts/make-world.sh --force` | Puts the checkouts back at what the lock names, after asking, and builds |
| `./scripts/status-world.sh` | Shows where all four repositories stand: branch, commit, whether it is what the lock names, and changed files. `--fetch` asks GitHub first |
| `./scripts/check-world.sh` | Runs the checks of all four repositories. Needs `cargo install --locked cargo-deny` |
| `./scripts/bump-world.sh` | Moves `world.lock` to the newest commits on GitHub, checks, and commits |
| `./scripts/release-world.sh 0.3.0` | Gives all four repositories that version and the tag `v0.3.0`, after checking them, and pushes |
| `./scripts/make-clean.sh` | Removes `out/`, everything that was generated, unless a server is running from it |
| `./scripts/make-distclean.sh` | Removes `world/` too, unless work there would be lost |

To change ViewWire or an app, work in its checkout under `world/`, try
the change with `make-world.sh --local`, and push from there.
[Building and running WireOS](docs/building-and-running.md) has the
details, and how to serve the system over HTTPS.

## License

[MIT](LICENSE)
